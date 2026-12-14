use anyhow::{bail, Context, Result};
use std::{ffi::OsString, fs, path::PathBuf, process::Command};

pub struct Repo {
    pub root: String,
    pub branch: String,
}

pub struct Snapshot {
    pub branch: String,
    pub head_sha: String,
    pub changed_files: Vec<String>,
    pub diff_stat: String,
}

fn git(args: &[&str]) -> Result<Vec<u8>> {
    let output = Command::new("git")
        .args(args)
        .output()
        .context("could not run git")?;
    if !output.status.success() {
        bail!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(output.stdout)
}

#[cfg(unix)]
fn path(bytes: Vec<u8>) -> PathBuf {
    use std::os::unix::ffi::OsStringExt;
    PathBuf::from(OsString::from_vec(bytes))
}

#[cfg(not(unix))]
fn path(bytes: Vec<u8>) -> PathBuf {
    PathBuf::from(OsString::from(String::from_utf8_lossy(&bytes).into_owned()))
}

fn trim_newline(bytes: &[u8]) -> &[u8] {
    bytes.strip_suffix(b"\n").unwrap_or(bytes)
}

impl Repo {
    pub fn discover() -> Result<Self> {
        // Read both paths in one process for the common case.
        let output = git(&["rev-parse", "--absolute-git-dir", "--show-toplevel"])
            .context("could not find a Git worktree")?;
        let mut lines = trim_newline(&output).split(|byte| *byte == b'\n');
        let git_dir = lines.next().context("missing Git directory")?;
        let root = lines.next().context("missing worktree")?;
        let (git_dir, root) = if lines.next().is_some() {
            // A path contains a newline, so ask Git for each path separately.
            let git_dir = git(&["rev-parse", "--absolute-git-dir"])?;
            let root = git(&["rev-parse", "--show-toplevel"])?;
            (
                path(trim_newline(&git_dir).to_vec()),
                path(trim_newline(&root).to_vec()),
            )
        } else {
            (path(git_dir.to_vec()), path(root.to_vec()))
        };
        let head = fs::read(git_dir.join("HEAD")).context("could not read Git HEAD")?;
        let head = String::from_utf8_lossy(&head);
        let head = head.trim_end();
        let branch = match head.strip_prefix("ref: refs/heads/") {
            Some(branch) => branch.to_owned(),
            None => format!("detached:{head}"),
        };
        Ok(Self {
            root: root
                .to_str()
                .context("repository path is not UTF-8")?
                .to_owned(),
            branch,
        })
    }
}

pub fn snapshot(repo: &Repo) -> Result<Snapshot> {
    let status = git(&[
        "status",
        "--porcelain=v2",
        "--branch",
        "-z",
        "--untracked-files=all",
        "--ignore-submodules=none",
    ])?;
    let mut fields = status.split(|byte| *byte == 0);
    let head = fields
        .next()
        .and_then(|field| field.strip_prefix(b"# branch.oid "))
        .context("Git did not return the current HEAD")?;
    let head_sha = if head == b"(initial)" {
        String::new()
    } else {
        String::from_utf8_lossy(head).into_owned()
    };
    let branch = fields
        .next()
        .and_then(|field| field.strip_prefix(b"# branch.head "))
        .context("Git did not return the current branch")?;
    let branch = if branch == b"(detached)" && repo.branch != "(detached)" {
        format!("detached:{head_sha}")
    } else {
        String::from_utf8_lossy(branch).into_owned()
    };
    let mut changed_files = Vec::new();
    let mut staged = false;
    let mut unstaged = false;
    while let Some(field) = fields.next() {
        let (filename, renamed) = match field.first() {
            Some(b'1') => (field.splitn(9, |byte| *byte == b' ').nth(8), false),
            Some(b'2') => (field.splitn(10, |byte| *byte == b' ').nth(9), true),
            Some(b'u') => (field.splitn(11, |byte| *byte == b' ').nth(10), false),
            Some(b'?') => (field.get(2..), false),
            _ => continue,
        };
        if field[0] != b'?' {
            staged |= field[2] != b'.';
            unstaged |= field[3] != b'.';
        }
        let filename = filename.context("Git returned a malformed status record")?;
        changed_files.push(String::from_utf8_lossy(filename).into_owned());
        if renamed {
            fields
                .next()
                .context("Git did not return the original rename path")?;
        }
    }

    let mut stats = Vec::new();
    let flags = [
        "diff",
        "--stat",
        "--stat-width=1000",
        "--no-ext-diff",
        "--no-textconv",
        "--no-color",
        "--no-relative",
        "--ignore-submodules=none",
    ];
    if staged {
        let mut args = flags.to_vec();
        args.extend(["--cached", "--"]);
        stats.push(("Staged", git(&args)?));
    }
    if unstaged {
        let mut args = flags.to_vec();
        args.push("--");
        stats.push(("Unstaged", git(&args)?));
    }
    let diff_stat = stats
        .into_iter()
        .filter(|(_, stat)| !stat.is_empty())
        .map(|(label, stat)| format!("{label}:\n{}", String::from_utf8_lossy(&stat).trim_end()))
        .collect::<Vec<_>>()
        .join("\n");
    Ok(Snapshot {
        branch,
        head_sha,
        changed_files,
        diff_stat,
    })
}

pub fn hook_path() -> Result<PathBuf> {
    let output = git(&[
        "rev-parse",
        "--path-format=absolute",
        "--git-path",
        "hooks/post-checkout",
    ])?;
    Ok(path(trim_newline(&output).to_vec()))
}
