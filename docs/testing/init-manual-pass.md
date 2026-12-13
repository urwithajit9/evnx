# `evnx init`: manual test pass

The checklist the owner ran over `evnx init` 0.16.1 (39 tests, 2026-12-11 to
13), rewritten for 0.16.2 so it can be run again before a release. Most steps
are also replayed automatically on every CI run:

| What | Where |
|---|---|
| Every non-interactive step, with its checks | `tests/demos/run-init-manual-demo.sh` (scenes T01-T38), run by `cargo test --all-features --test init_manual_runner` |
| Menus, Esc, Ctrl+C, yes/no questions | `tests/init_pty.rs` (named in each scene) |
| What only a person can judge | the **By hand** lines below: colour, wording, how a screen reads |

So a release pass is: run the automated suite, then do the **By hand** lines
and T39, and log anything new as a finding.

## Before you start

```bash
evnx --version                  # the build under test
mkdir -p ~/evnx-init-test && cd ~/evnx-init-test
unset CI                        # some tests set it on purpose, one command at a time
```

Each test starts in a new empty folder: `mkdir T07 && cd T07`, then `cd ..`
at the end. After each command, `echo "exit=$?"` shows the exit code, and
`ls -A` shows what was written. Exit codes for init: 0 done or cancelled,
2 refused before any change, 4 a question nobody could answer, 130 Ctrl+C,
141 output closed early.

## The tests

Expected results are for 0.16.2. The finding ids (F02-a …) refer to
`init-0.16.1-manual-test-handoff.md` in the evnx project.

