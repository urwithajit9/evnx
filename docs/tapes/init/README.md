# `evnx init` terminal recordings

[VHS](https://github.com/charmbracelet/vhs) tapes for the docs and the README,
one per flow the manual pass (`docs/testing/init-manual-pass.md`) walked by
hand. Each starts in a new temporary git repository and needs evnx 0.16.2 or
later on `PATH`.

| Tape | Shows | Manual test |
|---|---|---|
| `01-blank.tape` | the menu, Blank, the files and the `.gitignore` block | T05, T06 |
| `02-blueprint.tape` | `--list-blueprints`, a dry run, choosing a blueprint | T03, T11, T26 |
| `03-architect.tape` | Esc back to the menu, the services filter | T37 |
| `04-detect.tape` | detection from `package.json` | T19 |
| `05-from-source.tape` | `--from-source`, the dynamic-read note | T23 |
| `06-ctrl-c.tape` | Ctrl+C: the abort line, exit 130, nothing written | T05 |
| `07-monorepo.tape` | a sub-folder gets its own contract; the root still validates | T32 |

Render one, or all:

```bash
vhs docs/tapes/init/03-architect.tape
for t in docs/tapes/init/*.tape; do vhs "$t"; done
```

The GIFs are not committed: render them when the docs need them, from the
release being documented, so they show what that release does.
