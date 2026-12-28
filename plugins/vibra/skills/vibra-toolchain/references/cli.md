# Working with the v0.0.3 CLI

Read the [command surface](https://github.com/nahharris/vibra/blob/main/docs/spec/05-tooling.md#command-surface)
for the grammar. `vibra --help` marks unavailable lines. `vibra reference commands`
reports the command inventory in VIBON. `vibra reference schemas` gives
the installed JSON schemas.

| Command | Use |
| --- | --- |
| `fmt PATH` | Preview one source or VIBON file. Add `--write` to apply. |
| `check [TARGET]` | Check the workspace or one target such as `@app`. |
| `lint [TARGET]` | Inspect findings and review proposed fixes before a write. |
| `test [TEST]` | Run all tests or one selector such as `@tests.greeting."greets by name"`. |
| `run [TARGET] [-- ARG...]` | Execute a binary entry on the interpreter. Tokens after `--` are its arguments. |
| `approve TARGET` | Review the proposed approval. Writing it records a trust decision. |
| `eval SUBJECT [--arg VIBON]...` | Evaluate a bounded pure expression with explicit operands. |
| `build [TARGET] [--target TRIPLE]` | Build for this host. Omit the target when the project has one binary. |
| `query SUBJECT` | Inspect an entity or position and its available metadata. |
| `reference KIND` | Read the grammar, diagnostic registry, commands, schemas or examples. |
| `edit` | Use `replace`, `insert`, `remove`, `plan`, `rename`, `imports` or `fix`. Inspect the preview and any approvals the write would void. |
| `help` | Read command availability, operations, profiles and schema identifiers. |

`project init`, `project inspect`, `project add`, `project remove`,
`project sync` and `mcp` are unavailable. Write project files directly.
The CLI has no backend selector for `run` or `test`.

## Reading a result

With `--format json`, read one envelope from stdout. Use the command's
versioned schema. Inspect `result`, `status`, `limits.complete` and
`diagnostics` before acting on the payload. Logs go to stderr. For
`run` the program streams are captured in the payload. The application
exit code is distinct from the CLI's exit code.

| Exit | Result | Action |
| --- | --- | --- |
| 0 | `@command.ok` | Read the successful payload. |
| 1 | `@command.diagnostics`, `@command.testFailed` | Inspect the diagnostics or selected test outcomes. |
| 2 | `@command.invalidInput` | Correct the invocation or selector. |
| 3 | `@command.operationalFailure` | Inspect startup, host, tool or memory limits. |
| 4 | `@command.unavailable` | Check the installed capability inventory. |
| 5 | `@command.trap` | Preserve a small reproducer and diagnostic origin. |
| 6 | `@command.programFailed` | Inspect the program's nonzero application code. |

A source diagnostic can have a file and primary span, related spans
and notes. A locationless diagnostic needs no guessed source position.
An invalid invocation has an empty payload and no diagnostic. Keep
unknown outcomes distinct from refuted claims and failed tests.
