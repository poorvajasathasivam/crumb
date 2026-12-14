# crumb

Save a one-line note before leaving a Git branch. When you come back, `crumb resume` shows the latest open note and the context captured with it. Crumb runs locally, uses the Git executable on your PATH, and stores history in a bundled SQLite database.

## Install

With Rust and Git installed, run `cargo install --locked --path .` from this directory.

## Pick up where you left off

```sh
crumb drop "Check whether the retry drops the request ID" --file src/client.rs:42 --tag retry
crumb resume
crumb list
crumb show 1 --json
crumb done
```

- `drop` records the worktree root, branch, HEAD, changed paths, and staged and unstaged diff stats. Untracked files appear in the path list. Use `--cmd` to attach a command as text and repeat `--tag` to attach several labels.
- `resume --branch NAME` looks up another branch in this worktree. `resume --all` picks the newest open crumb across its branches. Add `--pop` to resolve the displayed crumb in the same operation.
- `list --resolved` includes resolved history. Use `--all-repos` to list across worktrees from any directory and `--limit N` to change the default limit of 20.
- `done [ID]` resolves the specified crumb or the newest open one on the current branch. `done --all` resolves all open crumbs on that branch.
- `show ID` displays full details. With `--json`, it emits structured data and Unix timestamps.
- `clean --older-than 30` prunes crumbs that were resolved more than 30 days ago.

Linked worktrees keep separate histories. Detached checkouts are grouped by commit, and a branch without commits can hold crumbs.

## Hand work off to a coding agent

Run `crumb hook install --agent` once per repository. This adds Crumb instructions to the project's `AGENTS.md` or its existing `AGENTS.override.md`. Start a new agent chat to load them.

- Say **“Save a crumb”** to have the agent fill in a handoff from the current chat and save it on your branch.
- Say **“Resume my crumb”** in a later chat to read the latest handoff on that branch and pick up from there.

You can still write the handoff yourself:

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
