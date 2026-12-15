# Breadcrumb

Save where you left off on a Git branch. Breadcrumb stores your note alongside the current commit, changed files, and diff summary. You can write the note yourself or ask your coding agent to fill it in from the current chat.

## Quick start

### 1. Install Breadcrumb

Once the first release is published, choose an installation method. Each installs the same `crumb` command.

**pip** installs a prebuilt wheel on supported platforms. Run this in a Python virtual environment:

```sh
python -m pip install breadcrumb-py
```

**Homebrew** builds Breadcrumb from the release tag. Homebrew installs the build dependencies:

```sh
brew tap poorvajasathasivam/crumb https://github.com/poorvajasathasivam/crumb.git
brew install poorvajasathasivam/crumb/breadcrumb
```

**Cargo** builds the crates.io package with Rust 1.89 or later and a C compiler:

```sh
cargo install --locked breadcrumb
```

Git is required at runtime. Run `crumb --version` to check the installation and `crumb --help` to see the commands.

### 2. Try it in a Git project

Open a terminal in any Git working directory and save a note:

```sh
crumb drop "Check whether the retry drops the request ID"
crumb resume
```

You should see the note you just saved. Later, `crumb resume` on that same branch brings it back. Run `crumb done` when you've finished the work.

### 3. Let your coding agent write the note

In the Git project where you want to use it, run:

```sh
crumb hook install --agent
```

This adds instructions to the project's `AGENTS.md` or its existing `AGENTS.override.md`. Start a new Codex chat in that project to load the instructions.

- Say **“Save a breadcrumb”**. The agent uses the current chat to fill in the summary, relevant files, what you tried, and the next step.
- In a later chat on the same branch, say **“Resume my breadcrumb”**. The agent reads the latest open handoff and picks up from there.

## CLI reference

- `drop` records the worktree root, branch, HEAD, changed paths, and staged and unstaged diff stats. Untracked files appear in the path list. Use `--cmd` to attach a command as text and repeat `--tag` to attach several labels.
- `resume --branch NAME` looks up another branch in this worktree. `resume --all` picks the newest open breadcrumb across its branches. Add `--pop` to resolve the displayed breadcrumb in the same operation.
- `list --resolved` includes resolved history. Use `--all-repos` to list across worktrees from any directory and `--limit N` to change the default limit of 20.
- `done [ID]` resolves the specified breadcrumb or the newest open one on the current branch. `done --all` resolves all open breadcrumbs on that branch.
- `show ID` displays full details. With `--json`, it emits structured data and Unix timestamps.
- `clean --older-than 30` prunes breadcrumbs that were resolved more than 30 days ago.

Linked worktrees keep separate histories. Detached checkouts are grouped by commit, and a branch without commits can hold breadcrumbs.

## Write a detailed handoff

Use the optional fields to record more context:

```sh
crumb drop "Investigate the 401 after token expiry" \
  --description "The first request works. The retry fails after refresh." \
  --file src/auth/refresh.rs:42 --file tests/auth_retry.rs \
  --tried "Reproduced with a short-lived token" \
  --tried "Checked cookie parsing. It passes." \
  --next "Check whether the retry sends the old Authorization header"
```

`crumb resume` shows the handoff. In a new agent chat, say “Run `crumb resume --json`, check the current Git status, and pick up from the next step.” With `--json`, each breadcrumb includes a `handoff` object. When there are no open breadcrumbs, the command prints `null`.

## Optional hooks

```sh
crumb hook install --git
crumb hook install --shell zsh
```

The Git hook honors `core.hooksPath` and shows a reminder on branch checkout. Installation preserves existing Bourne-style hooks. For a hook written in another language, call `crumb resume --quiet` from its branch-checkout handler.

The shell integration supports Zsh, Bash, and Fish. Open a new shell after installing it. Use `crumb drop "Investigate this failure" --last-fail` to attach the most recent failed command and its exit code from that shell session. Bash uses its command history, so a command omitted from history is unavailable to the hook. To include stderr, capture it explicitly and pass the file to `drop`.

```sh
./check 2>check.stderr
crumb drop "Check why validation failed" --last-fail --stderr-file check.stderr
```

## Storage

The default database is `$XDG_DATA_HOME/crumb/crumbs.db` on Linux, with `~/.local/share` as the default data directory. On macOS it is `~/Library/Application Support/crumb/crumbs.db`. Set `CRUMB_DB` to an absolute path to use a separate database.

## License

[MIT](LICENSE)

Maintainers can find the [release instructions](RELEASING.md) in this repository.
