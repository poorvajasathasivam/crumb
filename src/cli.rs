use clap::{ArgGroup, Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "crumb", version, about)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Save a note and the current Git context.
    Drop {
        note: String,
        /// Add a file to look at, optionally followed by :line. Repeat as needed.
        #[arg(long = "file")]
        files: Vec<String>,
        /// Add a longer description of the situation.
        #[arg(long)]
        description: Option<String>,
        /// Record something you already tried and its result. Repeat as needed.
        #[arg(long)]
        tried: Vec<String>,
        /// Record the next step.
        #[arg(long = "next")]
        next_step: Option<String>,
        /// Record a command as text.
        #[arg(long, conflicts_with = "last_fail")]
        cmd: Option<String>,
        /// Add a label. Repeat to add multiple labels.
        #[arg(long = "tag")]
        tags: Vec<String>,
        /// Attach the last failed command recorded by the shell hook.
        #[arg(long)]
        last_fail: bool,
        /// Attach stderr from a file you captured.
        #[arg(long, value_name = "PATH")]
        stderr_file: Option<PathBuf>,
    },
    /// Show the newest open breadcrumb.
    Resume {
        /// Look on another branch in this repository.
        #[arg(long, conflicts_with = "all")]
        branch: Option<String>,
        /// Look across all branches in this repository.
        #[arg(long)]
        all: bool,
        /// Resolve the displayed breadcrumb.
        #[arg(long)]
        pop: bool,
        /// Show only the short reminder and stay silent if there is no open breadcrumb.
        #[arg(long)]
        quiet: bool,
        /// Print the breadcrumb as JSON, or null if there is none.
        #[arg(long, conflicts_with = "quiet")]
        json: bool,
    },
    /// List recent breadcrumbs in this repository.
    List {
        #[arg(long)]
        all_repos: bool,
        /// Include resolved breadcrumbs.
        #[arg(long)]
        resolved: bool,
        #[arg(long, default_value_t = 20)]
        limit: u32,
    },
    /// Resolve breadcrumbs on the current branch.
    Done {
        id: Option<i64>,
        #[arg(long, conflicts_with = "id")]
        all: bool,
    },
    /// Inspect a breadcrumb by ID.
    Show {
        id: i64,
        #[arg(long)]
        json: bool,
    },
    /// Configure optional Git, shell, and coding-agent integrations.
    Hook {
        #[command(subcommand)]
        command: HookCommand,
    },
    /// Delete resolved breadcrumbs older than a number of days.
    Clean {
        #[arg(long)]
        older_than: u32,
    },
}

#[derive(Subcommand)]
pub enum HookCommand {
    /// Install one or more integrations.
    #[command(group(ArgGroup::new("integration").args(["shell", "git", "agent"]).multiple(true).required(true)))]
    Install {
        #[arg(long, value_enum)]
        shell: Option<Shell>,
        #[arg(long)]
        git: bool,
        /// Teach repository coding agents to save and resume handoffs from chat.
        #[arg(long)]
        agent: bool,
    },
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Shell {
    Zsh,
    Bash,
    Fish,
}
