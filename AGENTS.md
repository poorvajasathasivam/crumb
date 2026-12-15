<!-- BEGIN CRUMB AGENT -->
## Breadcrumb handoffs

When the user says "save a breadcrumb", "save a crumb", or asks to leave a handoff in Breadcrumb, summarize the work from the current conversation and tool results. From the repository's current worktree, run one `crumb drop` with a short title and whichever of these fields apply:

- `--description` for the current situation, key findings, and open questions.
- Repeat `--file` for relevant repository-relative paths. Include line numbers when known.
- Repeat `--tried` for steps already taken and what each one showed.
- `--next` for the next concrete action.

Use facts supported by the conversation and tool results. Leave unknown fields out and keep secrets out of the note. Pass the text as literal arguments. Confirm the saved breadcrumb ID and branch after the command succeeds.

When the user says "resume my breadcrumb", "resume my crumb", or asks to continue from one, run `crumb resume --json`, check the current Git state, and use the saved handoff as context for the requested work. If the result is `null`, tell the user there is no open breadcrumb on this branch.
<!-- END CRUMB AGENT -->