| ID | Area | Commands | Expect (0.16.2) |
|---|---|---|---|
| T01 | Setup | `evnx --version` | the version under test |
| T02 | Help | `evnx init --help` | five ways to choose (menu, `--blueprint`, `--with`, `--detect`, `--from-source`); `--dir` "must exist"; exit codes 0, 2, 4, 130, 141. **By hand:** reads well at 80 columns |
| T03 | List | `evnx init --list-components`, `evnx init --list-blueprints` | 58 components, aliases beside them, a pointer to `--list-blueprints`; each blueprint with its `--with` list; nothing written, also outside a project |
| T04 | List + flags | `--list-components --yes`; `--list-components --json \| jq .`; `--format json`; `--with nextjs`; `--blueprint t3_modern` | exit 0, 0 (valid JSON), 0, 2, 2 |
| T05 | Menu | `evnx init` at a terminal; Esc; `q`; Ctrl+C | Blank preselected. Esc and `q`: "Aborted. Nothing was written.", exit 0. Ctrl+C: the same line, exit 130, cursor back. **By hand:** the menu clears cleanly |
| T06 | Blank | `git init -q; evnx init` → Blank | `.env` 600, `.env.example`, `.gitignore` with `.env`, `.env~`, `.env.*` and the three `!.env*.…` lines, `.evnx.toml` with an empty `[vars]`; next steps name `.gitignore` in the commit step |
| T07 | No terminal | `evnx init </dev/null`; `evnx init </dev/null 2>/dev/null` | exit 4, the alternatives listed, ends "evnx stopped before making changes (exit 4)"; all on stderr, stdout empty |
| T08 | CI | `CI=1 evnx init`; `CI=true`, `CI=yes`, `CI=TRUE`; then `CI=0`, `false`, `no`, `off`, empty | the first four: "CI is set", exit 4. The rest are not CI: the menu at a terminal |
| T09 | `--yes`, rerun | `evnx init --yes` twice; `sha256sum` before and after; `evnx validate` | the second run "already set up", every file unchanged; validate: "No required variables declared yet" |
| T10 | Fresh clone | a hand-written `.env.example` (with a comment above a name), then `evnx init --yes`; `evnx align --check`; `evnx validate` | template byte-for-byte, `.env` a copy (600); the comment is that name's `[vars]` description; aligned; validate names the empty required key ("is empty"), exit 1 |
| T11 | Blueprint | `--blueprint t3_modern --yes` in `a/`, its `--with` list in `b/`; `diff -r a b` | identical; 20 variables; Vercel's tokens only as `# VERCEL_TOKEN=` under "Set in CI, not here" and not in `.env`; no `NEXT_PUBLIC_*` secret |
| T12 | Blueprint ids | `nope`, `t3_modrn`, `nextjs`, `""`, `"T3 Turbo"`, `T3_MODERN` | 2 (list), 2 (did you mean), 2 (use `--with`), 2 ("needs an id"), 0, 0 |
| T13 | `--with` forms | comma list, repeated `--with`, spaces, aliases `pg,next`, another order; `--with fastify` | all identical; `fastify` gives the Express / Fastify set |
| T14 | `--with` errors | `nextj`; `t3_modern`; `nextjs,nope,stripe`; `""`; `" "`; `nextjs,` | 2, 2, 2 (nothing written), 2, 2, 0 (empty items dropped) |
| T15 | `--with`, no `--yes` | `--with nextjs </dev/null`; `CI=1 … --with nextjs`; at a terminal, answer No | 4, 4 (the preview lists the names); No: "Aborted. Nothing was written.", 0 |
| T16 | Conflicts | `--with` + `--blueprint`; `--detect` + `--with`; `--json` + `--format pretty` | exit 2 each |
| T17 | Existing template | a hand-written `.env.example` and `.env`; `--with stripe --yes`; `--force`; at a terminal Yes then No to "Overwrite it?" | refusal names `evnx add service stripe`, says "tracked in git" only when it is; `--force` replaces the template, `.env` keeps its values and gains the names; No: "Kept .env.example. Nothing was written." plus the `evnx add` line, exit 0 |
| T18 | Browser prefixes | `--with nextjs,supabase`, `--with vite,supabase`, `--blueprint mern_v2` | `NEXT_PUBLIC_*` only on Next.js, `VITE_*` on Vite; no browser name or anon key secret; `MONGODB_URI` and `REDIS_URL` secret |
| T19 | Detect, Node | `package.json` with next, `@clerk/nextjs`, stripe; another with react, `@stripe/stripe-js` | the first: Next.js, Clerk, Stripe; the second: "Nothing detected … Nothing was written.", exit 0 |
| T20 | Detect, Python | pyproject with fastapi, sqlalchemy, psycopg, redis; one with fastapi, sqlalchemy; requirements.txt with Django | FastAPI + PostgreSQL + Redis; the SQLAlchemy note ends "name it: --with postgresql"; Django + PostgreSQL |
| T21 | Detect edges | `--detect --yes`; at a terminal, No to the detection | written; No: the abort line and "edit this list: evnx init --with nextjs" |
| T22 | Detect, no terminal | `package.json` with next; `evnx init </dev/null`; `CI=1 evnx init` | exit 4, "detected 1 component", the list ready as `--with nextjs` |
| T23 | From source, JS | `src/app.js` reading `process.env.X`, destructuring, `import.meta.env`, and `process.env[name]`; `--from-source` twice | names found with file:line; "1 dynamic read at src/app.js:6"; catalogued names keep "read at"; the second run changes nothing |
| T24 | From source, pydantic | a `Settings` class; one with `env_prefix="APP_"` | required follows the defaults; `APP_DATABASE_URL` gets `format = "url"` |
| T25 | From source conflicts | `--from-source --force`; `--with`; an empty folder | 2, 2; nothing found writes nothing, exit 0 |
| T26 | Dry run | `--dry-run --with nextjs,stripe`; `-n --yes`; `--dry-run </dev/null`; at a terminal | a per-file plan, nothing written; "would be created with no variables yet"; exit 4, suggestions keep `--dry-run`; the menu |
| T27 | JSON | `--json`; `--yes --json \| jq .`; `--with stripe --yes --json` over a hand-written template | 2; valid JSON with `template_action` and `gitignore_action`, stderr empty; exit 2 with `{"error": {…}}` on stdout |
| T28 | `--env-name` | `staging`; `.env.prod`; `../x`; `""` | `.env.staging` and `[defaults] env_name = "staging"`, then `validate` works; `.env.prod`; 2 (suggests `--dir`); 2 |
| T29 | Adoption | only `.env.development`; `evnx init --yes`; without a terminal | "Adopted .env.development", `.env.example` from its names with no values, `[vars]` recorded, the env file unchanged; 4 |
| T30 | `--dir` | `-C nope`; a read-only folder; `--dir sub` | 2, nothing created; 2, nothing written; a `folder    sub` line, next steps with `--dir sub` and `cd sub && evnx validate` |
| T31 | Removed flags | `-p x`, `--path x` | exit 2 with the `-C/--dir` hint |
| T32 | Monorepo | a root set-up, then `--with nextjs --dir apps/web`, `--with express --here --dir apps/api`; root `evnx validate` | each folder gets its own `.evnx.toml` ("its own project: … was not changed"); the root's validate still passes |
| T33 | No contract | `--yes --no-contract` | no `.evnx.toml`; next steps without it |
| T34 | Bad config | `.evnx.toml` with `[vars`; with `env_name = 5`; with an unknown key | 2 with file, line and caret; 2; 0 with a warning |
| T35 | `.gitignore` | an existing `.gitignore`; `touch .envrc .env.local`; then `echo '!.env' >> .gitignore` and rerun | the block appended; `.envrc` visible, `.env.local` ignored; no "already set up" tick, "line N re-includes it: !.env", exit 0 |
| T36 | Output | `-q`; `--no-color` and `NO_COLOR=1`; `--with nextjs --yes 2>&1 \| head -1` | nothing printed; no colour (**By hand**); exit 141 with all four files complete |
| T37 | Blueprint and Architect | at a terminal: Blueprint, Esc; Architect through every step, filter "stripe"; Esc at a step; Ctrl+C | Esc goes back to the menu; the filter narrows the list; Ctrl+C: abort line, 130. **By hand:** the screens |
| T38 | Odd input | `-C "my app/ünï"` (missing, then existing); `--yes --yes`; `--blueprint` twice; `--with stripe,stripe`; `aws,aws_advanced,redis,redis_pubsub,docker,docker_advanced`; `--with resend`; `CI=no` | 2 then 0; 0; 2; 0, no duplicates; 0, no duplicates; 0; not CI |
| T39 | Review | read every screen you saw | clarity, safety, discoverability, help matches behaviour; log findings |

