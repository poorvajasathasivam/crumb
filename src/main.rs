mod cli;
mod db;
mod git;
mod hooks;
mod render;

use anyhow::{bail, Context, Result};
use clap::Parser;
use cli::{Cli, Command, HookCommand};
use db::{Crumb, Handoff, Store};
use git::Repo;
use std::{
    fs,
    io::{self, Write},
    process::ExitCode,
};

fn run(cli: Cli, out: &mut impl Write) -> Result<()> {
    match cli.command {
        Command::Drop {
            note,
            files,
            description,
            tried,
            next_step,
            cmd,
            tags,
            last_fail,
            stderr_file,
        } => {
            if note.trim().is_empty() || note.contains(['\r', '\n']) {
                bail!("the note must be a non-empty single line");
            }
            let repo = Repo::discover()?;
            let captured = git::snapshot(&repo)?;
            let (last_command, last_exit_code) = if last_fail {
                let (command, status) = hooks::last_failure()?;
                (Some(command), Some(status))
            } else {
                (cmd, None)
            };
            let last_stderr = stderr_file
                .map(|path| {
                    fs::read(&path)
                        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                        .with_context(|| format!("could not read stderr from {}", path.display()))
                })
                .transpose()?;
            let crumb = Crumb {
                id: 0,
                repo_root: repo.root,
                branch: captured.branch,
                head_sha: captured.head_sha,
                note,
                active_location: files.first().cloned(),
                last_command,
                last_exit_code,
                last_stderr,
                diff_stat: Some(captured.diff_stat),
                changed_files: captured.changed_files,
                tags,
                status: "open".into(),
                created_at: db::now(),
                resolved_at: None,
                handoff: Handoff {
                    description,
                    files,
                    tried,
                    next_step,
                },
            };
            let id = Store::open(&db::path()?)?.insert(&crumb)?;
            writeln!(out, "Dropped #{id} on {}", render::inline(&crumb.branch))?;
        }
        Command::Resume {
            branch,
            all,
            pop,
            quiet,
            json,
        } => {
            let repo = Repo::discover()?;
            let branch = if all {
                None
            } else {
                Some(branch.as_deref().unwrap_or(&repo.branch))
            };
            let path = db::path()?;
            let crumb = if path.try_exists()? {
                Store::open(&path)?.resume(&repo.root, branch, pop)?
            } else {
                None
            };
            if json {
                render::json(out, crumb.as_ref())?;
            } else if let Some(crumb) = crumb {
                render::resume(out, &crumb, quiet)?;
            } else if !quiet {
                writeln!(out, "No open breadcrumbs.")?;
            }
        }
        Command::List {
            all_repos,
            resolved,
            limit,
        } => {
            let root = if all_repos {
                None
            } else {
                Some(Repo::discover()?.root)
            };
            let crumbs = Store::open(&db::path()?)?.list(root.as_deref(), resolved, limit)?;
            render::list(out, &crumbs, all_repos)?;
        }
        Command::Done { id, all } => {
            let repo = Repo::discover()?;
            let count = Store::open(&db::path()?)?.done(&repo.root, &repo.branch, id, all)?;
            if let Some(id) = id.filter(|_| count == 0) {
                bail!("no open breadcrumb #{id} on the current branch");
            }
            writeln!(out, "Resolved {count} breadcrumb(s).")?;
        }
        Command::Show { id, json } => {
            let crumb = Store::open(&db::path()?)?
                .show(id)
                .with_context(|| format!("could not read breadcrumb #{id}"))?
                .with_context(|| format!("no breadcrumb #{id}"))?;
            if json {
                render::json(out, Some(&crumb))?;
            } else {
                render::show(out, &crumb)?;
            }
        }
        Command::Hook {
            command: HookCommand::Install { shell, git, agent },
        } => {
            if git {
                let path = hooks::install_git()?;
                writeln!(out, "Git hook installed at {}", path.display())?;
            }
            if let Some(shell) = shell {
                let path = hooks::install_shell(shell)?;
                writeln!(
                    out,
                    "Shell hook installed in {}. Open a new shell to activate it.",
                    path.display()
                )?;
            }
            if agent {
                let path = hooks::install_agent()?;
                writeln!(out, "Agent instructions installed in {}", path.display())?;
            }
        }
        Command::Clean { older_than } => {
            let count = Store::open(&db::path()?)?.clean(older_than)?;
            writeln!(out, "Pruned {count} resolved breadcrumb(s).")?;
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let mut out = io::stdout().lock();
    match run(Cli::parse(), &mut out).and_then(|()| Ok(out.flush()?)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error)
            if error
                .downcast_ref::<io::Error>()
                .is_some_and(|error| error.kind() == io::ErrorKind::BrokenPipe) =>
        {
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("crumb: {error:#}");
            ExitCode::FAILURE
        }
    }
}
