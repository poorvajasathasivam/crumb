use anyhow::{bail, Context, Result};
use directories::BaseDirs;
use rusqlite::{params, Connection, OptionalExtension, Row, TransactionBehavior};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{
    env, fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS crumbs (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    repo_root       TEXT NOT NULL,
    branch          TEXT NOT NULL,
    head_sha        TEXT NOT NULL,
    note            TEXT NOT NULL,
    active_location TEXT,
    last_command    TEXT,
    last_exit_code  INTEGER,
    diff_stat       TEXT,
    changed_files   TEXT NOT NULL,
    tags            TEXT,
    status          TEXT NOT NULL DEFAULT 'open',
    created_at      INTEGER NOT NULL,
    resolved_at     INTEGER
);
CREATE INDEX IF NOT EXISTS idx_repo_branch_status
    ON crumbs (repo_root, branch, status, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_repo_status_recent
    ON crumbs (repo_root, status, created_at DESC, id DESC);
";

const COLUMNS: &str = "id, repo_root, branch, head_sha, note, active_location, last_command,
    last_exit_code, last_stderr, diff_stat, changed_files, tags, status, created_at, resolved_at, handoff";

#[derive(Default, Deserialize, Serialize)]
pub struct Handoff {
    pub description: Option<String>,
    pub files: Vec<String>,
    pub tried: Vec<String>,
    pub next_step: Option<String>,
}

#[derive(Serialize)]
pub struct Crumb {
    pub id: i64,
    pub repo_root: String,
    pub branch: String,
    pub head_sha: String,
    pub note: String,
    pub active_location: Option<String>,
    pub last_command: Option<String>,
    pub last_exit_code: Option<i32>,
    pub last_stderr: Option<String>,
    pub diff_stat: Option<String>,
    pub changed_files: Vec<String>,
    pub tags: Vec<String>,
    pub status: String,
    pub created_at: i64,
    pub resolved_at: Option<i64>,
    pub handoff: Handoff,
}

fn json_column<T: Default + DeserializeOwned>(row: &Row<'_>, index: usize) -> rusqlite::Result<T> {
    let Some(value) = row.get::<_, Option<String>>(index)? else {
        return Ok(T::default());
    };
    serde_json::from_str(&value).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            index,
            rusqlite::types::Type::Text,
            Box::new(error),
        )
    })
}

impl Crumb {
    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        let active_location: Option<String> = row.get(5)?;
        let mut handoff: Handoff = json_column(row, 15)?;
        if handoff.files.is_empty() {
            handoff.files.extend(active_location.iter().cloned());
        }
        Ok(Self {
            id: row.get(0)?,
            repo_root: row.get(1)?,
            branch: row.get(2)?,
            head_sha: row.get(3)?,
            note: row.get(4)?,
            active_location,
            last_command: row.get(6)?,
            last_exit_code: row.get(7)?,
            last_stderr: row.get(8)?,
            diff_stat: row.get(9)?,
            changed_files: json_column(row, 10)?,
            tags: json_column(row, 11)?,
            status: row.get(12)?,
            created_at: row.get(13)?,
            resolved_at: row.get(14)?,
            handoff,
        })
    }
}

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

pub fn path() -> Result<PathBuf> {
    if let Some(path) = env::var_os("CRUMB_DB").filter(|path| !path.is_empty()) {
        let path = PathBuf::from(path);
        if !path.is_absolute() {
            bail!("CRUMB_DB must be an absolute path");
        }
        return Ok(path);
    }
    let base = BaseDirs::new().context("could not determine the user data directory")?;
    Ok(base.data_dir().join("crumb/crumbs.db"))
}