## Commands used, explained

| Command | What it does |
|---|---|
| `echo "exit=$?"` | The exit code of the command just run |
| `CMD </dev/null` | Empty input: stdin is not a terminal, as in CI or a script |
| `CMD 2>/dev/null` | Drop stderr; a message that disappears was on stderr |
| `CMD >out 2>err` | Keep stdout and stderr apart (JSON on stdout, messages on stderr) |
| `VAR=value CMD` | Set an environment variable for that command only (`CI=1 evnx init`) |
| `CMD 2>&1 \| head -1` | Close the output after one line: provokes exit 141 on purpose |
| `${PIPESTATUS[0]}` | In `A \| B`, A's exit code (bash) |
| `sha256sum FILES > sums`, `sha256sum -c sums` | Fingerprint files, then check they are byte-for-byte unchanged |
| `diff -r a b` | Compare two folders; no output means identical |
| `stat -c '%a %n' FILE` | Permission bits (`600` = owner only) |
| `git init -q`, `git check-ignore -q FILE` | Make a repository; exit 0 when git ignores FILE |
| `git status --short -uall` | Every untracked file, inside untracked folders too |
| `jq -e . >/dev/null` | Exit 0 only for valid JSON |
| `awk '/^\[vars\./{n=$0} /^secret = true/{print n}' .evnx.toml` | The `[vars.NAME]` of every secret |
| `grep -oE '^(NEXT_PUBLIC\|VITE)_[A-Z0-9_]+' FILE` | Every browser-prefixed name |
| `chmod 555 DIR` / `chmod 755 DIR` | Make a folder read-only, then writable again |
| `cat > FILE <<'EOF'` … `EOF` | Write a fixture exactly as typed |
