use crate::db::{now, Crumb, Handoff};
use std::io::{self, Write};

fn age(timestamp: i64) -> String {
    let seconds = now().saturating_sub(timestamp).max(0);
    match seconds {
        0..=59 => "just now".into(),
        60..=3599 => format!("{}m ago", seconds / 60),
        3600..=86399 => format!("{}h ago", seconds / 3600),
        _ => format!("{}d ago", seconds / 86400),
    }
}

pub fn inline(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    for character in value.chars() {
        if character.is_control() {
            output.extend(character.escape_default());
        } else {
            output.push(character);
        }
    }
    output
}

fn block(value: &str) -> String {
    value.split('\n').map(inline).collect::<Vec<_>>().join("\n")
}

fn head(crumb: &Crumb) -> &str {
    if crumb.head_sha.is_empty() {
        "unborn HEAD"
    } else {
        &crumb.head_sha
    }
}

pub fn json(out: &mut impl Write, crumb: Option<&Crumb>) -> anyhow::Result<()> {
    serde_json::to_writer_pretty(&mut *out, &crumb)?;
    writeln!(out)?;
    Ok(())
}

fn summary(out: &mut impl Write, crumb: &Crumb) -> io::Result<()> {
    writeln!(
        out,
        "Breadcrumb #{} · {} · {} · {}",
        crumb.id,
        inline(&crumb.branch),
        age(crumb.created_at),
        crumb.status
    )?;
    writeln!(out, "  {}", inline(&crumb.note))?;
    let location = match crumb.handoff.files.as_slice() {
        [] => String::new(),
        [file] => format!(" · {}", inline(file)),
        files => format!(" · {} files to look at", files.len()),
    };
    let sha = head(crumb);
    let short_sha = sha
        .get(..8)
        .filter(|_| !crumb.head_sha.is_empty())
        .unwrap_or(sha);
    writeln!(
        out,
        "  {short_sha} · {} changed file(s){location}",
        crumb.changed_files.len()
    )?;
    if let Some(cmd) = &crumb.last_command {
        let exit = crumb
            .last_exit_code
            .map(|code| format!(" (exit {code})"))
            .unwrap_or_default();
        writeln!(out, "  $ {}{exit}", inline(cmd))
    } else {
        writeln!(out, "  Details: crumb show {}", crumb.id)
    }
}

fn handoff(out: &mut impl Write, details: &Handoff) -> io::Result<()> {
    if let Some(description) = &details.description {
        writeln!(out, "\nDescription\n{}", block(description))?;
    }
    if details.files.len() > 1 {
        writeln!(out, "\nFiles to look at")?;
        for file in &details.files {
            writeln!(out, "  {}", inline(file))?;
        }
    }
    if !details.tried.is_empty() {
        writeln!(out, "\nAlready tried")?;
        for attempt in &details.tried {
            writeln!(out, "  - {}", block(attempt).replace('\n', "\n    "))?;
        }
    }
    if let Some(next) = &details.next_step {
        writeln!(out, "\nNext step\n{}", block(next))?;
    }
    Ok(())
}

pub fn resume(out: &mut impl Write, crumb: &Crumb, quiet: bool) -> io::Result<()> {
    summary(out, crumb)?;
    if !quiet {
        handoff(out, &crumb.handoff)?;
    }
    Ok(())
}

pub fn list(out: &mut impl Write, crumbs: &[Crumb], all_repos: bool) -> io::Result<()> {
    if crumbs.is_empty() {
        return writeln!(out, "No breadcrumbs.");
    }
    for crumb in crumbs {
        let scope = if all_repos {
            format!("{} · {}", inline(&crumb.repo_root), inline(&crumb.branch))
        } else {
            inline(&crumb.branch)
        };
        writeln!(
            out,
            "#{:<4} {:<9} {:<9} {} · {}",
            crumb.id,
            age(crumb.created_at),
            crumb.status,
            scope,
            inline(&crumb.note)
        )?;
    }
    Ok(())
}

pub fn show(out: &mut impl Write, crumb: &Crumb) -> io::Result<()> {
    resume(out, crumb, false)?;
    writeln!(out, "\nRepository: {}", inline(&crumb.repo_root))?;
    writeln!(out, "HEAD: {}", head(crumb))?;
    writeln!(out, "Created: {} (Unix time)", crumb.created_at)?;
    if let Some(resolved) = crumb.resolved_at {
        writeln!(out, "Resolved: {resolved} (Unix time)")?;
    }
    if !crumb.tags.is_empty() {
        writeln!(
            out,
            "Tags: {}",
            crumb
                .tags
                .iter()
                .map(|tag| inline(tag))
                .collect::<Vec<_>>()
                .join(", ")
        )?;
    }
    if !crumb.changed_files.is_empty() {
        writeln!(out, "\nChanged files")?;
        for file in &crumb.changed_files {
            writeln!(out, "  {}", inline(file))?;
        }
    }
    if let Some(stat) = crumb.diff_stat.as_deref().filter(|stat| !stat.is_empty()) {
        writeln!(out, "\nDiff stat\n{}", block(stat))?;
    }
    if let Some(stderr) = &crumb.last_stderr {
        writeln!(out, "\nStderr\n{}", block(stderr))?;
    }
    Ok(())
}