pub struct Store(Connection);

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            let mut builder = fs::DirBuilder::new();
            builder.recursive(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
            }
            builder
                .create(parent)
                .context("could not create crumb data directory")?;
        }
        // Create the database privately, with SQLite handling concurrent schema initialization.
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(path)
            {
                Ok(_) => (),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => (),
                Err(error) => return Err(error).context("could not create crumb database"),
            }
        }
        let mut db =
            Connection::open(path).with_context(|| format!("could not open {}", path.display()))?;
        db.busy_timeout(Duration::from_secs(5))?;
        let version = |db: &Connection| {
            db.pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))
        };
        match version(&db)? {
            0 | 1 => {
                let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
                let current = version(&tx)?;
                if current == 0 {
                    tx.execute_batch(SCHEMA)?;
                    let has_stderr: bool = tx.query_row(
                        "SELECT EXISTS (SELECT 1 FROM pragma_table_info('crumbs') WHERE name = 'last_stderr')",
                        [], |row| row.get(0),
                    )?;
                    if !has_stderr {
                        tx.execute_batch("ALTER TABLE crumbs ADD COLUMN last_stderr TEXT")?;
                    }
                }
                if current < 2 {
                    tx.execute_batch("ALTER TABLE crumbs ADD COLUMN handoff TEXT")?;
                    tx.pragma_update(None, "user_version", 2)?;
                }
                tx.commit()?;
            }
            2 => (),
            version => bail!("unsupported crumb database schema version {version}"),
        }
        Ok(Self(db))
    }

    pub fn insert(&self, crumb: &Crumb) -> Result<i64> {
        self.0.execute(
            "INSERT INTO crumbs (repo_root, branch, head_sha, note, active_location, last_command,
             last_exit_code, last_stderr, diff_stat, changed_files, tags, created_at, handoff)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                crumb.repo_root,
                crumb.branch,
                crumb.head_sha,
                crumb.note,
                crumb.active_location,
                crumb.last_command,
                crumb.last_exit_code,
                crumb.last_stderr,
                crumb.diff_stat,
                serde_json::to_string(&crumb.changed_files)?,
                serde_json::to_string(&crumb.tags)?,
                crumb.created_at,
                serde_json::to_string(&crumb.handoff)?,
            ],
        )?;
        Ok(self.0.last_insert_rowid())
    }

    pub fn resume(&self, repo: &str, branch: Option<&str>, pop: bool) -> Result<Option<Crumb>> {
        let scope = if branch.is_some() {
            "AND branch = ?2"
        } else {
            "AND ?2 IS NULL"
        };
        let latest = format!(
            "FROM crumbs WHERE repo_root = ?1 AND status = 'open' {scope}
             ORDER BY created_at DESC, id DESC LIMIT 1"
        );
        let crumb = if pop {
            self.0.query_row(
                &format!(
                    "UPDATE crumbs SET status = 'resolved', resolved_at = ?3
                    WHERE id = (SELECT id {latest}) RETURNING {COLUMNS}"
                ),
                params![repo, branch, now()],
                Crumb::from_row,
            )
        } else {
            self.0.query_row(
                &format!("SELECT {COLUMNS} {latest}"),
                params![repo, branch],
                Crumb::from_row,
            )
        };
        Ok(crumb.optional()?)
    }

    pub fn list(
        &self,
        repo: Option<&str>,
        include_resolved: bool,
        limit: u32,
    ) -> Result<Vec<Crumb>> {
        let scope = if repo.is_some() {
            "repo_root = ?1"
        } else {
            "?1 IS NULL"
        };
        let status = if include_resolved {
            ""
        } else {
            "AND status = 'open'"
        };
        let mut query = self.0.prepare(&format!(
            "SELECT {COLUMNS} FROM crumbs WHERE {scope} {status}
             ORDER BY created_at DESC, id DESC LIMIT ?2"
        ))?;
        let rows = query.query_map(params![repo, limit], Crumb::from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn done(&self, repo: &str, branch: &str, id: Option<i64>, all: bool) -> Result<usize> {
        let scope = if all {
            "?4 IS NULL"
        } else if id.is_some() {
            "id = ?4"
        } else {
            "id = (SELECT id FROM crumbs WHERE repo_root = ?1 AND branch = ?2 AND status = 'open'
                AND ?4 IS NULL ORDER BY created_at DESC, id DESC LIMIT 1)"
        };
        Ok(self.0.execute(
            &format!(
                "UPDATE crumbs SET status = 'resolved', resolved_at = ?3
                WHERE repo_root = ?1 AND branch = ?2 AND status = 'open' AND {scope}"
            ),
            params![repo, branch, now(), id],
        )?)
    }

    pub fn show(&self, id: i64) -> Result<Option<Crumb>> {
        Ok(self
            .0
            .query_row(
                &format!("SELECT {COLUMNS} FROM crumbs WHERE id = ?1"),
                [id],
                Crumb::from_row,
            )
            .optional()?)
    }

    pub fn clean(&self, days: u32) -> Result<usize> {
        Ok(self.0.execute(
            "DELETE FROM crumbs WHERE status = 'resolved' AND resolved_at < ?1",
            [now() - i64::from(days) * 86_400],
        )?)
    }
}
