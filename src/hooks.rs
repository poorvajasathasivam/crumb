use crate::{cli::Shell, git};
use anyhow::{bail, Context, Result};
use directories::BaseDirs;
use std::{
    env, fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

const GIT_HOOK: &str = include_str!("hooks/git.sh");
const ZSH_HOOK: &str = include_str!("hooks/zsh.sh");
const BASH_HOOK: &str = include_str!("hooks/bash.sh");
const FISH_HOOK: &str = include_str!("hooks/fish.fish");
const AGENT_INSTRUCTIONS: &str = include_str!("hooks/agent.md");
const GIT_MARKER: &[u8] = b"# >>> crumb post-checkout >>>";
const SHELL_MARKER: &str = "# >>> crumb shell hook >>>";

pub fn last_failure() -> Result<(String, i32)> {
    let path = env::var_os("CRUMB_LAST_FAIL")
        .context("install the shell hook and open a new shell before using --last-fail")?;
    let data = fs::read_to_string(path).context("could not read a recorded shell failure")?;
    let (status, command) = data
        .split_once('\n')
        .context("invalid shell failure record")?;
    let status = status.parse::<i32>().context("invalid shell exit code")?;
    if status == 0 || command.is_empty() {
        bail!("invalid shell failure record");
    }
    Ok((command.into(), status))
}

fn existing_file(path: &Path) -> io::Result<Vec<u8>> {
    match fs::read(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        result => result,
    }
}

pub fn install_git() -> Result<PathBuf> {
    let path = git::hook_path()?;
    let existing =
        existing_file(&path).with_context(|| format!("could not read {}", path.display()))?;
    let already_installed = existing
        .split(|byte| *byte == b'\n')
        .any(|line| line == GIT_MARKER);
    if !already_installed {
        let content = if existing.is_empty() {
            [b"#!/bin/sh\n".as_slice(), GIT_HOOK.as_bytes()].concat()
        } else {
            let end = existing
                .iter()
                .position(|&byte| byte == b'\n')
                .unwrap_or(existing.len());
            let shebang = String::from_utf8_lossy(&existing[..end]);
            let interpreter = shebang.strip_prefix("#!").unwrap_or_default();
            let is_shell = interpreter.split_ascii_whitespace().any(|word| {
                matches!(
                    word.rsplit('/').next(),
                    Some("sh" | "bash" | "dash" | "zsh" | "ksh")
                )
            });
            if !is_shell {
                bail!("{} already has a non-shell hook. Add 'crumb resume --quiet' to it for branch checkouts.", path.display());
            }
            [
                &existing[..end],
                b"\n",
                GIT_HOOK.as_bytes(),
                &existing[end..],
            ]
            .concat()
        };
        let target = if path.is_symlink() {
            fs::canonicalize(&path)?
        } else {
            path.clone()
        };
        write_hook(&target, &content)?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = fs::metadata(&path)?.permissions();
        if permissions.mode() & 0o100 == 0 {
            permissions.set_mode(permissions.mode() | 0o100);
            fs::set_permissions(&path, permissions)?;
        }
    }
    Ok(path)
}

fn write_hook(path: &Path, content: &[u8]) -> Result<()> {
    let parent = path.parent().context("hook path has no parent directory")?;
    fs::create_dir_all(parent)?;
    let staged = parent.join(format!(".crumb-post-checkout.{}", std::process::id()));
    let mut options = fs::OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let mode = fs::metadata(path).map_or(0o700, |metadata| metadata.permissions().mode());
        options.mode(mode | 0o100);
    }
    let mut file = options.open(&staged)?;
    let result = (|| -> io::Result<()> {
        file.write_all(content)?;
        drop(file);
        fs::rename(&staged, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&staged);
    }
    result.with_context(|| format!("could not install {}", path.display()))
}

fn append_block(path: &Path, marker: &str, content: &str) -> Result<()> {
    fs::create_dir_all(
        path.parent()
            .context("integration file has no parent directory")?,
    )?;
    let mut file = fs::OpenOptions::new()
        .read(true)
        .create(true)
        .append(true)
        .open(path)?;
    file.lock()?;
    let mut existing = Vec::new();
    file.read_to_end(&mut existing)?;
    if existing
        .split(|byte| *byte == b'\n')
        .any(|line| line.strip_suffix(b"\r").unwrap_or(line) == marker.as_bytes())
    {
        return Ok(());
    }
    let block = if existing.is_empty() {
        content.to_owned()
    } else {
        format!("\n\n{content}")
    };
    file.write_all(block.as_bytes())?;
    Ok(())
}

fn append_shell(path: &Path, script: &str) -> Result<()> {
    let block = format!(
        "{SHELL_MARKER}\n{}\n# <<< crumb shell hook <<<\n",
        script.trim_end()
    );
    append_block(path, SHELL_MARKER, &block)
}

pub fn install_agent() -> Result<PathBuf> {
    let root = PathBuf::from(git::Repo::discover()?.root);
    let override_path = root.join("AGENTS.override.md");
    let path = if existing_file(&override_path)?.is_empty() {
        root.join("AGENTS.md")
    } else {
        override_path
    };
    append_block(&path, "<!-- BEGIN CRUMB AGENT -->", AGENT_INSTRUCTIONS)
        .with_context(|| format!("could not update {}", path.display()))?;
    Ok(path)
}

pub fn install_shell(shell: Shell) -> Result<PathBuf> {
    let base = BaseDirs::new().context("could not determine the home directory")?;
    let home = base.home_dir();
    let path = match shell {
        Shell::Zsh => {
            let dir = env::var_os("ZDOTDIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.to_owned());
            let path = dir.join(".zshrc");
            append_shell(&path, ZSH_HOOK)?;
            path
        }
        Shell::Bash => {
            let hook = home.join(".crumb-bash-hook");
            append_shell(&hook, BASH_HOOK)?;
            let loader = r#"if [ -n "${BASH_VERSION-}" ]; then . "$HOME/.crumb-bash-hook"; fi"#;
            let profile = [".bash_profile", ".bash_login", ".profile"]
                .into_iter()
                .find(|name| home.join(name).is_file())
                .unwrap_or(".bash_profile");
            append_shell(&home.join(profile), loader)?;
            let rc = home.join(".bashrc");
            append_shell(&rc, loader)?;
            rc
        }
        Shell::Fish => {
            let config = env::var_os("XDG_CONFIG_HOME")
                .filter(|path| !path.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".config"));
            let path = config.join("fish/conf.d/crumb.fish");
            append_shell(&path, FISH_HOOK)?;
            path
        }
    };
    Ok(path)
}
