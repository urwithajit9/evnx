# Changelog

All notable changes to evnx are documented here.
Format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Versioning follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

---

## [Unreleased]

## [0.17.1] - 2027-01-01

Fixes from a code review: how multi-line values are read, the scan
hook, and commands printed to copy. A patch, because it is fixes plus one opt-in
flag. A few cases that used to go wrong quietly now stop or ask; they are listed
under **Changed**, and under **Added** for `platform push`.

### Added

- **`evnx auth --help`** says how to keep two accounts on one machine: give each
  its own folder with `EVNX_CONFIG_DIR`. It was in the README only.
- **`evnx platform push --on-conflict stop|skip|overwrite`** says what to do with a
  variable that changed on Vercel since the last pull or push. Without it, `push` now
  asks about each one on a terminal, with the time it changed; with `--yes` or no
  terminal it still stops (exit 14). `--yes` alone never replaces such a change.

### Fixed

- `validate`'s messages about browser prefixes had long runs of spaces in the
  middle of a sentence.
- **`evnx rename`** refuses a new name that starts with a digit (exit 2): a shell
  cannot use it. It was accepted, and `validate` warned afterwards.
- **A multi-line quoted value ends at its closing quote.** With a comment after
  that quote, or one closing quote forgotten, the variables below it vanished
  from every command: `set` could delete them, and `validate --fix` could write
  a placeholder over a working value.
- **Parse errors no longer repeat text from the file**, only the line number and
  the kind of problem. A private key pasted without quotes is one problem, and
  no line of it is listed as a variable by `undo` or `restore --inspect`.
- **`evnx scan`** also reads comments after a value and lines it cannot parse
  in `.env` files. `--history` no longer skips a file whose content also sits at
  an excluded path.
- **`evnx scan hook install`** puts its block first in an existing hook, makes
  the hook executable, writes to `.husky/<hook>` in husky projects, and passes
  the push list on to the rest of the hook (git-lfs).
- **Commands evnx prints to copy** keep the file, folder, project and server of
  the run that printed them, and quote them.
- `add` no longer prints values in its retry message, and refuses a bare value
  given where a name belongs.
- `sync` writes the reference, not the expanded value, when a value holds
  `${NAME}`, and copies no number under a secret-looking name.
- `remove` and `rename` stop (exit 2) on a file with a line they cannot read,
  and include `.env.<name>` files that are links.
- `add`, `sync` and `validate --fix` take the same lock as `set`.
- `validate --fix` no longer takes `REPORT_…` for a port or `todos` for a
  placeholder, and changes only the line in use when a name is repeated.
- `align` refuses a move that would change a value.
- `template` no longer stops on accented letters; `convert -o -` writes to
  standard output; `convert --base64` and `--transform` keep secrets marked as
  secret; Kubernetes keys such as `YES` are quoted.
- `doctor` exits 2 when git cannot answer, and adds the template exceptions
  after `.env.*`. `spec set` keeps the comments above a field.
- `init` keeps a `.bak` copy before it adds to an existing `.env`.
- `platform push` notices a variable added or a Secret changed on Vercel since the
  last pull (see `--on-conflict` above), and says what was changed after a failed create.
- `cloud push` and `cloud pull` refuse a `[cloud] file` outside the project.

### Changed

- A bare `"` inside a multi-line `"…"` value is an error. Put single quotes
  around the value.
- `scan hook install` refuses a hook that is not a shell script (exit 2).
- `migrate --skip-existing` with `--overwrite` is a usage error (exit 2); a
  rejected GitHub token exits 10; `auth delete-account` exits 4 when the
  confirmation is wrong.

## [0.17.0] - 2026-12-28

New: Modal support, `evnx rename`, `evnx spec set` and `evnx set --generate`.
Also every fix from a manual pass over `evnx init` (39 scenarios). A minor
release because of the new commands, and because several defaults change; each
is listed under **Changed**. There was no 0.16.2.

### Added

- **`evnx set NAME --generate[=BYTES]`** makes a new random value (32 bytes, 64
  hex characters; 16 to 128) for a secret the project makes itself, and never
  prints it. An empty or placeholder value is replaced with no question; a
  real one asks. A name someone else issues a value for (`STRIPE_KEY`) is
  refused. `set --fill --generate` does every name it may, with no questions,
  and `g` does one while filling.
- **`generate = "hex"`** (or `"hex:48"`) under `[vars.NAME]`: the project makes
  this value itself, so `set --generate` and `validate --fix` may too.
  `validate` now suggests `evnx set NAME --generate` instead of `openssl`.
- **`evnx init --list-blueprints`** (and `--json`): every blueprint id, its
  name and the `--with` list it stands for. `--blueprint` takes an id in any
  case or a display name (`T3 Turbo`); brand names are aliases (`resend`,
  `openai`, `s3`, `spring`, `gitlab`, `lemonsqueezy`).
- **`nextauth` and `jwt` components** (aliases `authjs`, `next-auth`,
  `jsonwebtoken`); `--detect` finds them. The catalogue has 59 components.
- **Deploy credentials as template comments:** Vercel, Railway and Fly
  tokens are listed under `# ── Set in CI, not here ──` in the template, never
  in `.env` or the contract; names the runner or platform sets itself
  (`GITHUB_TOKEN`, `NEXT_PUBLIC_VERCEL_ENV`, GitLab's `CI_*`) are no longer
  written.
- **`init --json` / `add --json`:** `template_action` and
  `gitignore_action`; a failed `init --json` prints `{"error": {"code",
  "exit", "message"}}` on stdout.
- **Adoption creates a template** from `.env.<name>`'s names (placeholders,
  never values) and records `[vars]`.
- **`--from-source`** locates computed reads (`process.env[key]`), infers a
  prefixed name (`APP_DATABASE_URL`) from the catalogue, and keeps "read at
  file:line" beside the catalogue's description.
- **Architect:** Esc goes back to the mode menu; the services list can be
  filtered first. The confirmation lists the names it will write.
- **Ctrl+C during init** prints "Aborted. Nothing was written." and exits
  130 (new, documented exit code).
- **`evnx spec set NAME field=value…`** changes fields of one variable in
  `.evnx.toml` and nothing else: comments, order and line endings stay.
  `--unset FIELD` takes one out, `--create` declares a new name, `-n` prints
  the changed lines, `evnx undo .evnx.toml` reverts.
- **`evnx rename OLD NEW`** renames a variable where it stands, keeping its
  value, quotes, comments and `export`; `${OLD}` in other values follows.
  `--all` covers every env file, the template and the contract; `--code` lists
  the source lines that still say the old name.
- **Modal.** A `modal` component and an `ai_inference_modal` blueprint;
  `--detect` finds a Modal app in the project folder. `[targets.modal]` in
  `.evnx.toml` says which variables a Modal Secret holds, and
  `evnx migrate --to modal` sends them through the `modal` command: checked
  first, in a private temporary file, never on a command line. A Secret that
  exists is replaced only with `--overwrite`, and Modal replaces it whole.
  `--print-only` prints a script instead. Exit 10 when nobody is signed in.
- **`evnx spec export --modal-required-keys`** prints the names as a Python
  list for `modal.Secret.from_name`, and `spec check` warns where
  `[targets.modal]` and `[vars]` disagree.
- **`evnx platform status --modal`** says whether a Modal Secret holds what the
  env file has now, and which names changed (exit 1). Modal gives no values
  back, so evnx keeps its own record of each push in `.evnx/targets.json`:
  names and digests keyed with a key on this machine, never a value. `set` and
  `validate --fix` say when a name they changed is sent to Modal.
- **`evnx doctor --modal`** reads the Modal app file: settings read at import,
  secrets on a subprocess's command line, `Secret.from_dotenv`, missing
  `required_keys` and five more (M001 to M009). `--fix` adds `required_keys`,
  and nothing else. In a Modal project `doctor` also checks where the token is
  kept.
- **Scan rules** `modal-token-secret` and `modal-token-id` (low confidence).

### Changed

- **`spec init` and `init` read "optional" comments** in the template
  (`optional`, `leave unset`, `leave empty`, `can be empty`): the variables
  under one are `required = false`. A name with `SECRET`, `PRIVATE` or
  `SERVICE_ROLE` under a browser prefix gets `secret = true` and a note.
- **The `huggingface` component writes `HF_TOKEN`**, which Hugging Face tools
  read, not `HF_API_TOKEN`. In a project with the old name, `validate` gives
  the command: `evnx rename HF_API_TOKEN HF_TOKEN --all`.

- **A folder without its own `.evnx.toml` gets one.** `init` in
  `apps/web` no longer records into the root's contract (which made the
  root's `validate` demand the folder's names); the root's is unchanged.
  `--here` is kept and now changes nothing.
- **`.gitignore`:** `init` and `doctor --fix` write `.env`, `.env~` and
  `.env.*` instead of `.env*`, so `.envrc` stays visible. An existing `.env*`
  block is still recognised.
- **`init -C <dir>`** refuses a folder that does not exist (exit 2)
  instead of creating it.
- **Answering No to replacing the template writes nothing** and prints the
  exact `evnx add …` that adds what was asked for.
- **`--detect` with nothing detected writes nothing** (exit 0).
- **`validate`:** a placeholder in an optional variable is a warning, not an
  error; a URL that still holds a sample password (`user:password@`) is an
  error when the variable is required, never auto-fixed. "is empty" for an
  empty value; "No required variables declared yet" for a project with none.
- **Catalogue:** framework components carry framework names only; a name
  with a real default (`PORT=3000`) is optional; PostgreSQL requires only
  `DATABASE_URL`; browser-prefixed names and anon, publishable and site keys
  are never secret; MongoDB, Redis and RabbitMQ samples show
  `user:password@`, so they are marked secret as `DATABASE_URL` is.
  `mern_v2` and `django_enterprise` are renamed to match their components.
- **Template footer:** `# Generated by evnx v<version>`, no date and time.
- **`--env-name X`** records `[defaults] env_name = "X"` when nothing else
  sets a default, so the next `validate` reads `.env.X`.
- One closing line for every init stop: "evnx stopped before making
  changes (exit N)". Help text rewritten (modes, `--dir`, `--yes`,
  `--force`, `--dry-run`, exit 4).

- **`evnx sync` copies safe defaults into the template:** a whole number (up to
  12 digits), `true` or `false`, and any value the contract marks
  `secret = false`. They became `0`, `false` or `YOUR_VALUE_HERE`. The run names
  each one. Never copied: a name with `secret = true`, a debug switch, a number
  under a password, secret or PIN name, and any value `evnx scan` would report.
  ⚠️ A secret made only of digits under another name is copied: mark it
  `secret = true`.

- **`evnx migrate --to X`** reads the env file without asking where from, at a
  terminal as in CI. A bare `evnx migrate` still asks.

### Fixed

- **`evnx sync`** no longer crashes on a long path with non-English letters, and
  the box around the names lines up when colours are on.
- **`evnx set`** says "would change" while it is still asking, and the command
  to copy keeps the size given to `--generate`.
- **`evnx remove`** names only the places that still hold the value: git history
  when a commit has the file, vault versions when a vault is linked, the `.bak`
  copy as exposed only when git would take it.
- Undo hints for `.evnx.toml` show a short path; `sync --yes` and `migrate`
  messages reworded.
- **`evnx sync`** fills a `# NAME=` line of the template where it stands. It
  added the name a second time at the end.
- **`init --from-source`** no longer proposes a name the template lists as
  `# NAME=` (an optional setting).
- **`evnx add service ""`** and the like say that no id was given, exit 2.
  `add framework ""` crashed, and `add service ""` said "Nothing to add" with
  exit 0.
- **`evnx set`** with no terminal: the command to copy keeps `--env`,
  `--env-name` and `--dir`. It left them out, so it changed the default file.
- **`cloud unlink` and `cloud link OTHER` drop `[cloud] file`.** It belongs to
  the vault it was bound with; kept, a bare `push` sent the old vault's file
  to the new one. Linking the same vault again keeps it.
- **`cloud push`:** when a push would remove most keys and there is no
  terminal, the command to copy names the file (`--env`). It left it out, so
  it pushed the default file.
- **`vault create`** suggests `evnx cloud link <vault>`; it printed a `--vault`
  flag that `link` does not have.
- **`auth status` with an API token** works against a server that answers
  tokens with key material only (it stopped on ``missing field `user_id` ``).
- **A locked account** (exit 14) ends "the account is locked", not "the server
  holds a newer version".
- `CI=no` and `CI=off` no longer count as CI.
- `--with ""` is refused instead of writing a blank project.
- `--env-name ../x` suggests `--dir`, which init has.
- Dry-run suggestions keep `--dry-run`.
- `--list-components --json` prints JSON; `--yes` is accepted with it, and
  `--yes --yes` everywhere.
- A `.gitignore` line that re-includes `.env` is named, and no "already set
  up" tick is printed beside it.
- `validate`'s "Files parsed" line is no longer padded to the terminal width,
  and `-q` no longer prints it on a terminal.
- `set` and the other commands that write no longer warn that a template
  (`.env.example`, or the file `[defaults] example` names) is readable by
  other users.
- `evnx remove` takes `--env FILE`, as `set`, `get` and `validate` do.
- `validate` and `scan` no longer flag publishable keys under a browser
  prefix (`VITE_`, `NEXT_PUBLIC_`, …): Supabase `sb_publishable_…` and `anon`
  JWTs, Stripe and Clerk `pk_…`, Mapbox `pk.…`, Sentry DSNs and Firebase
  `AIza…` web keys. Their secret twins (`sb_secret_…`, `service_role`, `sk_…`)
  still fail, and a secret pasted under a `*_PUBLISHABLE_KEY` name says so.
- The contract's `secret` now decides `public_secret`: `secret = false`
  silences it, and `secret = true` fails any real value under a public prefix.
  `secret = false` on a value that still looks like a secret key is the new
  `contract_secret_mismatch` warning.

### Security

- **`evnx add` protects an existing `.env`.** When git would commit the env file
  it writes to, `add` now adds evnx's `.env` rules to `.gitignore`, as it does
  when it creates one. It wrote a `.gitignore` for the backup copy only.
- serde_json 1.0.157 (RUSTSEC-2026-0649, -0650, -0659); pin-project-lite
  0.2.19 (0.2.16 was yanked).

## [0.16.1] - 2026-12-06

A patch release that makes 0.16 steadier: fixes from a review of every command
(env-file writes, `scan` baselines and fingerprints, `run` signals, help text that
matched behaviour), the evnx-crypto 0.3 upgrade, and small opt-in additions
(`--skip-without-env`, the `evnx-align` hook, `[spec] hints`). No default changed,
so 0.16.x scripts and CI keep working; that is why this is a patch (see
docs/RELEASING.md, "During stabilisation").

### Added

- **`evnx validate --skip-without-env`** and **`evnx align --skip-without-env`**:
  with no env file, say so and exit 0 instead of exit 2, for pre-commit hooks
  in a fresh clone (as `sync`, `diff` and `doctor` already do). Not for CI,
  where a check that never ran must not pass.
- **Field suggestions in the variable contract:** `spec init`, `init` and
  `add` now list, under each `[vars.NAME]`, the fields the table does not set,
  commented out, as `sshd_config` does: `# description = "…"` from the
  comment right above the line in `.env.example` (not evnx's own
  `(required)` marker; a UTF-8 BOM is skipped), `# format = "url"` when the
  name or a sample points to one, `# secret = true`, and
  `# environments = ["production"]`. Uncomment a line to make it so; each one
  either does what its note says or (`# format =` with nothing to suggest)
  fails to parse. A short block above the first table lists the fields once.
  `spec check` adds one line when the contract still has such a line with a
  value commented out under a table (`-v` names them; the exit code does not
  change). A contract with hints off, or written by hand, gets no such line. Off with
  `[spec] hints = false` in `.evnx.toml`, or `spec init --no-hints`.
- **A pre-commit hook for `align`:** `evnx-align` runs
  `evnx align --check --skip-without-env`, which writes nothing and fails the
  commit when `.env` is out of the template's order.

### Changed

- **JSON stability rule, written down:** an added optional key never raises
  `schema_version`; removing or renaming a key, or changing its type, does
  (`docs/STABILITY.md`). During 0.16.x a patch may add small opt-in flags and
  settings that change no existing default (`docs/RELEASING.md`).
- **`evnx validate` warns about a secret-like name under a browser prefix,
  whatever its value.** `NEXT_PUBLIC_API_SECRET=changeme123` or
  `PUBLIC_DB_PASSWORD=hunter2` used to pass because the value did not look
  real; the variable still ships to the browser once the real value is set.
  A name such as `*_SECRET`, `*_PASSWORD`, `*_TOKEN`, `*_KEY` or one holding
  PRIVATE, under `NEXT_PUBLIC_`, `VITE_`, `PUBLIC_`, `REACT_APP_`,
  `EXPO_PUBLIC_` and the other public prefixes, is now a warning
  (`public_secret`) that names the prefix and the framework. Publishable,
  public, anon and site keys are left alone. A real-looking secret value there
  is still the error it was, reported once.
- **`evnx commands --json`** lists each argument's other `--long` spellings in
  a new `long_aliases` key (`vault revoke --with`, `vault share --user`, the
  hidden `--password-file`), so a checker built on it accepts them. `schema`
  stays 1: an added optional key does not raise it (see `docs/STABILITY.md`).
  (`public_secret_name`) that names the prefix and the framework. It has its
  own type, so `--ignore public_secret_name` turns it off and leaves the
  `public_secret` error for a real-looking secret value in place. Publishable,
  public, anon and site keys are left alone, and so are names that end in
  `_URL`, `_URI`, `_ENDPOINT`, `_MODE` or `_ENABLED` (`REACT_APP_TOKEN_URL`,
  `EXPO_PUBLIC_PRIVATE_MODE`). A real-looking secret value there is still the
  error it was, reported once.

### Fixed

- **Help that did not match what the command does:** `evnx set --help` said
  nothing outside the file is touched (in a git repository it adds `*.bak` to
  `.gitignore`) and did not say a `# NAME=` placeholder is filled in place;
  `sync --prune` without a terminal and without `--yes` exits 4, not 2 (help
  and README); `platform push --help` called `--prune` "coming"; `add --help`
  ran its subcommand list into one paragraph and left out `import`, and
  `add custom --help` / `add import --help` ran their examples together;
  `railway` is marked experimental in every `--to` list; `cloud run --help`
  now says every vault key is injected on top of the inherited environment,
  and points to `--include`; `cloud` and `platform` no longer end with a period
  in `evnx commands`.
- **`evnx doctor --fix --yes`** is accepted, as on every other command that
  writes (`doctor --fix` asks nothing).
- **`evnx spec init -n` / `--dry-run`** print the contract and write nothing,
  as `--stdout` does.
- **`evnx remove X`** no longer asks "Did you mean X?" when X is only in a file
  out of scope; the line that says where it is stays.
- **`evnx platform diff` says `create`** for a key only the local file has, the
  word `platform push` uses (`--format json` keeps `"add"`).
- **`evnx migrate --to github`:** a run stopped because secrets already exist
  (without `--overwrite` or `--skip-existing`), or because GitHub listed too
  many, now ends with "evnx stopped before making changes" instead of "No
  verdict". The migrate banner says what it does: it prints a provider's own
  commands, or uploads to GitHub.
- **`evnx auth login` without a terminal** says to pass `--email` and
  `--password-stdin` (or use a token in CI) instead of "IO error: not a
  terminal".
- **`evnx sync -q` prints nothing on a successful write.** It printed the
  "Variables to Add", "Only in …" and "Missing Variables" boxes. Under
  `--check` they still print, since there they are the finding.
- **`evnx run -q` keeps the warning about proxy and certificate variables.**
  `-q` hides notices, and its help says warnings still print.
- **`evnx platform` with no Vercel token exits 10** ("not signed in"), as
  its help says. It exited 2.
- **`evnx get` no longer says it "stopped before making changes".** It never
  changes anything. A secret read without `--reveal` (still exit 4) now ends
  with "evnx did not print the value", and so does a name on a line evnx
  cannot read (still exit 2).
- **`evnx run` with masking exits when the command does.** A background
  process the command started (`sh -c 'server &'`) kept the output pipes open,
  and evnx waited for it after the command had exited or been stopped by a
  forwarded SIGTERM, so a cancelled CI job kept running. evnx now copies what
  the command wrote and exits with its status.
- **`--skip-without-env --format json` prints a JSON document.** `validate`,
  `align`, `diff`, `doctor` and `sync --check` printed nothing on stdout when
  they skipped, so a `jq` step got empty input. They now print
  `{"run": …, "skipped": true, "reason": "…"}`. `-q` hides the skip line, as
  it hides every other line on success.
- **`evnx set` fills a `# NAME=` placeholder where it stands.** `evnx align`
  writes `# KEY=` for a name the file lacks; `evnx set KEY=…` used to append
  a new line and leave the placeholder, so a second `align` was needed. Only
  an empty, commented-out assignment of that exact name is filled, and only
  when there is one; otherwise the value is appended as before. A `# KEY=`
  line inside another variable's quoted multiline value belongs to that value
  and is never filled. (`set --fill`
  uses the same writer.) `evnx sync --direction reverse` does the same: a name
  with a placeholder is filled in place, and only the others go under
  `# Added by evnx sync` (the heading is left out when nothing is appended).
  `evnx add` (custom, service, framework, blueprint) does the same for a name
  that has a placeholder: it is filled in place, and only the other names are
  appended.
- **The `evnx-validate` pre-commit hook no longer blocks a fresh clone.** Its
  file filter also matches `.env.example`, so committing the template with no
  `.env` ran `evnx validate --strict` and exited 2; it now passes
  `--skip-without-env`.
- **`evnx align --help`** said a `.bak` that `.gitignore` does not cover is
  refused; in a git repository align adds `*.bak` to `.gitignore` and goes on,
  and the help now says so.
- **`evnx align` reports the keys that really move.** With a template
  `HOST, PORT, DB` and a file `DB, PORT, HOST`, the report said
  `moved PORT line 2 → 2` and left DB out; it now lists DB and HOST and never
  calls a key that keeps its line moved. The aligned file and `--check` were
  already right.
- **`evnx init` detects PostgreSQL from psycopg 3** (`psycopg`,
  `psycopg[binary]`, `psycopg-binary`, `psycopg-pool`) and MySQL from the
  Python drivers `mysqlclient`, `pymysql`, `aiomysql` and `asyncmy`. In
  `pyproject.toml` it now also reads `[project.optional-dependencies]`,
  `[dependency-groups]` and Poetry's `dev-dependencies` and
  `[tool.poetry.group.*.dependencies]`, and Python names are compared as PyPI
  does (`Psycopg_Pool` is `psycopg-pool`). SQLAlchemy without a driver
  proposes no database and says so in one line.
- **`evnx init --from-source` reads pydantic-settings classes.** A field of a
  `class Settings(BaseSettings)` such as `database_url: str` is now proposed
  as `DATABASE_URL` (it used to find nothing), with the `env_prefix` from
  `model_config = SettingsConfigDict(...)` or `class Config` in front, an
  `alias=` or `validation_alias=` used as written, and the name kept as
  written under `case_sensitive=True`. A field with a default (`= None`,
  `= False`, `Field(default=...)`) is proposed as optional, and so is each
  name of an `AliasChoices("A", "B")`, since pydantic needs only one. Methods, nested
  classes, `ClassVar` and private `_fields` are skipped.
- **`evnx init --from-source`** no longer proposes a prefix as a variable: a
  pydantic-settings `env_prefix="MYAPP_"` in a config file was listed as
  `MYAPP_`. A name ending in `_` is never proposed.
- **`evnx remove` keeps the neighbouring comments in `.evnx.toml`.**
  Removing a variable took the suggestion lines of the table above it, left
  its own under that table, and, for the first variable, deleted the comment
  block at the top of the file. Now only the removed table's own lines go.
- **`evnx validate --fix` fills a `# NAME=` placeholder where it stands**, as
  `set`, `sync --direction reverse` and `add` do, instead of appending the
  name at the end and leaving the placeholder (which `align --check` then
  reported).
- **A fresh `evnx init` project passes `evnx align --check`** (and so the
  `evnx-align` pre-commit hook). The `.env` that `init` writes now has the
  template's comment lines under its own first line; it used to write
  `# (required - must be set)` on a line of its own where the template says
  `# … (required)`. `evnx align` on a `.env` written that way by an older
  `init` now replaces those lines with the template's instead of keeping both.
- **A read-only env file is refused by every command that edits it.**
  `evnx align`, `evnx validate --fix` and `evnx sync` replaced a file whose
  mode had no write bit, while `set`, `remove` and `add` refused it. All of
  them now stop with "… is read-only, so nothing was changed" (exit 2) before
  writing anything.
- **`evnx add` and `evnx sync` keep a `.bak` of the `.env` they change**, as
  `evnx set` does, and record it for `evnx history`. `evnx undo` used to go
  back to the copy from an earlier `set`, dropping every name added since;
  it now reverts only the last change.
- **`evnx sync` keeps a CRLF file CRLF.** The lines it added to a file with
  Windows line endings ended in LF, and `evnx align` then refused the file
  for its mixed line endings.
- **`evnx validate` no longer calls an empty optional variable a
  placeholder.** `OPT=` with `required = false` in `.evnx.toml` (as
  `init --from-source` writes for a field with a default) failed with
  "OPT looks like a placeholder". An empty value is still a placeholder for a
  variable that is required, or that has no contract.
- **`evnx add` masks the template values it reports.** When a name was
  already in `.env.example` with another value, the message and the JSON
  `existing` and `new` fields printed both values in full, a URL's password
  included. They are now masked as `evnx validate` masks them
  (`postgres://user:***@host/db`, `***` for a secret).
- **`evnx add` no longer drops a name the template has with another value.**
  The template keeps its value, as before, but the name now also reaches
  `.env` (with the template's value, or filling a `# NAME=` placeholder
  there). It used to reach neither file, the summary said "already present",
  and `evnx validate` then reported it missing.
- **`evnx align` no longer breaks a `${VAR}` reference.** Moving a key below
  another key whose value uses it (for example an extra `HOST` moved to the
  end, below `URL=http://${HOST}/x`) left a file that `get`, `run` and
  `validate` could not read, and `align --check` passed it. `align` now
  refuses such a move (exit 2), names both keys, and writes nothing.
- **`evnx scan`: an `evnx:allow` marker at the end of a line covers that line
  only.** It used to silence the same rule on the next line too, so a second,
  real key right below a test key was not reported. A marker on a line of its
  own still covers the line below it. A marker's warning (no reason, unknown
  reason code) is printed once, with the marker's own line number.
- **`evnx scan` names a file the same way however the path was typed.** A
  baseline written at the root no longer reports every finding as new from
  `cd sub && evnx scan ..` or with `--baseline ../.evnx/baseline.json`:
  fingerprints and baseline entries name files from the project root. Without
  a `.evnx.toml`, the default baseline and `.evnx/rules` are found at the top
  of the git repository rather than in the current folder, so
  `--update-baseline` from a subfolder updates the root's baseline. SARIF
  names files from the project root (`app.yml`, not `../app.yml` or
  `./app.yml`); its fingerprints are unchanged for a scan run at the root.
  The `location` and `file` fields still show the path as typed.
- **`evnx scan --update-baseline` on a narrower run no longer drops accepted
  findings.** Run on one path, with `--severity` or `--confidence`, with
  `--staged` or with `--history`, it replaced the whole baseline with what
  that run saw, so the next full scan failed on findings already accepted. An
  entry is now removed only when the run read its file with no severity or
  confidence floor and did not find it, or when the file is gone; everything
  else is kept. The line it prints says how many entries were added, removed
  and kept, and, when one value sits on several lines, `3 findings, 2 unique
  (1 duplicate fingerprint)`.
- **`evnx scan` reports a percent-encoded value that holds a key once.** A
  value such as `k%3Dsk_live_…%26x%3D1` was reported twice with the same
  fingerprint, once as written and once decoded.
- **`evnx scan` next steps fit where the file is.** Outside a git repository
  the scan no longer advises `git filter-repo` and a force push; it says to
  remove the keys from the history of the repository the files live in, if
  any. In a repository, a source file such as `app.yml` is no longer deleted
  from all history: the advice is `git filter-repo --replace-text`, which
  keeps the file and removes the key; env files and key files are still
  removed whole. A repository with no remote is not told to force push.
- **`evnx scan` finds a password in a URL with an empty user name**, such as
  `redis://:PASSWORD@host:6379/0`, the usual way to write a Redis URL.
- **`evnx scan` no longer calls a private-key header with a few bytes under
  it a live key.** A body too short to be a key is reported with medium
  confidence and "looks like a key header; the body is too short to be a
  key". Severity is unchanged.
- **`evnx scan --staged <path>`** with a path that does not exist and that git
  does not know exits 2, as a walk does; it used to say "nothing staged" and
  exit 0, so a typo passed a gate.
- **`evnx scan --history`** in a repository with no commit yet says "no
  commits yet, nothing scanned" and exits 0, instead of git's "ambiguous
  argument 'HEAD'" and exit 2. The `scanning` line names a file changed in
  several commits once.
- **`evnx scan -q`** no longer prints the dimmed `config` line. When a
  committed `.evnx.toml` weakens the scan, that is said as a warning.
- **`evnx scan hook status`** mentions the other hook when it is installed
  (`also installed: …/pre-push`), and says that `hooks.evnx-scan false` turns
  off both hooks. `evnx scan hook --help` points pre-commit and prek users at
  the `evnx-scan` hook id.
- **`evnx scan` next steps for a staged env file** no longer say "leave it
  git-ignored" about a file git does not ignore; they say to make sure
  `.gitignore` covers it.
- **`evnx scan --help`:** `--exclude` no longer shows
  `[default: .env.example]`, which read as if passing `--exclude` stopped
  skipping the template; the `.env.example` family is always skipped.
- **`evnx scan` folder walks skip `.mypy_cache`, `.pytest_cache`,
  `.ruff_cache` and `.tox`**, like `__pycache__` (unless git tracks files in
  them). They hold tool output, and their files filled the `scanning` line.
- **`evnx commands --json`** marks `scan rules add` and `scan rules update`
  as `local-with-network`: both download a rule pack over https.
  `MYAPP_`. A name ending in `_` is never proposed, whatever reads it
  (`process.env.MYAPP_`, `os.getenv("CFG_")`).

### Security

- **RUSTSEC-2026-0620** (curve25519-dalek 4.1.3, AVX-512 backend) is
  recorded in `.cargo/audit.toml`: that backend is compiled only by a nightly
  compiler, and every evnx release is built with stable, so no released binary
  contains the affected code.
- **evnx-crypto 0.3** (ed25519-dalek 3, x25519-dalek 3, curve25519-dalek 5.1)
  for cloud: the fixed curve25519-dalek. Keys, signatures and wraps are the
  same bytes as before, so vaults written by 0.16.0 open, and 0.16.0 reads
  what this version writes (a new test opens a vault written by 0.16.0's
  evnx-crypto 0.2.1). Only `crypto_box` (the GitHub sealed box behind
  `migrate`) still reaches curve25519-dalek 4.1.3, until it has a stable
  release on version 5; the audit entry now names only that path.

---

## [0.16.0] - 2026-11-27

A minor release: `scan` finds more (inside encoded values, more GitLab tokens),
reports less noise (checksum stand-ins, lockfiles), and its JSON is
`schema_version` 3; a "no" at a confirmation prompt exits 4. Read "Breaking"
before upgrading scripts and CI.

### Breaking

- **A "no" at a confirmation prompt now exits 4.** These commands printed
  "Cancelled" and exited 0 when you answered no: `vault delete`, `vault leave`,
  `vault revoke`, `vault rekey`, `org seats`, `org remove`, `org delete`,
  `org leave`, `cloud push` (the shrink question and the production-file
  question), `cloud delete-version`, `auth rotate-master-password`,
  `auth token revoke`, `auth sessions revoke`, `auth sessions revoke-others`
  and `auth devices disavow`. They now exit 4 after the same message, like
  `set`, `remove` and `platform`. A script that treated a "no" as success
  should accept 4 or pass `--yes`.
- **Classic GitHub tokens that fail their checksum are no longer findings.** A
  value that starts `ghp_`, `gho_`, `ghu_` or `ghr_` and has 36 characters after
  it carries a checksum in its last six. A value whose checksum does not match
  was never issued by GitHub, so it is dropped like a placeholder, whatever the
  variable is called. A value that matches is reported with high confidence.
  `ghs_` tokens and other lengths are not judged. CI that gated on made-up
  `ghp_` values in test files now passes; real tokens are unaffected.
- **More GitLab tokens are found.** New rules for feed tokens (`glft-`),
  incoming email tokens (`glimt-`), agent for Kubernetes tokens (`glagent-`),
  workspace tokens (`glwt-`, GitLab 18.2 and later), SCIM tokens (`glsoat-`),
  feature flags client tokens (`glffct-`) and OAuth application secrets
  (`gloas-`). The runner rule also finds `glrtr-` tokens, and the personal
  access token rule finds the routable form that ends in `.` and nine
  characters. CI that passed may now fail: accept what is not a secret with
  `evnx:allow` or `--update-baseline`.
- **Secrets inside encoded values are found.** A value of 16 to 4096
  characters that is base64, hex or percent-encoded text is decoded once, and
  the text is checked against the format rules (known prefixes, private-key
  headers, connection strings), not against names or entropy. Binary results
  such as images and hashes are dropped. Such a finding says "found inside a
  base64-encoded value, decoded once" and carries `encoded` in JSON. CI that
  passed may now fail: baseline what is not a secret.
- **The confidence shown can move one level.** A finding on a line with an
  `Authorization` or `Bearer` header, an HTTP client call or a connection
  string is shown one level higher; one in a file under a `test`, `tests`,
  `mock`, `spec` or `fixtures` folder one level lower (name, entropy and
  medium findings only). Nothing is dropped, and the exit code, the
  `--confidence` floor and the summary counts use the level before the hint.
  Pretty, JSON and SARIF output show the moved level; JSON lists the hints in
  `context` and the earlier level in `confidence_before_context`.
- **Scan JSON is `schema_version` 3.** Findings that are allowed or in the
  baseline carry `reason_code`, and `summary.by_reason` counts them. Every
  finding has `file` and `line` (a number, or `null` when it is not known)
  beside `location`, so a script need not split that string, and a finding in
  a YAML, JSON, TOML or notebook file has `key_path` (`app.db.password`), also
  when it was found inside an encoded value (`config.yaml:3
  (app.aws.encoded_key)`). A
  finding may also carry `encoded` (`base64`, `hex` or `url`), `context` and
  `confidence_before_context`, and under `--history` `commit`, `blob`,
  `commit_time` and `git: "history"`; `effective_config` has
  `rules_digest`. Each new field is left out when it does not apply. The `run`
  header is unchanged. The SARIF output now lists allowed and baseline
  findings as suppressed results, with the reason as the justification.
- **YAML reader replaced.** evnx reads YAML (scan of `.yml`/`.yaml`, `init`'s
  compose detection, `add import`) with `yaml-rust2` instead of the deprecated
  `serde_yaml`. The rules are the same: YAML 1.2, so `yes`, `no`, `on` and
  `off` are text and are scanned; `true`, `false`, `null` and numbers are not;
  anchors are resolved; the merge key `<<` is not applied; every `---`
  document is read; a key given twice makes scan read the file as text. What
  differs, for edge files only: a tab right after `key:` is now a syntax error,
  so scan reads that file as text and `add import` refuses it; a key that is a
  list or a mapping is refused the same way; an integer too large for 128 bits
  no longer sends the file to the text scan; a numeric or `~` key is named as
  written in a finding's location (`1.10`, `~`, not `1.1`, `null`). The unsafe
  C port `unsafe-libyaml` is no longer in the build, and a YAML error names a
  line, a column and a fixed reason.

### Added

- **The SBOM is attached to each release archive** as a signed CycloneDX
  attestation: `gh attestation verify <archive> -R urwithajit9/evnx
  --predicate-type https://cyclonedx.org/bom`.
- **`evnx add custom NAME --from-file <path|->` and `evnx set NAME --from-file
  <path|->`** read one value from a file or from standard input: a certificate,
  a private key, a service-account JSON. Several lines are fine; the value is
  written double-quoted with `\n` escapes, so `evnx get` and every dotenv
  reader get it back exactly. At most 64 KiB; one final line break is dropped
  (`--keep-trailing-newline` keeps it); a binary file needs `--base64`; the
  command takes exactly one NAME and no `NAME=value`. The value is never
  printed: a dry run says `118 bytes, 4 lines`. A source file inside a git
  repository that is tracked or not ignored gets a warning.
- **`evnx set --fill`** asks, in file order, for every name in `.env` whose
  value is empty or a placeholder (`YOUR_KEY_HERE`, `changeme`: the rule
  `validate` uses). A secret-looking name is typed with no echo, and Enter
  skips one; `--only <glob>` narrows the names. Nothing is written until the
  last answer, in one atomic write with one `.bak`, and Ctrl-C before that
  writes nothing. Afterwards it prints `validate`'s summary when a template
  exists. It needs a terminal: with none, or under `--yes` or `--json`, it
  exits 4 and names `--dry-run` (which lists the names it would ask for) and
  `evnx set NAME`. A name only in the template is not added (`evnx sync
  --direction reverse` adds it); the run lists those. `--json` carries
  `filled`, `skipped`, `remaining` and `missing`: names only.
- **`evnx add import <FILE|->`** adds many variables from one file to `.env`:
  `.env`, `.properties`, INI, JSON, YAML (flat, nested with `__`, a Kubernetes
  Secret with base64 `data`, a docker-compose `environment:`, a GitHub Actions
  `env:`) and CSV. A YAML number is written as the file has it (`1.10`, not
  `1.1`). Names become UPPER_SNAKE; `--from` names the format,
  `--section`, `--only` and `--exclude` narrow it. Collisions, arrays, `null`,
  binary values and invalid names are refused (exit 2, nothing written); names
  `.env` already has are kept and reported; `.env.example` gets placeholders.
  `--dry-run` and `--json` give a source-to-name mapping and never a value.
  A tracked source file with secrets gets a warning to untrack it and rotate
  them.
- **`evnx add import` reads a `web.config`** (`.config`, `.xml`, or
  `--from web-config`): the `<add key value>` entries of
  `<configuration><appSettings>`, with `<clear/>` and `<remove key>` applied
  in order and the last `<add>` of a key counting. Entities are decoded;
  comments and CDATA are skipped; `<connectionStrings>` is not read. A UTF-8
  byte-order mark and UTF-16 files are accepted. An error names a line and a
  column, never a value.
- **`evnx cloud delete-version --latest`** (admin) deletes the latest version of
  a vault. The question names the version that becomes the latest and asks for
  the vault's full name; `--yes` skips it for CI. A vault with one version is
  refused, and `delete-version N` for the latest still refuses and points to
  `--latest`. The version deleted is always the number listed, so a push in
  between is never the one removed. This machine stops warning about the
  version it deleted; other machines still see the "latest went down" warning,
  which now says an admin may have deleted it.
- **`evnx cloud watch --on-change -- <COMMAND>...`** runs a command once for
  each reported change. It runs directly, not through a shell, like `evnx run`;
  it gets `EVNX_WATCH_VAULT` and `EVNX_WATCH_VERSION` and no other `EVNX_*`
  variable. It finishes before the next poll, so changes that arrive meanwhile
  are one call. A failing command prints one warning and watching goes on. With
  `--once` it runs when the vault is past the latest version this machine has
  seen.
- **`evnx config show`** prints every effective setting with its source: the
  built-in default, a line of `.evnx.toml`, the user's `config.toml`, an
  environment variable, a global flag, or a scan policy file. `--json` has the
  usual `run` header, a `files` list, the `settings` and any warnings for
  unknown keys. Credentials are shown only as `set (hidden)` or `not set`, and
  a server URL that does not validate is refused without being quoted.
- **`evnx scan --history [RANGE]`** scans the files git history added or
  changed instead of the files on disk: `--history origin/main..HEAD`,
  `--history v0.15.0..`, a bare `--history` for everything reachable from
  `HEAD`, or `--history all` for every ref. Each distinct file version is read
  once, whole, and reported against the oldest commit that has it
  (`path@abc1234:LINE`). A secret that was added and later removed is still
  found: rotate it, then rewrite history. Paths limit it to files under them;
  outside a repository it exits 2.
- **A bare `scan --history` builds on the last clean scan.** It reads only
  the commits made since the last clean history scan of this clone, kept in
  `.git/evnx/history.json` (never committed), unless the rules, the scan
  settings or the baseline changed; `--full` reads all history again. The
  baseline now records a hash of the rule set it was written under
  (`rules_digest`); it stays `schema_version` 1, and an older evnx ignores the
  field.
- **`evnx scan hook install --pre-push`** installs a git `pre-push` hook that
  scans the commits being pushed (what each ref adds beyond the remote). A push
  is blocked for secrets in them, and when the scan cannot run.
  `EVNX_SCAN_BYPASS="<reason>" git push` pushes anyway: the reason is required,
  and it is logged with the time and the commits to `.git/evnx/bypass.log`.
  `hook uninstall` and `hook status` take `--pre-push` too. `scan --history`
  asks git whether a remote already has the file with that key: if none does,
  the next steps are "Take the keys out of <file>, then rewrite the local
  commits that hold them: git commit --amend" (or `git rebase -i <commit>^`
  when it is not the last commit), then "Then push as usual: no remote has
  these commits, so no force push or git filter-repo is needed". History a
  remote already has, and a repository with no remote, get the history-rewrite
  steps (`git filter-repo`, then a force push). The hook's own line reads "Fix
  the commits as the next steps above say".
- **`evnx vault revoke --all-vaults --user <email>`** removes someone from
  every vault where you can see them, in one command. It lists the vaults
  first, with the ones it must skip and why (your role does not allow it, they
  are the owner or an admin like you, or a member who stays has no
  post-quantum key yet), asks once, reads the master password once, then
  revokes and re-keys each vault in turn. It stops at the first failure and
  prints what was revoked, what failed and what was not attempted; the exit
  code is the failure's. It exits 1 when a vault was skipped, because the
  person still has access there, and 0 when they are in no vault you can see.
  `--no-rekey`, `--yes`, `--password-stdin`, `--dry-run` (reads only, sends no
  change) and `--json` (vault names and results) work as for one vault, and
  `vault revoke <vault>` takes `--dry-run` and `--json` too. Your own address
  is refused: use `evnx vault leave`.
- **`evnx vault revoke` ends with a "rotate at the source" checklist.**
  Revoking cannot recall what the person could already read, so it lists the
  names of the credentials in the vault, grouped by who issued them, with the
  page where each is replaced when evnx knows one (`STRIPE_SECRET_KEY` under
  Stripe, `AWS_SECRET_ACCESS_KEY` under AWS); names it cannot place are listed
  as "provider not known", and names that do not look like credentials are
  listed on one line. Only names are shown, never a value. The names come from
  every version in the vault, read while it is re-keyed, so no second password
  is asked; with `--no-rekey` they are the names the server recorded at each
  push, and the output says they were not checked. A version deleted earlier
  is not covered, and the output says so. `--json` carries the list as
  `rotate` (name, provider, url, vaults), with `other_names` and
  `rotate_notes`.
- **A server that refuses an old evnx is explained.** An evnx server can answer
  HTTP 426 Upgrade Required when the CLI is older than it accepts (every
  request already names the version in its `User-Agent`). evnx then says
  which version is running, the minimum when the server gives one
  (`minimum_version` in the error body), and that `evnx update` prints the
  upgrade command for the way it was installed, and exits 11.

### Changed

- The `evnx-scan-push` hook in `.pre-commit-hooks.yaml` now scans the commits
  being pushed (`evnx scan --history`, from `PRE_COMMIT_FROM_REF` to
  `PRE_COMMIT_TO_REF`) instead of the files on disk with SARIF output.
- `evnx run --help` and `evnx cloud run --help` show `-- <COMMAND>...` in the
  usage line again; running with no command is still a usage error.
- The `API` line that names a non-default Vercel API address is no longer
  printed for a loopback address (`127.0.0.1`, `::1`, `localhost`), where the
  token does not leave the machine.
- `doctor --help` says that `--all` validates a project that has only a
  `[vars]` contract in `.evnx.toml` and no template.
- **Every built-in scan rule declares keywords.** The scan tries a rule only on
  text that contains one of its literal prefixes (one pass for all rules),
  instead of running every expression everywhere. Findings do not change. A
  test fails for a rule with no keywords unless it is listed with a reason.
- Progress bars use `indicatif` 0.18, which no longer pulls in the
  unmaintained `number_prefix` crate. Output is unchanged.
- **`scan`'s `scanning …` line names git-ignored files apart.** It listed a
  `.env` that git ignores beside the files that are counted. The counted files
  now come first, and the ignored ones a walk read and only summarised follow
  on the same line: `scanning ./.gitignore, ./leak-test.txt · git-ignored
  (summarised only): ./.env`. Each list still ends "and N other files" when it
  is long. With `--include-ignored` they are counted and listed with the rest.
- **`scan` advises a history rewrite only for a real key match.** Revoke,
  `git filter-repo` and force push are now given only for a finding in a file
  git has committed (or outside a repository) that a format rule matched by
  its value with high confidence. A committed finding flagged by a variable
  name, by entropy or with lower confidence gets "Check <file>" instead, with
  how to accept it if it is not a secret (`evnx:allow <rule-id>
  reason=used-in-tests`, or `evnx scan --update-baseline`), and is said to be
  in a test folder when it is. When both kinds are found, the rewrite steps
  name only the files with a key match.
- **Lockfiles get the key-format rules only.** In `package-lock.json`,
  `npm-shrinkwrap.json`, `pnpm-lock.yaml`, `yarn.lock`, `bun.lock`,
  `Cargo.lock`, `poetry.lock`, `uv.lock`, `Pipfile.lock`, `composer.lock`,
  `Gemfile.lock` and `go.sum`, in any folder, `scan` no longer judges a key by
  its name or a value by its entropy: a package such as
  `@radix-ui/react-password-toggle-field` was reported as a high "Sensitive
  config key". Every format rule still runs, so a password in a `resolved`
  registry URL or a real key is still found. JSON `files[]` gives such a file
  the note "lockfile: only key-format rules, no name or entropy checks", and
  `-v` prints it.
- **`doctor` says "git would commit it" for an env file git does not
  ignore**, instead of "NOT in .gitignore": the answer is git's own, so a
  global excludes file or `.git/info/exclude` counts. The line reads
  `.env is not ignored: git would commit it (security risk)`, also in
  `doctor --format json` `details`. When a backup such as
  `.env.bak-20261120` is one of them, `doctor --fix` adds `.env*.bak*` to
  evnx's block in `.gitignore`, beside `.env*`, and makes the copies
  owner-only: mode 600, or on Windows, where doctor checks no modes, an
  owner-only ACL. evnx's own `*.bak` entry is unchanged.
- **Refusals that name the next command end with "evnx stopped before making
  changes (exit 2). Run one of the commands above."** instead of "No verdict:
  evnx stopped at the error above. This is not a clean result.", which read as
  a crash: `scan hook install` where pre-commit or prek manages the hook,
  `spec init` when `.evnx.toml` already has `[vars]`, `parse --values` on a
  terminal, and `migrate --to github` with names GitHub reserves. The exit code
  (2), the message and JSON output are unchanged.
- **`scan hook status` reads `.pre-commit-config.yaml`.** When pre-commit or
  prek runs `evnx-scan`, `evnx-scan-installed` (or, with `--pre-push`,
  `evnx-scan-push`) from it, the status says so with the `rev`, such as
  "installed through pre-commit: .pre-commit-config.yaml runs evnx-scan (rev
  v0.11.0)", instead of "not installed". A rev older than the running evnx
  gets "rev v0.11.0 is older than this evnx (X.Y.Z): set rev: vX.Y.Z in
  .pre-commit-config.yaml"; a hook in the file that no manager has installed
  gets "run `pre-commit install` (or `prek install`)". The file is only read.
- **`validate` and `init` name `evnx set --fill` for placeholder values.**
  When `validate` finds a placeholder, its next steps add "Fill in the
  placeholder values: evnx set --fill" (with `--env FILE` for a file other than
  `.env`), and the "Needs your input" step ends with the same command. `init`'s
  first next step is now "Fill in the placeholder values in .env: evnx set
  --fill" (with `--dir DIR` when it wrote into another folder) instead of
  "Edit .env and replace placeholder values".
- **`doctor` suggests `evnx init --yes` for a missing `.env` beside a
  template**, instead of `evnx sync --direction reverse`, which only copies the
  names. `init --yes` keeps the template, writes `.env` from it and adds the
  `.gitignore` lines and the contract. For `doctor DIR` it is
  `evnx init --yes --dir DIR`.
- **`parse --show-values` implies `--values`.** On its own it was a usage
  error asking for `--values`; it now prints the values, also to a terminal.
- **The `config` line names `[scan]` settings only for `scan`.** Every command
  printed `config .evnx.toml (scan.exclude=1 patterns)`; other commands now
  print `config .evnx.toml` (with any `vars.secret=false` note). Counts read
  "1 pattern", "1 built-in detector", "1 variable".
- **A template line with only a name says how to write it.** `TEST_VAR` alone
  on a line is still a parse error ("missing '=' separator"); the error now
  adds "To list a name with no value, write it as `TEST_VAR=`", in `spec init`
  and every command that reads a file the same way. The name is repeated only
  when it is a valid key that does not look like a credential.

### Fixed

- The `scanning` line writes paths with `/` on Windows too, as finding
  locations already do.
- A backup passphrase in `EVNX_PASSWORD` is no longer removed from evnx's own
  environment while it is read (that needed `unsafe`); `run` still keeps every
  `EVNX_*` variable out of the command it starts.
- **`add custom NAME=value` now writes the value to `.env` when the template
  lists NAME with another value** (such as an empty `NAME=`). It used to report
  a template conflict and write nothing.
- **`scan` no longer reads evnx's own files.** A rule pack added with
  `evnx scan rules add` holds example keys, so a scan of the project reported
  them from `.evnx/rules/` and exited 1. A walk, `--staged` and `--history` now
  leave out the rule files in `.evnx/rules/`, `.evnx/rules.lock`,
  `.evnx/baseline.json`, `.evnx/backups.json` and `.evnx/platform/vercel.json`,
  and say so once ("evnx's own files in .evnx/ are not scanned"). Packs are
  still checked against their sha256 in `rules.lock`. Other files under
  `.evnx/` are scanned. A file named on the command line is read, as always;
  `--include-ignored` does not change this.
- **`validate` no longer compares backups as environments.** A dated copy
  such as `.env.bak-20261120` was read as an environment file, so `validate`
  warned "B is in .env but not in .env.bak-20261120" and suggested
  `evnx remove B --all`, which would have edited the backup. Backups
  (`.env.bak`, `.env.bak-*`, `.env.bak.<n>`, and any file recorded in
  `.evnx/backups.json`) are now left out of that comparison, of
  `remove --all`, and of the environments `--env-name` lists. `validate` names
  them once instead, as plaintext backups of the file it checks ("delete them
  or keep them git-ignored"), unless git ignores every one.
- **`scan` no longer tells you to rewrite history for a file that is only
  staged.** A key in a file that was added but never committed (a hook blocked
  the commit, or the repository has no commits yet) came with revoke,
  `git filter-repo` and force push. Those steps are now given only when a commit
  on some branch or tag holds the file. A staged-only file gets "Unstage
  <file>: git restore --staged <file> (git rm --cached <file> before the first
  commit)", then "move the values into .env", and "rotate it" only if the key
  was shared another way. `scan --staged` follows the same rule: a staged
  change to a file that is already in a commit keeps the history steps.
- **`doctor` outside a git repository no longer says "run: git add
  .env.example".** The template check now reports, as information, "Not a git
  repository: whether .env.example is tracked was not checked", instead of a
  warning about tracking in a repository that does not exist.
- **`auth token create` names one password variable in its CI example.** It
  said "with EVNX_MASTER_PASSWORD and EVNX_KEY_BUNDLE", then piped
  `$EVNX_PASSWORD` (the backup passphrase variable) into `--password-stdin`.
  It now reads "Use it in CI, with EVNX_MASTER_PASSWORD and EVNX_KEY_BUNDLE (or
  EVNX_KEY_BUNDLE_FILE) set as CI secrets:" followed by
  `evnx cloud pull --vault <vault>`, which reads `EVNX_MASTER_PASSWORD` itself.
- **`auth sessions list` and `auth devices list` line up again.** Their time
  columns were narrower than a time such as `2026-11-23 03:05 UTC`, so every
  column after the first sat to the right of its header.
- **`migrate -o FILE` says where the commands went and how to run them.** It
  printed a heading such as "Run these commands:" with nothing under it, and
  next steps that said "Run the printed commands". With `-o` the heading is
  gone, the line reads "Commands written to FILE: review them, then run
  `sh FILE`", and the next steps say "Review FILE, then run it: `sh FILE`",
  for every destination that prints commands (AWS, GCP, Azure, Heroku, Vercel,
  Doppler, Infisical, Railway).
- **A `platform push` conflict names the commands for the same target.** When
  a variable had changed on Vercel, the advice was `evnx platform diff --to
  vercel` and `evnx platform pull --to vercel`, which look at development
  whatever the push used. Both now carry the push's `--target`, and its
  `--project`, `--team`, `--token-file`, `--git-branch` and `--env` when they
  were given. The last line reads "No verdict: Vercel holds a newer value"
  instead of "the server holds a newer version". Exit code 14 is unchanged.
- **`cloud run --min-version` names a command when it refuses.** Its footer
  says "Run one of the commands above", and there was none. The refusal now
  ends "See its versions with `evnx cloud history --vault <vault>`", one per
  vault below the minimum.
- **`validate` on a terminal ends its progress line.** "Files parsed ✓" (and
  "Applied N fix(es) ✓") ran together with the next line. The same for the
  "Done" line of `migrate --to github`.
- **`remove`'s hint for a missing `.env` keeps the names.** With only
  `.env.prod` there, `evnx remove A B` suggested `evnx remove --env-name prod`;
  it now suggests `evnx remove A B --env-name prod`.
- **Outside a git repository, `scan` and `doctor` no longer talk about
  commits.** `scan`'s next steps for a finding flagged only by a name, an
  entropy guess or a lower-confidence match said "Check ./.env: it is
  committed, but only…" and "it is in git history"; they now read "Check
  ./.env: only a variable name, an entropy guess or a lower-confidence match
  flagged it, so it may not be a secret" and "If one is a real secret, revoke
  or rotate it". `doctor` reported ".env is not ignored: git would commit it
  (security risk)" as an error, offered to fix it, and exited 1; it now
  reports, as information, "Not a git repository: whether git would commit
  .env was not checked", which does not fail `--strict`. A `.gitignore` that
  covers the file is still read, and inside a repository nothing changes.
- **`init` adopting an env file with no template names the command that
  creates one.** After `evnx init --yes --env-name development` adopted
  `.env.development`, it said "Create one from it:  evnx sync --direction
  reverse", which fills an env file from a template and so exited 2. It now
  says "Create one from it:  evnx sync", which writes `.env.example` from
  `.env.development` (the `[defaults] env_name` that `init` just set).
- **`spec init` no longer writes "# only in .env" for names the template
  has.** A template name with a default, such as `PORT=8000` or `NAME=demo`,
  is written `required = false`, and the comment followed that instead of where
  the name came from. Only a name that is in the env file and not in the
  template gets the comment now.

### Security

- Dependencies updated: `url` 2.5.9 (RUSTSEC-2026-0592; reached through
  `reqwest`, in builds with `net`, which `cloud` and `migrate` imply), and the
  `wasm-bindgen` family, whose versions in the lockfile had been yanked.
  `cargo audit` reports no vulnerability; the accepted "unmaintained" notices
  (`chrono`, `pin-utils`, and `humantime`, which only the tests use) are listed
  with reasons in `.cargo/audit.toml`.

---

## [0.15.0] - 2026-11-19

A minor release, as in any 0.x release that changes what a shipped command does:
flag spellings are removed, exit codes follow one table, and several defaults
are safer. Read "Breaking" before upgrading scripts.

### Breaking

- **One flag vocabulary: the old spellings are removed** (WP-8). Every command
  now spells the same idea the same way, and the old spelling is an error, not
  an alias. The table at the end of this section lists each one.
- **`--env-name` pairs the environment with its own template.** With
  `--env-name prod`, commands use `.env.prod.example` (or `.sample`,
  `.template`) when it exists, instead of the shared `.env.example`. The order
  is: `--example`, the environment's own template for an `--env-name` given on
  the command line, `[defaults] example`, the own template for
  `[defaults] env_name`, then the project template. A project that relied on
  `.env.example` being used with `--env-name` sets `[defaults] example`.
- **`--env-name` takes a name, not a path.** `--env-name .env.prod` now means
  `prod` (it used to create `.env..env.prod`); a path or a template name is
  refused with the flag that takes it (`--env`, `--example`).
- **Outside a git repository, only the working folder's `.evnx.toml` applies.**
  A `.evnx.toml` in a parent folder is no longer read or written there; `-v`
  names one that was skipped. Inside a repository nothing changes.
- **`platform --env-name` is now `--target`.** Every other command's
  `--env-name` names a local env file; for `platform` it meant the Vercel
  environment. The old spelling is removed: it exits 2 and names `--target`
  (see the table below).
- **Generated contracts mark a name required only when the template gives
  it no default.** `init` and `spec init` used to mark every template name
  `required = true`. Now `PORT=8080` or `DEBUG=false` in the template makes the
  name optional; an empty value, a placeholder, a `localhost` or `example.com`
  URL, or a secret's name keeps it required. `init --from-source` marks a name
  optional when every read in the code gives a default
  (`os.getenv("X", "d")`, `process.env.X ?? d`, `.unwrap_or(…)`), and required
  otherwise; it used to write every name it found as optional. Existing
  `.evnx.toml` entries are never rewritten.
- **Templates never turn debugging on.** `sync`, `add` and `init` write
  `DEBUG=false` (Django's and Laravel's defaults were `True`), and a
  non-secret number or switch keeps its type (`MAX_CONN=0`, not
  `YOUR_VALUE_HERE`); `DATABASE_URL` and the like get a database URL.
- **`template` no longer replaces an existing output without `--force`**, and
  refuses an output that is a symlink to a file outside the current folder
  unless `--follow-symlinks` is given. A dry run reports the same refusal.
  Scripts that regenerate a file on every run add `--force`.
- **`remove` refuses to leave dangling references.** Removing `PORT` while
  `URL=http://h/${PORT}` stays names that line and changes nothing; pass
  `--allow-dangling` to remove it anyway. A pattern that matches every
  variable in a file (`remove '*'`) needs `--all-names`; `--yes` alone is no
  longer enough.
- **`cloud pull` and `platform pull` write the pulled file 600**, whatever mode
  it had. They used to keep an existing mode and warn.
- **`add` and `init --from-source` write no dated `# Added by evnx … on
  <date>` line**, so two identical runs write the same bytes. `add custom`
  adds to the file's existing "Custom Variables" section instead of starting
  a new one.
- **`convert --to yaml` quotes every value**, so YAML 1.1 readers (PyYAML,
  most CI tools) read `yes`, `on`, `No` and `2026-01-01` as strings, not
  booleans and dates. The `doctor --format json` report has one more check,
  `empty_sections`.
- **Exit codes follow one table** (`docs/exit-codes.md`, and the "Exit codes"
  block in every `--help`).
  - `backup`: 3, 4, 5 and 6 are now **2**. `restore`: 3 is now **2**; 4
    (cancelled) and 5 (written aside) stay. The messages still name what
    failed.
  - A command that needs a confirmation, has no terminal and was not given
    `--yes` exits **4** everywhere (it was 2 on `migrate` and some others).
    The message names `--yes`.
  - A current folder that cannot be read exits **2**, not 1.
- **`run` and `cloud run` refuse more names that start a program or load
  code** (WP-11c): `EDITOR`, `PAGER`, `VISUAL`, `GIT_PAGER`, `GIT_ASKPASS`,
  `SSH_ASKPASS`, `RUSTC_WRAPPER`, `CLASSPATH`, `PERL5DB`, `PYTHONINSPECT`, and
  the prefixes `npm_config_`, `NPM_CONFIG_` and `GIT_CONFIG_`. A `.env` or vault
  that holds one now stops with exit 2 and the child never runs; pass
  `--allow-unsafe-names` (as for `PATH` and `LD_*`) or `--exclude` the name.
  On Windows the match ignores case; elsewhere it is exact.
- **`auth token create` expires in 90 days and needs a scope** (WP-12). Without
  `--expires-in-days` a token now expires after 90 days; `--no-expiry` makes
  one that never does. `--vault VAULT` is required unless `--all-vaults` is
  given (the two conflict); a bare `auth token create NAME` exits 2. A token
  that never expires, or that reaches every vault, is called out in the
  output.
- **`vault share` gives the `viewer` role by default** (WP-12), not `developer`.
  A script that relied on write access for the recipient passes
  `--role developer`. The success line says how to raise the role.
- **`vault delete` needs the full vault name** (WP-12). The question asks you to
  type `name/environment` (anything else cancels, nothing is deleted), and with
  `--yes` the target must be the full `name/environment` or an id: `vault delete
  myapp --yes` now exits 2. With no terminal and no `--yes` it still exits 4.
- **`org seats --set` and `--unlimited` ask first** (WP-12). They print
  `seats purchased X -> N` and ask (default No); `--yes` skips the question,
  and without a terminal they exit 4. Bare `org seats` still only shows.
- **`org accept TOKEN` is deprecated** (WP-12). The positional token still works
  in this release, with a warning that it stays in shell history and `ps`; it
  will stop working in a later release. Use `--token-stdin` or the prompt.
- **`cloud push` asks before removing most of the keys** (WP-12). When the file
  lacks more than half of the previous version's keys (and that version had at
  least 4), it prints `removes N of M keys: A, B, ...` (names only, the first
  10), then asks (default No). `--yes` goes ahead; without a terminal and
  without `--yes` it exits 4. A deploy script that shrinks a vault needs
  `--yes`.
- **`platform push --prune` stops when it would remove most of an environment**
  (WP-12). If the prune would delete or detach more than half of the
  variables in the environment (and there are at least 4), it exits 2 after
  showing the plan, unless `--prune-all` is also given. `--dry-run` is not
  affected.
- **`platform` warns about a readable token file and names an overridden API**
  (WP-12). A `--token-file` that group or others can read gets a warning with
  the `chmod 600` that fixes it (Unix). When `--api-url` or
  `EVNX_VERCEL_API_URL` points elsewhere than api.vercel.com, stderr gets one
  `API  scheme://host:port` line, since the token is sent there.
- **Windows: `.env`, backups and `credentials.json` become owner-only**
  (WP-12). evnx now runs `icacls <file> /reset`, then `icacls <file>
  /inheritance:r /grant:r DOMAIN\USER:(F)` plus full control for SYSTEM and
  Administrators, on files that hold secrets. Every other entry, inherited or
  explicit (other users, groups, a shared folder's readers), is removed. SYSTEM
  and Administrators keep access, as root does for a 0600 file, so backup and
  antivirus tools keep working. If `icacls` fails, a file is still written with a
  warning; `credentials.json` is not written. Messages say "owner-only (ACL)"
  instead of "inherited from the parent directory". Setups that read these
  files from another account must grant it access again.
- **`diff A B` compares two files, and the left file is printed first**
  (WP-14). `evnx diff .env.staging .env.production` compares key names and
  values, as `--against` does. In the "Different values" section the left
  file's value is now listed before the right one (it was the other way round),
  in the order of the `left ↔ right` heading. The positionals cannot be
  combined with `--env`, `--env-name`, `--example` or `--against`. The JSON
  keeps `env_value` (the left file) and `example_value` (the right).
- **`migrate --to vercel` prints `--force` only with `--overwrite`** (WP-14).
  The printed `vercel env add` commands used to replace an existing variable
  every time. Now Vercel stops on one that exists, and `--overwrite` (now
  accepted for vercel; `--skip-existing` still is not) adds `--force`. A script
  that re-runs the printed commands to change a value passes `--overwrite`.
  The output also points to `evnx platform push`, which talks to Vercel itself.
- **`validate` runs the URL, port and email checks by default, as warnings**
  (WP-15). A name ending in `_URL`, `_URI` or `_ENDPOINT` should hold a URL, one
  with `PORT` a port from 1 to 65535, one with `EMAIL` an address. These ran only
  with `--validate-formats`; now every run reports them. They are always warnings
  (the port finding was an error), so a default `validate` still exits 0 for
  them; `--fail-on warning` exits 1. A name declared in `[vars]` is checked
  against its declared `format` instead, with or without these. `--no-formats`
  (or `[validate] validate_formats = false`) turns them off; `--validate-formats`
  is still accepted and changes nothing.
- **`EVNX_AUTO_FIX` is no longer read** (WP-15). `doctor` prints one warning,
  "EVNX_AUTO_FIX is no longer read; pass --fix", and repairs nothing. A CI image
  that exported it to repair on every run passes `doctor --fix`.
- **`parse --format json` is `run.schema_version` 2** (WP-15). Additive: each
  entry gains `quoted`, `exported`, `multiline`, `duplicate`, `expands` and
  `length`; no key changed or went. `doctor --all --format json` is
  `schema_version` 2 as well, and only with the new flag; `doctor` alone is
  still 1.
- **`restore --output -` writes the decrypted text to stdout** (WP-15). It was
  refused. Status lines go to stderr, nothing is written to disk, and a terminal
  refuses it unless `--show-values`, as `parse --values` does.
- **The install URL is `https://evnx.dev/install.sh` everywhere** (WP-16).
  `evnx update` prints `curl -fsSL https://evnx.dev/install.sh | bash` for a copy
  the script installed, the `scan hook` message names the same address, and the
  README, the guides and the release notes use it, in place of
  `dotenv.space/install.sh`, the `raw.githubusercontent.com` link and
  `evnx.dev/install`. A pinned old address keeps working only while its redirect
  does. The CI job that compares the served script with `scripts/install.sh`
  runs daily and on demand (`install-url.yml`), against `main`, and follows the
  redirect: `evnx.dev/install.sh` redirects to `www.evnx.dev/install.sh`, and
  `dotenv.space/install.sh` redirects to `evnx.dev`.

**Removed flag spellings (WP-8)**

Typing one of these exits 2 with `error: '<old>' was removed from 'evnx <command>' in 0.15.0; use '<new>'`, and nothing runs. `evnx commands --json` lists them under `removed`.

| Command | Old | Use instead |
|---|---|---|
| `evnx sync` | `-f, --force` | `--yes` |
| `evnx sync` | `--placeholder` | `--yes` |
| `evnx validate` | `--format text` | `--format pretty` |
| `evnx validate` | `--format github-actions` | `--format github` |
| `evnx convert` | `--to github-actions` | `--to github` |
| `evnx convert` | `--to gh-actions` | `--to github` |
| `evnx init` | `-p, --path` | `-C/--dir` |
| `evnx add` | `-p, --path` | `-C/--dir` |
| `evnx add service` | `-p, --path` | `-C/--dir` |
| `evnx add framework` | `-p, --path` | `-C/--dir` |
| `evnx add blueprint` | `-p, --path` | `-C/--dir` |
| `evnx add custom` | `-p, --path` | `-C/--dir` |
| `evnx remove` | `-p, --path` | `-C/--dir` |
| `evnx restore` | `--force` | `--yes` |
| `evnx parse` | `--format text` | `--format pretty` |
| `evnx parse` | `-y, --yes` | `--show-values` |
| `evnx scan` | `--format text` | `--format pretty` |
| `evnx scan` | `--format github-actions` | `--format github` |
| `evnx scan rules add` | `--format` | `--from` |
| `evnx doctor` | `--path` | `-C/--dir` |
| `evnx doctor` | `--format text` | `--format pretty` |
| `evnx migrate` | `--source-file` | `--env` |
| `evnx migrate` | `--to github-actions` | `--to github` |
| `evnx migrate` | `--from env` | `--from env-file` |
| `evnx platform diff` | `--env-name` | `--target` |
| `evnx platform diff` | `-f, --file` | `--env` |
| `evnx platform pull` | `--env-name` | `--target` |
| `evnx platform pull` | `-f, --file` | `--env` |
| `evnx platform push` | `--env-name` | `--target` |
| `evnx platform push` | `-f, --file` | `--env` |
| `evnx cloud push` | `-f, --file` | `--env` |
| `evnx cloud pull` | `-f, --file` | `--env` |
| `evnx cloud diff` | `-f, --file` | `--env` |
| `evnx cloud link` | `-f, --file` | `--env` |
| `evnx cloud pull` | `--force` | `--yes` |
| `evnx cloud export` | `--to github-actions` | `--to github` |
| `evnx cloud export` | `--to gh-actions` | `--to github` |
| `evnx vault create` | `-e, --env` | `--environment` |
| `evnx auth key-bundle` | `--format text` | `--format pretty` |
| `evnx auth token create` | `--format text` | `--format pretty` |

### Changed

- **`--key-file` is the name `backup` and `restore` show** (WP-15), and
  `--password-file` is a hidden alias that still works; "passphrase" in every
  message instead of "password". The earlier removal of `--key-file` (WP-8, in
  the table above) is undone. `spec`'s help and messages say "contract".
- **The first lines of `validate`, `spec check` and `sync --check` help say how
  they differ**: "`validate` checks everything; `spec check` and `sync --check`
  are fast name-only checks for hooks."
- **`run` and `cloud run` hand the terminal to the command (Unix).** Without
  masking, the command now replaces evnx (`exec`): signals, the terminal and
  the exit status are the command's own, and evnx's copy of the secrets is
  gone while it runs. With masking evnx stays to filter the output and passes
  `SIGTERM`, `SIGHUP`, `SIGQUIT` and `SIGINT` on to the command (not to what it
  starts). A terminal Ctrl-C reaches the command twice there; commands that
  count interrupts should use `--no-mask`.
- **A command killed by a signal exits 128+n**, not 1, with a note on stderr
  (not under `-q`). Exit 1 means "findings" everywhere else. `--help` of `run`
  and `docs/exit-codes.md` say so.
- **On Windows, `run` still spawns and waits.** No signal forwarding and no job
  object: the command can outlive evnx when the console closes. Documented in
  `run --help`; its exit code is passed through.

Messages and help (WP-10). No exit code and no JSON shape changed, except the
new `network` field below.

- **`evnx --help` lists the commands in four groups**: Local files (`init`,
  `add`, `remove`, `validate`, `sync`, `align`, `diff`, `scan`, `doctor`),
  Convert and run (`convert`, `template`, `run`, `migrate`, `parse`, `spec`,
  `backup`, `restore`, `undo`, `history`), Cloud (`auth`, `org`, `vault`,
  `cloud`, `platform`) and This tool (`update`, `completions`, `commands`),
  then a three-line "Start here" block. `evnx commands` prints the same four
  groups instead of "On this machine" and "With an evnx account".
- **`evnx commands --json` says which group a command is in and what it needs
  from the network.** Each command has `group` (top-level commands only) and
  `network`: `local` (files only), `local-with-network` (some modes reach
  GitHub, Vercel or the release list) or `account` (an evnx account and a
  connection). A subcommand has its command's `network`. `schema` stays 1: the
  fields are additions.
- **Arguments are checked before the banner.** A missing `--env` or
  `--example` (`validate`), an unknown `--blueprint` or `--with` (`init`), a
  missing input or key file (`backup`, `restore`, `template`, `spec init`), a
  path that does not exist (`scan`) and a destination that lacks `--repo`,
  `--project` or an app name with no terminal to ask on (`migrate`) are said
  first, with no banner above them.
- **The line under an error says why there is no verdict.** "No verdict: evnx
  did not finish" is gone. A missing file, an unreachable or refusing server,
  a question with no terminal to answer it, and a plain failure each have their
  own wording. A usage error (a value that is not valid, flags that do not go
  together, a required choice not made) prints only the error, with no footer.
  Exit codes are unchanged.
- **`--help` carries no tracker ids, history or markup.** Ids such as `RM-34`,
  notes such as "since 0.11.0" or "until 2026-10-07", `**bold**`, and the
  warning and book emoji are gone from every command's help; the cloud
  commands' help reads as plain sentences. A test walks every `--help` and
  fails on a tracker id, `**` or an emoji.
- **`remove` ends with commands to copy.** What was removed from `.env` but is
  still in the template or the contract is followed by
  `evnx remove NAME --template` (or `--contract`, `--all`), not "add
  --template".
- **`sync` next steps name `evnx scan` and `evnx cloud push`.**
- **A long list of names shows three and a count**: "A, B, C and 12 more" (in
  `remove`'s question, `spec check`, `doctor`'s nested env files, `init`'s kept
  template and the platform "changed on Vercel" error).
- **`migrate` without a GitHub token says to set `GITHUB_TOKEN`**; the hidden
  `--github-token` is no longer suggested, and the `--dry-run` placeholder reads
  `<GITHUB_TOKEN not set>`.

### Fixed

- **A file saved as UTF-16 no longer reads as "stream did not contain valid
  UTF-8"** (WP-15), which `parse` and `validate` gave for what PowerShell's `>`
  writes. The message names the file and the fix.
- **`SIGTERM`, `SIGHUP` and `SIGQUIT` sent to `evnx run` or `evnx cloud run`
  no longer leave the command running.** evnx died and the command was
  orphaned.
- **A masked `run` returns the command's code through `main`**, so the masker's
  zeroize runs, instead of ending the process. A closed stdout still ends the
  copy quietly and the command's code is still returned.
- `update --help` lists all eight channels (cargo, Homebrew, Scoop, winget, npm,
  pip, pipx and the install script).
- An unreachable server's error names the port when it is not the default
  (`platform`, `update --check`, `migrate --to github`; `cloud` already did).
- `sync --prune --yes` says what it compared (`compared ./.env.example against
  ./.env`), as the preview and the dry run do.
- `convert` without a terminal lists `github`, not `github-actions`, among the
  formats `--to` takes; `history --help` names `diff --format patch
  --interactive`, not `diff --apply`.
- **Projects with only named env files** (`.env.prod`, no `.env`) are
  understood. A command that needs `.env` names the env files that are there,
  the one-off `--env-name`, and the `[defaults]` block that makes it stick,
  instead of suggesting `evnx init`. `sync` shows its "Getting started" box only
  when the folder has neither an env file nor a `.evnx.toml`.
- `.env.prod.example` is a template, not an environment: it is no longer
  listed as "Available: prod.example" or compared with `.env.prod` as a
  sibling env file.
- A mistyped new environment (`--env-name prodution`) is no longer created
  silently by `add` or `init`: evnx asks in a terminal and refuses without one
  unless `--yes`.
- `.gitignore`: new blocks keep every environment's template tracked
  (`!.env*.example`, `!.env*.sample`, `!.env*.template`). An existing block is
  extended only once a `.env.<name>.example` exists.
- **`init` adopts a project that already has env files.** With `.env.prod`
  and no `.env`, `init` says what it found and offers to adopt them: it writes
  `[defaults] env_name = "prod"` and a contract from `.env.prod.example`, and
  changes no env file. `validate` then works with no flags. `.env.local`
  overrides are never adopted.
- `init` warns when the template holds what looks like a real credential,
  naming the variable and never the value.
- `init`'s first run in an empty folder reports the template before the
  `.env` made from it, and says how to add variables instead of "replace
  placeholder values".
- `init`'s refusals end with "evnx stopped before making changes (exit 2)"
  instead of "No verdict: evnx did not finish".
- `add custom DEBUG=false` beside a template that already says so writes the
  value to `.env` instead of reporting a conflict with evnx's own placeholder.

- **Backups are private and accounted for.** Every `.bak` evnx keeps
  (`validate --fix`, `remove`, `restore`, `diff --apply`, `cloud pull`,
  `platform pull`) is mode 600 whatever the original's mode, is recorded in
  `.evnx/backups.json` (file, time, command; no values), and in a git
  repository `*.bak` and that file are added to `.gitignore` (the pulls and
  `restore` keep their own `--gitignore` choice). Each write says when it
  replaced the previous backup and how to undo it (`evnx undo .env`), and
  `remove` names the copies it kept instead of "any .bak copy".
- `remove` no longer leaves a section header (`# ── Stripe ──`) or a dated
  line behind when it removes the section's last variable; `add` then
  `remove` leaves the file as it was. A comment you wrote keeps its section.
- The "readable by other users" warning for an env file also names
  `evnx doctor --fix`.

### Added

- **One flag vocabulary: what is new** (WP-8). Next to the removals listed
  under Breaking:
  - `--json` is a visible shorthand for `--format json` on every command that has `--format`.
  - `-n` is the short form of `--dry-run` everywhere.
  - `-C/--dir` names the project folder (init, add, remove, doctor).
  - `--env <FILE>` names the env file on cloud and platform too.
  - `sync --yes` works without `--prune`, and `sync --json` works in every mode.
  - `validate --fix --yes`, and `convert --yes` / `convert --dry-run`.
  - `sync --to example|env` as another spelling of `--direction forward|reverse`.
  - `migrate --github-token` is hidden, and warns when used (it still works).
  - `platform` keeps `--to` required and `--target` as the Vercel environment.
- **The install script says how to use `evnx` now and how to keep it** (WP-16).
  When the install folder is not on `PATH` it prints **Use it now** (a line for
  this terminal) and **Keep it** (the line for the shell's startup file:
  `~/.zshrc`, `~/.bashrc`, `~/.bash_profile` on macOS, or fish's `config.fish`
  with fish syntax). It edits that file only with `EVNX_MODIFY_PATH=1` or a "y"
  typed at a terminal (default no); with no terminal it only prints. The line is
  added once, and the script says what it wrote. The checksum and `gh
  attestation verify` checks are unchanged.
- **Shell completions ship with the release** (WP-16). The Linux and macOS
  archives carry `completions/` (`evnx.bash`, `_evnx`, `evnx.fish`) next to the
  binary, which stays at the top level. The install script copies each file into
  its shell's folder only if that folder already exists, and creates none. The
  generated Homebrew formula installs them. Scoop, npm and pip are unchanged.
- **`docs/STABILITY.md`** (WP-16): what is stable, how a removal is announced,
  and this release's changed defaults, taken from this Breaking list. `README`
  has a one-minute start; the correction notes it carried moved to
  `docs/HISTORY.md`.
- **Docs** (WP-16): CI examples pin `EVNX_VERSION` and the GitLab example keeps
  the scan as a plain artifact (GitLab's `sast` report takes its own schema, not
  SARIF); `--env-name` and `[defaults]` examples for `validate`, `sync`, `add` and
  `remove`; a project-local install for JavaScript projects (`npm install
  --save-dev @evnx/cli`, `npx evnx`); `run`'s `--prefer`, signals and the limits
  of masking; `convert --from`/`--kind`, `diff A B`, `restore --output -` and
  `migrate --to vercel --overwrite`. The `backup`/`restore` exit-code table
  matches the single exit table.
- **`doctor --all`** (WP-15) runs the doctor checks, then `validate`, `sync
  --check` (both ways) and `scan`, as one report with one verdict: 2 if any part
  could not run, else 1 if any found something, else 0. A part with nothing to
  read (no template, no env file) is skipped with a note. `--fix` repairs what
  `doctor --fix` repairs and nothing more. JSON: one `run` header and a
  `sections` object (`doctor`, `validate`, `sync`, `scan`), each with `status`
  and its own `report`.
- **`template INPUT OUTPUT`** (WP-15), with `-` for stdout. `--input` and
  `--output` still work; mixing the two forms is a usage error.
- **`parse` says more without showing a value** (WP-15): `exported`,
  `multiline`, `duplicate` (a later line sets it again), `expands` (a `${NAME}`
  or `$NAME` reference, never in single quotes), and in JSON `quoted` and
  `length`.
- **A UTF-16 env file is named, not misread** (WP-15): "<file> is UTF-16. Save
  it as UTF-8 (in PowerShell: `Set-Content -Encoding utf8`).", exit 2, for every
  command that reads an env file.
- **`backup` says the file is encrypted and offers `--gitignore` /
  `--no-gitignore`** (WP-15): "This file is encrypted. Committing it is as safe
  as its passphrase." `--gitignore` adds the backup to `.gitignore`;
  `--no-gitignore` leaves it alone and drops the line.
- **A weak new passphrase gets a hint** (WP-15): under 12 characters, only
  digits, one repeated character or a common word prints "This passphrase is
  weak: <reason>. A backup can be attacked offline. 4 random words is
  stronger." once, on stderr, naming the reason and never the passphrase. It
  never changes the exit code, and a `--key-file` run prints it only at a
  terminal.
- **`restore`'s `<output>.restored` file is private** (WP-15): mode 600 even
  when an older copy was wider, the same git-ignore check as the main output,
  and its full path is printed with "This file holds plaintext secrets."
- **`update --check` uses `GITHUB_TOKEN` (or `GH_TOKEN`)** (WP-15) as a bearer
  for the GitHub API, and falls back to the `releases/latest` redirect (no
  quota, no token sent) when the API fails or rate-limits. `-v` says which route
  answered; the token is never printed.
- **`update --list` shows the running copy** (WP-15) even when it is on no
  `PATH` and in no install folder (`./target/release/evnx`), marked "this one".
- **`convert --from json|dotenv`, `--to dotenv`, and `-` for standard input**
  (WP-14). `evnx convert --from json --to dotenv --env vars.json` reads a flat
  `{"KEY": "value"}` object (the shape `validate --input-format json` reads;
  every value must be a string, and an error names the key, never the value).
  `--to dotenv` writes a `.env` with the quoting evnx's own parser reads back
  exactly, so `convert --to json` followed by `convert --from json --to dotenv`
  returns the same names, values and order, whatever they hold (quotes, `#`,
  spaces, newlines, `$`, empty values, unicode). `--env -` reads stdin for
  either `--from`. `cloud export --to dotenv` comes with the shared format list.
- **`convert --to kubernetes --kind secret|configmap|split`** (WP-14).
  `configmap` writes a `ConfigMap` (not with `--base64`); `split` writes a
  `Secret` for the variables that look secret and a `ConfigMap` named
  `<name>-config` for the rest, as two documents. `--kind` with another
  `--to` is refused, as the other format flags are.
- **`migrate --to` takes the names `convert --to` takes** (WP-14): `aws`,
  `aws-secrets`, `gcp`, `gcp-secrets`, `azure`, `azure-key-vault`. They were
  removed earlier in this release's WP-8 and are accepted again. `convert --to`
  keeps its short names (`yml`, `k8s`, `tf`, `compose`).
- **`migrate --dry-run` works without the provider's target flag** (WP-14).
  `evnx migrate --to heroku --dry-run` shows `<--heroku-app not set>` where the
  app goes and says "A real run needs --heroku-app"; a real run still requires
  it. The dry run of `--to aws-secrets-manager` no longer prints the secret
  values in its JSON preview (names only).
- **`convert` and `migrate` say what they are for**: "convert writes a file;
  migrate talks to a provider" in both helps and in `migrate`'s banner.
- **`evnx scan --policy FILE` (or `EVNX_POLICY`): a floor the repository cannot
  lower.** A committed `.evnx.toml` can disable a detector or raise the
  severity floor for everyone who scans the repository. A policy file kept
  outside it says what that may not do: `required_rules` may not be disabled
  (and `scan.builtins = false` conflicts), `max_severity_floor` is the highest
  `--severity` or `[scan] severity` allowed, and `allow_disable` is `false` or
  the only detectors a repository may disable. A conflict exits 2 before any
  file is read and names the key and the policy file; a missing or invalid
  file exits 2. The policy is read after `.evnx.toml`, is not dropped by
  `--no-config`, and `--policy` wins over `EVNX_POLICY`.
- **`evnx scan --exit-only`.** Prints nothing at all, not even an error, and
  answers with the exit code: 0 clean, 1 findings, 2 could not run. The global
  `-q` keeps its meaning (findings still print). Cannot be combined with
  `--format` or `--json`.
- **`evnx scan --strict`.** An unknown key in `.evnx.toml` exits 2 instead of
  a warning. Unknown keys in every section now get a "did you mean" hint, and
  for `scan` the warning is shown under `-q`.
- **Short values under secret names.** With `--confidence low` named (or
  `[scan] confidence = "low"`), a 4 to 7 character value under `PASSWORD`,
  `PASSWD`, `SECRET`, `TOKEN`, `API_KEY` or `PRIVATE_KEY` is reported as
  `Sensitive config key`, medium severity and low confidence, without its
  value. A default scan reports the same findings as before.
- **`evnx cloud run --min-version N` (or `EVNX_MIN_VERSION`).** Refuses to
  run, with exit 2, when a vault is below version N, so a server that serves an
  old version cannot make a deploy run with stale secrets. It applies to each
  `--vault`, is checked before the master password is asked for, and names
  every vault that is too old; the command does not run. `--version V` with V
  below N is refused before any request. The variable is not passed to the
  command.
- **`run` and `cloud run` warn about proxy and certificate names.**
  `HTTP_PROXY`, `HTTPS_PROXY`, `ALL_PROXY`, `NO_PROXY`, `SSL_CERT_FILE`,
  `SSL_CERT_DIR`, `REQUESTS_CA_BUNDLE`, `CURL_CA_BUNDLE` and
  `NODE_EXTRA_CA_CERTS` (and their lower-case forms) run as before, with one
  warning on stderr that names them, never their values. `-q` hides it.
  `--help` and the `run` guide now list what masking does not cover and say to
  set `PYTHONUNBUFFERED=1` for Python. An empty command (`evnx run --`) is a
  usage error that shows the form.
- **`evnx run --prefer env|vault` and `evnx cloud run --prefer env|vault`.**
  The default, `vault`, is today's behaviour: the env file or vault replaces a
  variable your environment already holds. `--prefer env` keeps a variable that
  is already set (an empty one counts as set) and only fills the names you left
  unset, so `DB_URL=postgres://localhost evnx run --prefer env -- npm test`
  tests against a local value. A stderr line names what was kept (names only,
  never values; not under `-q`); with the default, `--verbose` names what was
  replaced. A kept value is not masked in the command's output, and the
  unsafe-name check still runs on the file's or vault's names. `cloud run
  --allow-override` (several vaults) is unchanged.

- **`evnx set` and `evnx get`: one variable, in place.** `evnx set NAME[=VALUE]`
  changes one line of the env file and keeps its position, comments, `export`
  prefix and quoting; a name that is not there is appended. The file is written
  atomically, keeps its mode and leaves one `.bak`; no template, contract or
  `.gitignore` entry is touched. A secret-looking name takes its value from a
  no-echo prompt or stdin; a value on the command line works and warns about
  shell history. Replacing a value asks first (`-y/--yes`); with no terminal and
  no `--yes`, or no value on stdin, the exit code is 4. The result is
  `old → new`, or `changed (value hidden)` for a secret. Also `--if-missing`,
  `-n/--dry-run`, `--format json` / `--json` (names and statuses, never a
  value), `--env`, `--env-name`, `-C/--dir`. `evnx get NAME` prints one value
  without sourcing the file, so `PORT=$(evnx get PORT)` works; a secret-looking
  name is refused without `--reveal` (exit 4), also when piped.
  `evnx get --exists NAME` prints nothing and exits 0 or 1; a name that is not
  in the file is exit 1 (documented in `docs/exit-codes.md`). Both are in the
  "Local files" group of `evnx --help`.

- **JSON output.**
  - Every `--format json` / `--json` document has a top-level `run` object:
    `{"tool": "evnx", "version", "schema_version", "ruleset", "features"}`.
    `ruleset` is the rule-set id on `scan` and `null` elsewhere; there is no
    timestamp. The keys each command already printed stay where they were,
    including its own `schema_version` / `schema`. Two outputs have no `run`:
    `scan rules list --json` (a top-level array) and `scan --format sarif`.
  - `--format json` / `--json` on `org list|members|invites|billing`,
    `vault list|members`, `cloud history|audit|diff` and
    `auth sessions list|devices list`. Names and metadata only, never a value.
  - `auth status --check` and `cloud status --check`: exit 0 when signed in,
    10 when not, without a request. `-q` prints nothing; `--json` prints
    `{signed_in, server, user}` (`user` is left out when signed out).
- `add --example FILE`.
- `init --here`: make a folder inside a repository a project of its own.
- A `files` line on stderr (`.env.prod ↔ .env.prod.example (template matched
  to --env-name prod)`) whenever the pairing is not the plain `.env` and
  `.env.example`; always with `-v`, never with `-q`.
- `init --no-contract`: no `.evnx.toml` contract, only the env files and
  `.gitignore`.
- `spec check --format json` (names only, never values) and
  `spec check --skip-without-env`.
- `evnx history`: the copies evnx kept before changing a file (which file,
  which command, when; `--json`). `evnx undo FILE`: put the file back as it
  was by swapping it with its `.bak`, so running it again puts the newer text
  back; it shows the change by name and asks first. `evnx undo --clear`
  deletes the copies. (`evnx restore` stays for `evnx backup` archives.)
- `add --no-template`: write only the env file, for a server that keeps
  `.env.prod` alone.
- `doctor` checks env files and templates for empty evnx sections, and
  `--fix` clears them.
- **`evnx align`: one layout for every `.env`.** Contributed by Henrik Svensson
  (@henriksvensson) in #302. The file's template decides
  section headings, comments, blank lines and key order. It is chosen as every
  command chooses it (`--example`, the environment's own
  `.env.<name>.example`, `[defaults] example`, `.env.example`), so files named
  together can follow different templates. Each target keeps
  its assignments, moved as slices of the original text, so values, quoting,
  escapes, interpolation, inline comments and multiline values are unchanged.
  - A missing key gets a `# KEY=` placeholder, never a blank `KEY=`, which
    readers treat differently from an absent key and which would hide it from
    `sync --check` and `diff`. Extra keys are kept at the end, in order, under
    `# Environment-specific settings`.
  - Comments only the target has are always kept, by a fixed rule (attached
    to the next assignment, or standalone after the one above). A case the
    rule cannot decide is refused, as are duplicate keys, a line that does
    not parse, mixed line endings, and a template named as a file to align.
  - Every target is checked before any is written, and written as `remove`
    writes: locked against another run, kept as `.bak` first (`--no-backup`
    skips it), replaced only if it still holds what was read, and put back if
    a later file fails. Its backups are private, git-ignored and recorded like
    every command's, so `evnx history` lists them and `evnx undo` puts a file
    back. Each file keeps its mode and line endings; a file already aligned is
    not touched, and a second run changes nothing.
  - Output, `--format json` and errors name files, keys and lines only.
    Exits: 0 aligned, 1 `--check` found drift, 2 no verdict. `sync` is
    unchanged.
- **Token flags** (WP-12): `auth token create --all-vaults` and `--no-expiry`.
- **`org accept --token-stdin`** (WP-12) reads the invitation token from one
  line of stdin; with no token and a terminal, `org accept` asks for it with
  the input hidden. With neither, it exits 2.
- **`platform push --prune-all`** (WP-12): the opt-in for a prune that removes
  more than half of the remote variables. It needs `--prune`.

## [0.14.1] - 2026-11-14

### Fixed

- **The master password prompt no longer hangs.** In 0.14.0 every command
  that asks for the master password at a terminal waited forever after the
  password was typed: `auth login`, `cloud pull`, `push`, `run`, `export`,
  `merge`, the `vault` commands and `auth rotate-master-password`. The prompt
  read the terminal through standard input while evnx itself held standard
  input's lock. Upgrade to 0.14.1. Scripts and CI that pass the password with
  `--password-stdin`, `EVNX_MASTER_PASSWORD` or `EVNX_MASTER_PASSWORD_FILE`
  were not affected.

### Security

- Dependencies updated: `quinn-udp` 0.5.16 (RUSTSEC-2026-0538, a receive loop
  that could spin after a truncated datagram), `rustix` 1.1.6
  (RUSTSEC-2026-0486) and `rand` 0.9.5 (RUSTSEC-2026-0097).

### Docs

- PROTOCOL.md and THREAT_MODEL.md describe the cloud vault protocol and its threat model.

## [0.14.0] - 2026-11-13

**Read this first: what changes for scripts and CI.** Each item has its own
entry below with the details and how to migrate.

1. **CI needs `EVNX_KEY_BUNDLE` for the cloud vault.** Create it with
   `evnx auth token create` or `evnx auth key-bundle`; it is required once the
   server stops serving key material to tokens. Set it beside `EVNX_TOKEN` and
   `EVNX_MASTER_PASSWORD`.
2. **A vault id typed in upper case is stored in lower case.** Versions pushed
   with an upper-case id open only with the same upper-case id, which only
   0.13.0 and earlier send: pull them with 0.13.0 and push again.
3. **`migrate --to vercel` prints the environment of the file it read**
   (`development`, `preview` or `production`); it printed `production` for
   every file. If you ran it for a development or preview file, check Vercel
   production for development values.
4. **Vercel secrets are `sensitive` in `development` too**, in `convert --to
   vercel` and `migrate --to vercel`.
5. **Backups no longer pile up**: `<file>.bak` is replaced on each write, and
   old `<file>.bak.<digits>` copies are removed on the next write.
6. **`convert` output shapes changed**: `vercel` and `doppler` print the
   shapes those tools read, `terraform` keeps the case of names (it lowercased
   them), and `heroku` is one `heroku config:set` call.
7. **More `scan` findings**: names are checked in Dockerfiles, shell scripts
   and Python modules; notebooks are read cell by cell; `ghs_` tokens in the
   new form are found; a secret under a public prefix (`NEXT_PUBLIC_`, `VITE_`,
   ...) is one severity level higher. A `--severity high` gate may start
   failing. `validate` has a new error, `public_secret`, and a new warning,
   `partial_presence`, for projects with several environment files.
8. **`@evnx/cli` has no `postinstall`**: `bin/evnx` is a Node launcher.
9. **Each release carries a CycloneDX SBOM**, `evnx-<version>.cdx.json` and its
   `.sha256`.

### Added

- **`evnx auth resend-verification`** (N14-5). Sends the verification email again
  for the signed-in account. It asks the server who you are first, so an
  already-verified account is told so and nothing is sent (the server's resend
  endpoint answers 202 for everything, by design). Rate limited (3 per hour per
  address) it exits 15 and says how long to wait; not signed in exits 10; an
  API token is refused. The "email not verified" error and `auth status` now
  point at this command.

- **Each release carries a CycloneDX SBOM** (SEC-2). A new `sbom` job in
  `release.yml` runs `cargo-cyclonedx` (0.5.10, installed with `--locked`) with
  all features on and attaches `evnx-<version>.cdx.json` and its `.sha256` to the
  GitHub release next to the archives. The SBOM gets a build provenance
  attestation like the archives; `gh attestation verify` works on it. The
  README's verify section says so.

- **CI: `EVNX_KEY_BUNDLE` replaces fetching key material with an API token.**
  Create it with `evnx auth token create` or `evnx auth key-bundle`; it is
  required once the server stops serving key material to tokens. CI now sets
  `EVNX_TOKEN`, `EVNX_MASTER_PASSWORD` and `EVNX_KEY_BUNDLE` (or
  `EVNX_KEY_BUNDLE_FILE`, first line of a file). The bundle (`evnxkb1_…`) is
  your sealed keypair and Argon2 salt, with no plaintext secret in it; the
  master password still opens it. `token create` prints it with the token
  (`--no-key-bundle` skips it; `-q` prints the token only). Without a bundle a
  token still asks an older server once; a server that refuses gets exit 11 and
  a message saying how to make one. A bundle made before a master-password
  change says to regenerate it. `auth status` under a token shows the token's
  own info instead of "refused" when the server will not describe the account,
  and the post-quantum key backfill at login is skipped under a token. The
  high-water warning now also names an admin deleting the latest version.

- **`evnx platform diff|pull --to vercel`: compare and pull a Vercel project's
  environment variables** (N14-10, phase 1; `push` is below, `--prune` comes later).
  `diff` prints a plan (`+ add`, `~ update`, `= unchanged`, `! remote only`,
  `! type differs`) for a local `.env.<env>` against a Vercel environment, with
  `--format json`; exit 0 with no differences, 1 with some. `pull` writes
  Vercel's **Config** values into the local file, keeping comments, order and
  formatting. A **Secret** is write-only on Vercel: one whose key has a local
  value keeps it, one the file lacks is written as `KEY=` and listed, and `diff`
  can say only that it exists. Local-only keys are kept. `pull` shows the plan
  and asks first (`--yes` without a terminal, exit 4 on a no, `--dry-run`), and
  keeps the old file as `.bak`. **Values are never printed.** The project comes
  from `--project`/`--team`, then `VERCEL_PROJECT_ID`/`VERCEL_ORG_ID`, then
  `.vercel/project.json`; the token from `VERCEL_TOKEN` or `--token-file` (there
  is no `--token` flag). `--env-name production|preview|development` (default
  `development`) also picks the file (`.env.<env>` if present, else `.env`).
  Exit codes follow `cloud`: 10 token refused, 11 forbidden, 13 unreachable, 15
  Vercel error or a rate limit that did not clear after three tries. A pull
  records `.evnx/platform/vercel.json` (each variable's id, targets, type and
  `updatedAt`; no values, no hashes) for the later `push`; add `.evnx/platform/`
  to `.gitignore`. Needs the `net` feature; a build without it lists `platform`
  in the missing-features table.
- **`evnx platform push --to vercel`: create and update Vercel variables from the
  local file** (N14-10, phase 2). It prints the plan (`+ create`, `~ update`,
  `= unchanged`, `! type differs`, `! remote only`; never a value) and asks first
  (`--yes` without a terminal, exit 4 on a no, `--dry-run` sends no request that
  carries a value). A new key is created in **one bulk `POST`** with
  `upsert=false`: Vercel's upsert replaces a variable's whole target list, so it
  is never used. A **Config** whose value differs is changed by id with `PATCH`;
  a **Secret** that exists on both sides cannot be compared, so it counts as an
  update (`--only-new` skips those). A variable shared with other environments
  leaves this environment first (`PATCH` its targets) and gets its own entry of
  the same type, so the others are untouched. The type of a new key is the
  classifier's; a public prefix (`NEXT_PUBLIC_`, `VITE_`, …) is always Config;
  `--type config|secret` overrides it for new keys only. An existing variable
  keeps its type. Keys only Vercel has are kept (`--prune` is a later phase). A
  key with an empty value is never pushed, so `pull` followed by `push` cannot
  blank a Secret. `failed[]` is read on every create: any entry is exit 1 naming
  the keys and Vercel's error code, and the rest stays applied. A 429 waits for
  the reset and gives up after three tries (exit 15). Before it writes, `push`
  compares each variable it will change with `.evnx/platform/vercel.json`; if
  Vercel changed it since the last `pull` or `push`, nothing is written and the
  exit code is **14** (no state file: a warning, and it goes ahead). A push that
  wrote anything refreshes the state file. `--format json` prints one document.
  Response bodies are never printed (create and delete answers echo ciphertext).
- **`evnx platform push --prune`, custom environments and `--git-branch`** (N14-10,
  phase 3). `--prune` lists the variables only Vercel has in this environment as
  deletions and deletes them by id after the confirmation (`--yes` is required
  without a terminal, checked before anything is sent; `--dry-run` sends nothing).
  A remote-only variable shared with other environments is not deleted: this
  environment is taken out of its targets instead (shown as `detach`). A key
  that is in the local file with an empty value (`KEY=`) is never pruned, and the
  delete answer, which echoes ciphertext, is never printed. `--env-name <slug>`
  now accepts a **custom environment**: the slug is looked up with
  `GET /v9/projects/<id>/custom-environments`, its variables are the entries whose
  `customEnvironmentIds` include it, a new one is created with
  `customEnvironmentIds` and no `target`, and the local file is `.env.<slug>` else
  `.env`. `--git-branch <branch>` (only with `--env-name preview`, else exit 2)
  selects that branch's preview entries, falls back to a key's all-branches entry
  for reading (labelled in the plan, never changed or deleted by the run; a
  differing value creates a branch entry beside it), and creates with `gitBranch`
  set. `diff` and `pull` take the same two flags. The state file keeps a separate
  record for a branch run (`preview@<branch>`) and for a custom environment.
- **`SSL_CERT_FILE` and `SSL_CERT_DIR` add trusted root certificates**, so evnx
  works behind TLS-inspecting corporate proxies (RM-68). The bundled roots stay;
  the extras are added to them. `SSL_CERT_FILE` is a PEM bundle; `SSL_CERT_DIR`
  is a directory (or a path-separator list of them) of `*.pem`, `*.crt` and
  hashed (`a1b2c3d4.0`) files. A missing path or a file with no certificate is an
  error naming the variable and the path (exit 13 for `evnx cloud`); an
  unreadable file inside the directory is a warning. An unknown-issuer failure
  now says: set SSL_CERT_FILE to your organisation's CA bundle (PEM). Applies to
  `cloud`, `update --check`, `migrate --to github-actions` and `scan packs`.
- **`validate` and `spec check` report a name some environment files have and
  others lack** (N14-12). A `partial_presence` warning ("EXTRA is in .env,
  .env.production but not in .env.staging"), until now visible only through
  `sync --check` and `diff`. A warning, so the exit code is unchanged unless
  `--fail-on warning`; silence it with `--ignore partial_presence` or
  `[validate] ignore`. It needs two environment files (`.env` and each
  `.env.<NAME>`; the template and `.bak` copies do not count), so a project
  with one sees no new finding and `--env -`/`--input-format json` are never
  compared. With a contract, a file is expected to lack a name declared
  `required = false` or limited by `environments`, and a name `missing_variable`
  already reports for the checked file is not repeated. `spec check` prints the
  same finding as a warning on stderr and keeps its verdict.
  **For CI:** a project with several environment files that differ on purpose
  gets new warnings in `validate` (`summary.warnings`, and the evnx-action
  `validate-findings` count if it counts warnings); add the type to the ignore
  list to keep the old count.
- **`evnx remove --check NAME…`: is it gone everywhere?** (N14-11). Read-only
  and made for CI after a removal merges: exit 0 when no named variable (or
  quoted glob) is in any environment file, the template or the `[vars]`
  contract; exit 1 listing each file (and line) where one still is; exit 2,
  no verdict, when it cannot read a file whole. It always looks everywhere, so
  it takes none of the scope flags (`--template`, `--contract`, `--all`,
  `--env-name`) nor `--dry-run`, `--yes`, `--ignore-missing` or `--no-backup`.
  `--json` prints `schema_version`, `check`, `clean`, `names`, `checked` and
  `present` (`name`, `file`, `kind`, and `lines` or `table`); no value appears.
- **`evnx sync --prune`: remove stale names from the template** (N14-11).
  `sync` only ever added; a name that every environment had dropped stayed in
  `.env.example` until someone edited it by hand. `--prune` compares the
  template (`--example`, `[defaults] example`, else `.env.example`) with `.env`
  and every `.env.<NAME>`, lists the names none of them has, and removes them
  after asking. It uses `remove`'s editor and writer, so comments, line
  endings and everything else in the template stay byte for byte.
  - A name declared in `.evnx.toml [vars]` is never pruned: it is listed as
    kept, with the `evnx remove NAME --template --contract` that drops both.
  - `--dry-run` previews and writes nothing; `--yes` (`-y`, only with
    `--prune`) skips the question; no terminal without `--yes` is exit 2;
    answering no is exit 4. Only the template is written, and no `.bak` is
    kept for it (it is committed, as with `remove --template`).
  - Refused, with nothing changed (exit 2): no environment file, every
    environment file empty, or one that has a line evnx cannot read (a name
    could hide behind it).
  - It is a mode of its own: clap refuses `--prune` with `--check`, `--format`,
    `--env`, `--env-name`, `--direction`, `--force`, `--placeholder`,
    `--skip-without-env`, `--template-config` and `--naming-policy`.

- **A precision and recall gate for `scan`, run by `cargo test`** (RM-70).
  `tests/scan_corpus/` is a labelled corpus of 60 files: 37 whose secrets must be
  found, each labelled with its rule id and line, and 23 look-alikes that must
  not be (documentation keys, near-miss tokens, hashes, UUIDs, lockfile
  digests, base64 images, notebook outputs, placeholders, public keys, config
  references). `tests/scan_quality.rs` runs the real `evnx scan` over it and
  prints precision and recall overall, per family (cloud, vcs, payment, chat,
  keys, jwt, ai, saas, database, generic) and per file format. A drop in recall
  anywhere fails the build; so does a precision drop of more than 0.02. The
  committed numbers are `tests/scan_corpus/baseline.json`; move them on purpose
  with `EVNX_UPDATE_SCAN_BASELINE=1 cargo test --test scan_quality -- --nocapture`.
  No secret-shaped value is committed: the files are templates filled at test
  time from parts, and a test fails if one holds a value that matches a rule.
  In CI the table is also written to the job summary.

- **`init`'s `schema.json` says how `scan` sees each secret variable** (RM-91).
  A new `scan` section in `src/assets/schema.json` has an entry for every
  variable the catalogue declares that `scan` would treat as a credential, or
  that sits behind a browser-exposed prefix: the id of the rule that reports its
  value (`stripe-live-secret-key`, `github-token`, ...), `heuristic` when only
  the generic name and entropy checks would, or `public` when a prefix from
  `PUBLIC_PREFIXES` (`NEXT_PUBLIC_`, `VITE_`, ...) puts it in the client bundle.
  Additive: the rest of the file is unchanged. `schema::loader::scan_view(name)`
  reads it. `tests/schema_scan_view.rs` holds the section, `rules.toml` and the
  prefix list in step, and checks each claim against the scanner itself, so a
  renamed or removed rule, a dropped variable or a new prefix breaks a test.
  It needs no target-format catalogue (RM-61): the rule ids come from the rule
  definitions.

- **`tests/invariants.rs`: evnx accepts what evnx generates** (F14-8, OW-17).
  Chains commands and feeds each one's output to the next: every `init`
  component and blueprint must `validate` (placeholders are the only error),
  `doctor` (no error) and `scan` (no finding) and parse; `convert` of a `.env`
  holding quotes, `$`, `#`, spaces, `=`, unicode, an empty value, a multi-line
  value and the words YAML reads as something else must read back to the same
  keys and values in every format (JSON, YAML, TOML and base64 parsed by their
  own readers, the script formats run under `sh` against stand-ins for
  `gcloud`, `az` and `heroku`); every `migrate --print-only` script passes
  `sh -n`; and `sync`, `add` and `remove` leave files that parse, with `diff`
  of a file against itself clean. Found one bug, fixed below.

- **Known-answer tests for every primitive and for evnx's own envelope** (SEC-1,
  `tests/crypto_kat.rs`). The official vectors run against the crate versions in
  `Cargo.lock`: BLAKE3 hash, keyed hash and derive_key (the BLAKE3 team's
  `test_vectors.json`, vendored unchanged), HKDF-SHA256 (RFC 5869), X25519
  (RFC 7748), Ed25519 (RFC 8032), ChaCha20-Poly1305 (RFC 8439),
  XChaCha20-Poly1305 (draft-arciszewski-xchacha), AES-256-GCM (McGrew and
  Viega, Test Case 16) and Argon2id (RFC 9106). Golden vectors generated once
  from `evnx-crypto` 0.2.1 pin evnx's wire format: master-key derivation, the
  vault key wrapped under the master key, the blob (`nonce || AES-256-GCM`
  bound by `vault_aad`) and its BLAKE3 hash, an encrypted private key and the
  three public keys derived from it, and a hybrid X25519 plus ML-KEM-768 wrapped
  vault key. Changing any of them is a breaking protocol change. The tests live
  here because `evnx-crypto` is a separate crate evnx consumes from crates.io.
  Adds four dev-dependencies (`chacha20poly1305`, `x25519-dalek`, `hkdf`,
  `ed25519-dalek`) that are already in the build graph.

- **Local fuzz targets for the `.env` parser, the scan engine and decryption**
  (SEC-1, `fuzz/`). A cargo-fuzz project of its own, outside every build and
  without a CI job: `env_parser` (every `ParserConfig`), `scan_engine` (one
  in-memory file read as `.env`, text, JSON, YAML, TOML or a Jupyter notebook)
  and `crypto_decrypt` (`evnx-crypto` on arbitrary ciphertext, wrapped keys and
  encodings, which must always return an error). `fuzz/README.md` says how to
  run them; `fuzz/seeds/` holds small starting inputs. The directory is excluded
  from the published crate.

### Changed

- **Repo files: CODEOWNERS, Dependabot grouping for cargo, a PR template**
  (G5 to G7). `.github/CODEOWNERS` assigns the workflows, scripts, build script,
  manifests, `.cargo/`, Dockerfile, `pyproject.toml` and `src/assets/` to the
  owner. The cargo entry in `dependabot.yml` groups minor and patch updates
  (`open-pull-requests-limit` stays 0, as documented there). The PR template asks
  what changed, how it was tested, and whether it touches workflows, scripts,
  `build.rs` or dependencies.

- **`SECURITY.md` states the support policy** (RM-79). The latest minor gets fixes;
  the previous minor gets security fixes for 90 days after the next minor ships;
  older versions get none. It also states the minimum supported Rust version
  (1.87, the `rust-version` in `Cargo.toml`, checked by the CI `MSRV` job) and
  how it may change, and links to the security notices at evnx.dev/security.

- **`scan` reads files in parallel** (RM-74). Files are scanned on all cores and
  reported in path order, so text, JSON, SARIF and GitHub output, the exit code
  and the notes on stderr are the same as before and the same at any thread
  count. `RAYON_NUM_THREADS=N` caps the threads (`1` is the old behaviour).
  Measured on a 4,500-file, 51 MB tree on two cores: 9.4 s to 4.9 s with the
  built-in rules, 10.9 s to 6.2 s with the gitleaks pack. `-v` lines and
  `evnx:allow` warnings are now printed together after the scan rather than as
  each file is read.

### Fixed

- **`convert` output shapes checked against each tool's documented input
  (RM-65, I-092, I-093, I-097).** `vercel` prints the array of
  `{key, value, type, target}` that Vercel's create-environment-variables API
  takes, with `type` `sensitive` for a secret-looking name or value (the same
  classifier as `platform`). `doppler` prints the flat JSON object
  `doppler secrets upload` reads, not `{value, computed}` per name. `terraform`
  keeps the case of each name (it lowercased them) and lets `--transform`
  change it; `A_B` and `a_b` no longer collide. It still writes `.tfvars`
  values; the new `--terraform-declarations` writes a `.tf` of `variable` blocks
  instead, with `sensitive = true` and no default for a secret-looking
  variable, so no secret lands in a file people commit. `heroku` sets
  every variable in one shell-quoted `heroku config:set A=… B=…` call, so the
  app restarts once. `doppler` and `vercel` are no longer marked experimental;
  `railway` still is, because Railway documents no schema for its JSON import.

- **`scan -v` says names are checked in Dockerfiles, Containerfiles, shell
  scripts and Python modules.** They print `read as text: value patterns, and
  names in assignments`; other text files keep `value patterns only, names not
  checked`. The JSON `read_as` stays `text`.
- **`scan`: false positives found by the RM-70 corpus** (SCAN-FP).
  - A PEM or OpenSSH private key is one `private-key` finding; its base64 body
    lines are no longer also `high-entropy-string`.
  - The body of a `PUBLIC KEY`, `RSA PUBLIC KEY` or `CERTIFICATE` block, and
    the blob of an `ssh-rsa` or `ssh-ed25519` public key line, are not
    reported: public material is not a secret.
  - `CACHE_KEY`, `ETAG_KEY` and `IDEMPOTENCY_KEY` holding a 32, 40 or 64 digit
    hex digest are identifiers, not credentials. Any other word in the name
    (`CACHE_API_KEY`, `API_KEY`, `HASH_KEY`) or any other value keeps the check.
  - A Stripe publishable key (`pk_live_`, `pk_test_`) is public by design and
    is not reported by name or by entropy. A secret key under `NEXT_PUBLIC_`
    is still reported.
  - YAML, JSON and TOML references are not values: a whole-value template
    (`{{ .Values.apiToken }}`, `${{ secrets.TOKEN }}`), anything under a
    Kubernetes `secretKeyRef` or `secretRef`, and a lowercase secret name in a
    `secrets:` list (`- db_password`).
  - Names ending in `_PASS` (`RABBITMQ_DEFAULT_PASS`, `DB_PASS`) are password
    names, for `scan` and for masking. `BYPASS_CACHE` and `COMPASS` are not.
- **`scan`: names are checked in Dockerfiles, shell scripts and Python
  modules** (SCAN-NAMES). A file read as text was judged by value alone, so
  `ENV DB_PASSWORD=<random>` (also `ARG`, the `ENV KEY value` form and
  continuation lines), `export DB_PASSWORD="<random>"` or `DB_PASSWORD=<random>`
  in a `.sh`, `.bash`, `.zsh` or `#!`-script, and `DB_PASSWORD = "<random>"` in
  a `.py` file scanned clean. Those assignments now get the name check, the
  placeholder, empty-value and reference filters a `.env` line gets, and are
  reported as `sensitive-config-key` on the right line. Never flagged: `ARG X`
  with no value, `$VAR`, `${VAR}`, `$(cmd)`, backticks, `os.environ[...]`,
  `os.getenv(...)`, `settings.X`, f-strings, empty strings and placeholders.
  Commented-out assignments are left to the value rules.
- **`scan`: the `github-token` rule matches stateless GitHub App installation
  tokens** (SCAN-GHS). Since GitHub finished its rollout on 2026-10-02, `ghs_`
  tokens, the Actions `GITHUB_TOKEN` among them, are `ghs_<appid>_<JWT>` (about
  520 characters) and the classic 36 to 40 character shape missed them. The
  rule now has a second branch for that form and keeps the classic one. It is
  reported once, as `github-token`, not also as `jwt` or `high-entropy-string`;
  a trailing `.`, `,` or `)` is not part of the match.
- **`scan` no longer flags the Neon sample URL `init --with neon` writes**
  (F14-8). `postgresql://user:password@ep-example-123456.<region>.aws.neon.tech/...`
  was reported as a live connection-string credential, so a new project did not
  scan clean. A host with an `example` label is now a placeholder host, as
  `localhost` and `example.com` already were; `user:password` is still required,
  so a real host with those credentials, or a real password on an example host,
  stays a finding.

- **Monorepos: paths in `.evnx.toml` are read from the folder that holds it, and
  `doctor` notices nested `.env` files** (F14-10, I-333, I-331).
  - A relative path in `.evnx.toml` means "from the folder holding this file",
    wherever evnx runs below it. That was already so for `[defaults] example`
    and `[cloud] file`; `[scan] exclude` patterns with a `/` now are too, so
    `apps/web/fixtures/**` excludes that folder from a scan run in `apps/web`.
    Patterns as written still match (a union), and a pattern with no `/`
    matches anywhere as before. Flags are relative to where you run.
  - `doctor` lists env files in subfolders (`apps/web/.env`, up to five, then
    "and N more") as info with `evnx doctor apps/web` as the hint; it checks
    only the folder you gave. `node_modules`, `target`, `.git` and other
    dependency, build and hidden folders are skipped, as `init` skips them.
    `init` already named a nested `.env` and touches none.
- **`scan` reads Jupyter notebooks cell by cell** (F14-6, OW-4). A notebook is
  JSON, so a key in a cell or an output sat behind string escapes and was
  missed. Each cell's `source` (code and markdown) and each output's `text`,
  `data["text/plain"]` and `traceback` are now read unescaped, and a finding is
  located by cell: `nb.ipynb:2 (cells[3].outputs[0].text)`, the line being
  within that cell or output. Image output is not read. A notebook that does not
  parse is scanned as text, as before. The baseline fingerprint of a notebook
  finding now includes its cell path.

- **`platform pull`: no more "already up to date" for a file that does not exist.**
  When Vercel has nothing for the environment and the local file is absent, pull
  says `nothing to pull; <file> not created` (exit 0). An existing file with
  nothing to change still reads "is already up to date".
- **`platform push`: the plan says when it splits a shared entry.** A row now reads
  `~ KEY secret update (split: Preview, Production keep their own entry; …)`, the
  summary counts `N split (shared entry left)`, and `--format json` has
  `summary.split` and, per entry, `split` and `keeps_shared_entry`.
- **`platform`: the state file keeps one record per environment** (PLAT-STATE).
  `.evnx/platform/vercel.json` held a single environment's record, so pulling
  production after development made a development `push` warn "no state" instead
  of stopping (exit 14) on a change made on Vercel. It now holds a record per
  project, team and environment, and a push checks only its own. The old
  single-record file is still read, and upgraded by the next `pull` or `push`.
- **Backups no longer pile up.** Every command that keeps the replaced file as
  `<file>.bak` (`platform pull`, `cloud pull`, `restore`, `diff --apply`,
  `validate --fix`, `remove`) now keeps exactly one: `<file>.bak` is replaced on
  each write instead of becoming `.bak.2`, `.bak.3`, … Old numbered copies of
  that same file (`<file>.bak.<digits>`, nothing else: `.bak.old` and
  `notes.bak.txt` are never touched) are removed on the next write, with one line
  saying how many. `.gitignore` gets a single `*.bak` line, once, under the same
  `--gitignore`/`--no-gitignore`/`--yes` rules, instead of a question per copy;
  nothing is staged or committed. Because the backup is replaced, a second edit
  in a row leaves a copy of the first edit's result, not of the original.

- **`platform diff`: a Secret present on both sides is no longer a difference**
  (F1). Vercel never returns a Secret's value, so such a variable made `diff` exit
  1 forever and the command was useless as a CI gate. It now prints as
  `= secret  present  (write-only, not compared)` and counts as unchanged for the
  exit code. **`diff --strict`** restores the old reading (an update, exit 1). In
  `--format json` the entry is `"action": "unchanged"` with `"compare":
  "write_only"`, the summary gains `present`, and the document gains `strict`; no
  existing field was removed.
- **`platform`: a 403 that says `invalidToken` exits 10, not 11** (F2). The
  message is "the token is invalid or expired; create one at
  vercel.com/account/tokens" instead of a hint about the project and team. A 403
  without that flag stays 11.
- **`platform diff` with no `.env.<env>` and no `.env` compares against an empty
  local side** (F3): every Vercel variable is "remote only", and a note says so,
  instead of exit 2. A `--file` that does not exist is still an error.
- **`platform pull` and `push` offer to add `.evnx/platform/` to `.gitignore`**
  (F4), the same yes/no question the env files get, on a terminal without
  `--yes`. `--gitignore` adds it without asking; otherwise the text hint stays.

- **`evnx spec init` wrote `[vars.spring.datasource.url]` for a variable with dots in its name.**
  TOML reads that as nested tables, so `evnx validate` then reported `Missing required variable:
  spring` and unknown keys. Names that are not TOML bare keys (anything but `A-Za-z0-9_-`) are
  now quoted, as `[vars."spring.datasource.url"]`, wherever evnx writes or prints a
  `[vars.NAME]` table (`spec init`, `add`, `remove --contract` messages and the `validate`
  hints). Bare names such as `my-var` and `9LIVES` stay unquoted. A `.evnx.toml` already written
  with the unquoted form must be edited by hand: quote the name.
- **`evnx migrate --to vercel` printed `production` for a development file.** With
  `--env-name development` (or `preview`) it read `.env.development` but every printed
  `vercel env add` said `production`, and the dry-run said `Environment : production`; every
  earlier version did this. The environment now follows the file that was read
  (`.env.development`/`.env.dev` is `development`, `.env.preview` is `preview`, anything else,
  including plain `.env`, is `production`). **If you ran it for a development or preview
  file, check Vercel production for development values.**
- **`evnx add --help` said a declined confirmation exits 0**; it exits 4, as
  0.13.0 made it (the help text was not updated). It now lists 0, 2 and 4.
- **Vercel secrets are now `sensitive` in `development` too** (`convert --to vercel`,
  `migrate --to vercel`). 0.13.0 kept them out of `development` because Vercel rejected a
  Sensitive variable there; Vercel reversed that rule on 2026-08-24 ("Secrets are allowed in
  Development", [docs](https://vercel.com/docs/environment-variables/sensitive-environment-variables),
  [changelog](https://vercel.com/changelog/environment-variables-now-use-config-and-secret-types)).
  `convert --to vercel` now gives a secret-looking variable all three targets (`production`,
  `preview`, `development`) and no longer prints the "not set for development" warning;
  `migrate --to vercel` adds `--sensitive` for `development` as for the other environments.
  The two commands agree again. `--sensitive` is the legacy spelling of the Secret type and
  still works.
- **A scan rule's `names` now beats a built-in rule in YAML and JSON too.** A key such as
  `app: secret_key: sk_live_…` reported the built-in Stripe rule instead of the
  project's rule, because the text pass (no key) found Stripe and its remediation URL
  outranked the named rule; `.env` was already right. `names` stay case-sensitive regexes
  in every format, as in `.env`: write `(?i)` or both spellings to cover `SECRET_KEY` and `secret_key`.
- **Two `remove` (or `sync --prune`) runs on the same file can no longer undo
  each other** (E-7). A run now takes an advisory lock file beside each file it
  writes (`.evnx-<name>.lock`, created exclusively, holding its process id)
  before it checks the file is unchanged and writes. The second run stops at
  once with exit 2, "another evnx (process N) is changing .env", and changes
  nothing; a lock left by a crashed run is taken over (the process is gone, or
  the lock is over ten minutes old). No locking crate is a dependency and
  `File::lock` needs Rust 1.89, so a lock file it is.
- `remove` and `remove --check` say when two environment files differ only in
  case (`.env.Staging`, `.env.staging`): they are separate files except on a
  case-insensitive filesystem, and are never merged (G-2).
- **A secret under a browser-exposed prefix is worse, and says why** (F14-5).
  `VITE_`, `NEXT_PUBLIC_`, `REACT_APP_`, `EXPO_PUBLIC_` and the other prefixes
  `scan` already knew are inlined into the client bundle. `scan` now raises such a
  finding's severity one level (`low` stays `low`: a Maps browser key or a Sentry
  DSN is meant to ship), and `validate` has a new error, `public_secret`, for a
  secret-shaped value (a provider key, a private key, a password in a URL) under
  one of them; `--ignore public_secret` skips it. The prefix list is one list,
  shared with `platform ... --to vercel` (it gains `STORYBOOK_`, and matches in any
  case).
- `vault share` takes `--user` as well as `--with`, and `vault role` and
  `vault revoke` take `--with` as well as `--user` (F14-7, OW-16): the member's
  email under whichever name you learned first. The aliases were already in the
  parser; this adds the test that holds them, so neither flag can be dropped by
  accident.
- `convert --to json` and `--to vercel` warn, on stderr, when `--exclude` is used
  without `--include` (F14-9, OW-19). `--exclude` is a denylist, so a variable you
  did not think of is copied into a file that usually ends up in an app build or a
  web bundle (`ANDROID_KEYSTORE_PASSWORD` does not match `*_SECRET*`). The output is
  unchanged and the exit code stays 0; the warning says to list what may go there
  with `--include`.
- `cloud push` reads the vault's current version after the password prompt and
  the Argon2id unlock, not before (CLOUD-409). The version it sends as
  `base_version` is now read just before encrypting, so the window in which a
  teammate's push makes yours answer 409 no longer includes a person typing a
  password. A wrong password also stops before any version request.
- The cloud master password is read by `utils::secret_source`, as `backup` and
  `restore` read theirs (CLOUD-PW, the cloud half of B-WP3). `--password-stdin`,
  `EVNX_MASTER_PASSWORD` and the prompt behave as before, and the notice on
  stderr is unchanged. New: `EVNX_MASTER_PASSWORD_FILE` names a file whose first
  line is the password (nothing else is trimmed), read before the variable and
  announced without the value; a missing or empty file is an error. Changing a
  password (`rotate-master-password`) and `login` still always ask. Tests cover
  each source in order.
- **`cloud` warns when a vault's "latest" goes backwards** (RM-89, a client-only
  slice of P6). The CLI remembers the highest version of each vault it has seen
  (pushed, fetched, or reported as latest) in `high-water.json` in the config
  directory: a vault id and a number, no name, key, value or hash. When the
  server later reports a lower latest (a version removed, a rollback, a restored
  backup), `push`, `pull`, `run`, `diff` and `export` print a warning on stderr
  naming both numbers and `evnx cloud history`. It is a hint and never stops
  the command; it is per machine, and `vault delete` forgets the vault.
- **A vault id typed in upper case is stored in lower case** (C10).
  `--vault 0B8A…` was kept verbatim and bound into the encrypted version's AAD,
  while the server's id, which a pull by name uses, is lower case, so a version
  pushed by an upper-case id could not be pulled by name. The id is now
  lower-cased as soon as it is read, and an id is matched in any case against
  `vault list`. **Pushes already made with an upper-case id:** they were sealed
  with that spelling, so they open only with the same upper-case id, which only
  0.13.0 and earlier still send (`evnx cloud pull --vault <the same upper-case
  id>`). Pull them once with 0.13.0 and push again with this version; versions
  pushed from now on open by id or by name.
- **`migrate` keeps values off the command line where the tool allows it, and
  says so where it does not** (K8). For `aws-secrets-manager` the printed
  commands now write the JSON to a private (`umask 077`) temp file through a
  quoted heredoc and pass `--secret-string file://"$f"`, then remove the file,
  as the Azure commands already did: the values no longer show in `ps` or shell
  history, and the stored secret is exactly the JSON. `heroku`, `doppler`,
  `infisical` and `railway` take values only as arguments, so a one-line warning
  on stderr under the commands says they can show in `ps` and shell history and
  should be run on a trusted machine (`-q` does not hide it; `> run.sh` does not
  capture it).
- **Paid-user output gaps** (F14-11, review F6, F7, F10, F11).
  `cloud history` names you as `you (me@example.com)` instead of `you`. A push
  by an API token is still recorded under its owner, so token versus person
  needs the server and is not done here. `vault create` prints one `Next:` line
  that stays true when `cloud link` is run after it, instead of a `--vault` hint
  that `link` then contradicted. A push into a production vault from the default
  `.env` shows its production warning once: the question when it asks, the `!`
  line only with `--yes`. `auth status` and `cloud status` print
  `client    evnx <version>`.
- **`@evnx/cli` works where install scripts do not run** (R6). pnpm 10+ and bun
  skip `postinstall`, so the placeholder `bin/evnx` (exit 1) was never replaced
  by `install.js` and `evnx` was broken there. `bin/evnx` is now a Node launcher
  that resolves `@evnx/evnx-<platform>-<arch>/package.json`, runs the binary next
  to it with the terminal attached, and forwards the exit code and any signal; a
  missing platform package gets a clear error naming `--omit=optional`.
  `install.js` and `postinstall` are gone. The global-install warning that
  another `evnx` comes first on `PATH` (RM-42) lived in `install.js` and goes
  with it; `evnx update --list` still lists every copy.

## [0.13.0] - 2026-11-08

**Read this first: what changes for scripts and CI.** Each item has its own
entry below with the details and how to migrate.

1. **`.env` expansion is top to bottom**, as Compose does it. A forward
   `${VAR}` is an error naming the line to move. `evnx validate` on 0.12.0
   already lists every affected line as `expansion_order`.
2. **Keys with `.`, `-`, `[`, `]`, a leading digit or non-ASCII letters are
   read**; outputs that cannot hold them refuse them by name.
3. **`evnx scan --format json` is `schema_version: 2`**: `severity` (how bad)
   is separate from `confidence` (how sure). `--severity` now filters on risk;
   the old meaning is `--confidence`. SARIF `ruleId` is the stable rule id.
4. **More findings**: 63 built-in rules (13 in 0.12.0), names checked inside
   YAML, JSON and TOML. A `--severity high` gate may start failing; a
   baseline (`evnx scan --update-baseline`) or allow markers adopt existing findings.
5. **Cloud commands exit 10–15** by failure class (table below), not 1 or 2.
6. **`migrate --to gcp-secret-manager` names secrets `db-url`**, as
   `convert` does; a project migrated with 0.12 gets new secrets beside the old.
7. **Clerk and UploadThing `sk_live_` keys have their own rule ids**, no
   longer `stripe-live-secret-key`: update baselines and allow markers on them.
8. **`convert --to vercel` marks secrets `sensitive`** (production and
   preview only), **`evnx add` exits 4** when declined, and
   **`backup`/`restore --output -` are refused**.

**New:** `evnx remove`; scan rule files, packs from
[evnx-rules](https://github.com/urwithajit9/evnx-rules) (`gitleaks`,
`betterleaks`) and a Betterleaks importer; allow markers and baselines;
`scan --staged` and `scan hook`; provider and category on every rule;
repeatable `--vault` on `cloud run` and `cloud pull`; reasons on refused cloud
requests; `cloud audit` names removed members.

**⚠️ Cloud commands exit 10–15 for server failures, where they exited 1 or 2** (RM-55, decision X3).
`evnx auth`, `evnx vault`, `evnx org` and `evnx cloud` now exit with a code that says what failed,
so a pipeline can tell "sign in again" from "the server is down" without reading the message:

| Code | Meaning |
|-----:|---------|
| 10 | not signed in, or the session / `EVNX_TOKEN` was refused |
| 11 | forbidden (role too low, not a member, token scope), or email not verified |
| 12 | plan limit reached |
| 13 | server unreachable, or answered by something that is not evnx (proxy, firewall, captive portal) |
| 14 | conflict (someone else pushed first), or account locked |
| 15 | server error, or rate limited |

- Any script that tested for exactly `1` or `2` after a cloud command needs to accept these.
  Other failures (bad arguments, local errors, a 404, a rejected request body) keep their code.
- `evnx cloud run` / `evnx run` still return the child's own code once it has started; 10–15 can
  only come from a failure before that.
- A 403 now explains why when the server says (needs the `<role>` role, not a member, API token
  restricted to another vault); a `Retry-After` is shown as "Try again in N s."; an HTML error page
  from a proxy is reported as "not from evnx" instead of as a server error. All of this works
  against servers that do not send the new fields yet.

**⚠️ `evnx migrate --to gcp-secret-manager` now creates `db-url` where 0.12 created `DB_URL`**
(I-098, RM-62). `convert --to gcp-secrets` has always lowercased names and written `_` as `-`;
`migrate` kept the `.env` name, so the two commands named the same variable differently. Both
(and `cloud export --to gcp-secrets`, which renders through `convert`) now take the name from one
function, so they cannot drift.
- A project migrated with 0.12 gets new secrets beside the old ones: `DB_URL` stays, `db-url` is
  added. Point the app at the new names, then delete the old upper-case secrets
  (`gcloud secrets delete DB_URL --project=my-project`).
- `A_B` and `a_b` becoming one `a-b` is refused by name, as in `convert`.

**⚠️ `convert --to vercel` writes `"type": "sensitive"` for secret-looking variables** (RM-65,
experimental). They were all `"plain"`. A variable whose name or value looks secret
(`DB_PASSWORD`, a token, a URL with a password) now gets `"target": ["production", "preview"]`:
Vercel's API rejects a Sensitive variable in `development`, so it is not set there, and evnx says
how many on stderr (the JSON is unchanged otherwise). Other variables stay `"plain"` for all three
targets. `migrate --to vercel` adds `--sensitive` to `vercel env add` for those variables, except
when the environment is `development`.

- **Three more built-in rules, 63 in all** (C12, RM-92): `gitlab-job-token` (`glcbt-`, medium),
  `flyio-token` (`FlyV1 fm2_` / `fm2_`, critical) and `azure-devops-pat` (the 84-character PAT
  with the fixed `AZDO` signature, high), each only where the provider's own docs state the
  format. A GCP service-account key file (`"private_key": "-----BEGIN PRIVATE KEY-----\n…"`) was
  already reported by `private-key`; a test now locks that in.

**⚠️ `CLERK_SECRET_KEY=sk_live_…` and `UPLOADTHING_SECRET=sk_live_…` change rule id** (C10,
RM-92, CV-2). Clerk and UploadThing reuse Stripe's `sk_live_` prefix, so both were reported
as `stripe-live-secret-key` and sent you to Stripe's dashboard. Two new rules, `clerk-secret-key`
(Clerk, `auth`) and `uploadthing-secret-key` (UploadThing, `saas`), both critical, fire when the
variable (or YAML/JSON/TOML key) has Clerk's or UploadThing's name; **60 built-in rules, up
from 58**. Under any other name, or in plain text, the value stays `stripe-live-secret-key`.
- Update baselines and `evnx:allow stripe-live-secret-key` markers on those lines to the new
  ids; the old ones no longer match, so the finding reappears until you do.
- New optional rule field `names` (regexes matched against the variable/key name) for your own
  rule files and packs: the rule never fires on text with no name, and beats an unconstrained
  rule matching the same value. An invalid `names` expression is a load error naming the file
  and rule. `evnx scan rules test` checks a rule's value shape and ignores `names`.

**Every built-in scan rule names its provider and a category** (C11, RM-90). Additive: no
rule, id or existing JSON field changes.
- `rules.toml` gives all 58 rules a `provider` and a `category` from a fixed list: `cloud`,
  `source-ci`, `ai`, `payments`, `databases-backends`, `auth`, `messaging-email`,
  `observability`, `infra-secrets`, `saas`, `keys-certificates`, `generic`. A test fails
  for a built-in without both.
- Both fields are optional in your own rule files and packs. An unknown `category` is a
  load error naming the file, the rule and the allowed list. `evnx scan rules test` warns
  (never fails) for a rule missing either.
- `evnx scan rules list` groups by category and shows each provider; unset ones list last
  as "uncategorised". `--category <name>` filters (an unknown name exits 2 with the list).
  `--json` adds `provider` and `category` (null when unset).

**`evnx scan` knows 22 more providers: 58 built-in rules, up from 36** (C3, second wave).
Each prefix was checked against the provider's own documentation (or, for Atlassian, a
statement from its staff), and each rule has fixtures that must match and near misses that
must not. Across evnx-web, evnx-server and evnx-app the new rules report nothing.
- AI billing (critical): Groq `gsk_`, xAI `xai-`, Replicate `r8_`, Perplexity `pplx-`.
- Infrastructure and secrets (critical): HCP Terraform `….atlasv1.…`, Pulumi `pul-`,
  Doppler `dp.st.`/`dp.pt.`/`dp.ct.`/`dp.sa.`, Supabase `sbp_` and `sb_secret_`, age
  `AGE-SECRET-KEY-1`.
- Source and CI (high): GitLab runner `glrt-`, deploy `gldt-` and trigger `glptt-` tokens;
  GitHub refresh tokens `ghr_` join the existing GitHub Token rule.
- SaaS (high): Stripe webhook signing secrets `whsec_`, Databricks `dapi`, Atlassian API
  tokens `ATATT3…`/`ATCTT3…`, Bitbucket app passwords `ATBB` (medium confidence), New Relic
  `NRAK-`, Grafana `glsa_` and `glc_`, Postman `PMAK-`, Notion `ntn_`.
- A `--severity high` gate now fails on these. `[scan] disable` takes each by name, listed in
  `evnx scan --help`.

⚠️ **`.env` references now expand top to bottom, as Docker Compose does** (P1,
D10). A `${VAR}` reads the value assigned **above** it; until now evnx read each
variable's last value in the file. Measured with Docker Compose v5.7.0, which now
agrees on every case below. 0.12.0 warned about each affected line
(`expansion_order`); that warning is gone because the difference is.
- `B=1`, `A=${B}`, `B=2` gives `A=1` (was `2`).
- A **forward reference** fails: `A=${B}` above `B=1` is an error that names the
  line to move ("`${B}` is assigned below it, on line 2 … move that line above
  line 1"). It was `1`.
- `A=1`, then `A=${A}3`, gives `13`. It was a circular-expansion error, so no
  working file depended on it. Circular and too-deep expansion can no longer
  happen: every reference reads a value already settled.
- A forward bare `$B` (no braces) keeps the text `$B`, as any undefined bare
  reference does; it was the value from below. `validate` reports it as the new
  `forward_reference` warning. Compose reads it as empty.
- `validate`'s duplicate-key warning no longer advises removing an earlier
  assignment that a line in between reads.
- *Migrate:* run `evnx validate` on each env file before upgrading; with 0.12.0
  every line that changes is already listed as `expansion_order`. Move each
  definition above the lines that use it. `--ignore expansion_order` is still
  accepted and does nothing.

⚠️ **Keys may contain `.`, `-`, `[`, `]`, a leading digit and non-ASCII letters**
(P1, D12). The parser now reads the names Docker Compose reads (measured, v5.7.0),
such as `spring.datasource.url`, `my-key`, `1FOO` and `a[0]`; a file holding one
was refused outright. `/`, `@`, `+`, `$`, spaces, quotes and braces are still
refused, and the message says what a key may hold.
- `validate` warns that a shell cannot `export` such a name (`not_shell_name`).
- `evnx run` and `evnx cloud run` pass it to the process unchanged.
- Each `convert` format and `migrate` destination that cannot hold a name refuses
  it **by name**, writing or sending nothing: `shell`, GitHub Actions, Vercel,
  Heroku, Doppler, Railway and Infisical take letters, digits and `_`;
  Kubernetes takes `.` and `-`; Terraform takes `-`; GCP and Azure take `-`.
  JSON, YAML, Docker Compose and AWS Secrets Manager take any of them.
  `--exclude` leaves a name out. Every name evnx read before still passes.
- `${my.key}` resolves (Compose itself refuses that template). A bare `$my.key`
  stops at the `.`, as in Compose, and `${my-key}` is `${my}` with the default
  `key`, as in Compose and the shell.
- In `.evnx.toml`, a dotted name must be quoted: `[vars."spring.datasource.url"]`.
  Unquoted, TOML reads nested tables, and `validate` now says so.
- `strict` mode still requires uppercase: `MY.KEY` passes, `my.key` does not.
- Library: `ParseError::ForwardReference` is new; `parser::is_env_key` is the
  parser's rule, and `is_valid_key` stays the shell rule. `Document` no longer has
  `order_differences`.

⚠️ **`evnx add` exits 4 when you answer no** (R1). Saying no to "Add these
variables to …?" (or pressing Esc there) wrote nothing and exited **0**, the
same code as a write, so a script could not tell the two apart. It now exits
**4**, as `restore`, `cloud pull` and `remove` do for a declined confirmation.
Esc at an earlier question (picking an id, `add custom`'s questions) still
exits 0. *Migrate:* a wrapper that treats any non-zero exit from an interactive
`add` as a failure should accept 4 as "cancelled".

⚠️ **`evnx scan`: severity and confidence are now two things** (C2, RM-49,
RM-50). A finding had one level, `high`/`medium`/`low`, which was confidence
(how sure evnx is), and `--severity` filtered on it. A Google Maps browser key
could not be described: its shape is certain, and it is meant to ship in a web
page. Every finding now has a **severity** (how bad it is if real: `critical`,
`high`, `medium`, `low`) and keeps its **confidence**.
- `--severity` filters on severity. The new `--confidence` (and
  `[scan] confidence`) filters on certainty; both must pass.
  `--severity high` keeps almost exactly what it kept before, since the rules
  that were high-confidence are high- or critical-risk.
- ⚠️ A short value under a secret-like name (`API_TOKEN=abcd1234`) was medium
  confidence and is now **high severity**, so a `--severity high` gate now fails
  on it. Add `--confidence high` for the old behaviour.
- ⚠️ A `[[scan.patterns]]` rule with no `severity` is **medium**, so a
  `--severity high` gate no longer fails on it. Give the rule
  `severity = "high"` (or `"critical"`) to keep the gate.
- The JSON carries `schema_version: 2`, and each finding a `rule_id` and a
  `severity`; `summary.severity` counts by severity. `confidence` and the
  existing counts are unchanged. *Migrate:* JSON consumers that read
  `confidence` as severity should read `severity`.
- ⚠️ SARIF `ruleId` is now the rule's stable id (`aws-access-key`, was
  `secret/aws-access-key`; `stripe-live-secret-key`, was
  `secret/stripe-secret-key-live`), and `level` comes from severity. GitHub
  code scanning will see existing alerts as new rules once. The terminal and
  `--format github` show severity.
- The Google API key rule is now high confidence, low severity.

⚠️ **`evnx scan`'s entropy fallback is measured, and catches most random keys**
(C4, RM-53). The fallback for secrets with no provider prefix reported a value of
32+ characters with entropy above 4.8. Measured over a corpus
(`docs/scan-thresholds.md`), that caught only 2–4% of random 32-character keys
and 40–48% of 40-character ones, since a random string's entropy is capped by
its length. It is now **4.3**, applied only to values made of base64 or URL-safe
characters that are not npm `sha512-` integrity hashes: 95%+ of 32-character and
all 40+ character keys are reported, and no hash, SHA, checksum, UUID or source
token in the corpus is. On real repositories this **lowers** the count: evnx-web
went from 847 entropy findings (lockfile hashes) to 7. Values in a variable
named like a public key (`PUBLIC_KEY`) are not judged by entropy. Hex keys are
still never reported this way (their entropy is that of a SHA). The AWS
secret-key check uses the same 4.3 (was 4.5). Entropy is now computed per
character, not per byte, which raised it for non-ASCII text.

### Added
- **`evnx cloud run` and `evnx cloud pull` take `--vault` more than once** (RM-59, GitHub #128).
  `evnx cloud run --vault acme/shared --vault acme/prod -- ./deploy.sh` opens every vault with one
  master-password unlock and merges them left to right: the first vault's keys, then each later
  vault's new keys.
  - A key held by two or more of the vaults is an error (exit 2) before the command runs or a file is
    written: `DATABASE_URL is in both acme/shared and acme/prod`. `--allow-override` lets the later
    vault win instead; each overlap is named on stderr (key and winning vault, never a value).
  - `--version` selects a version of one vault, so it is refused with more than one `--vault`.
    `--include`/`--exclude` and `--file`/`--env-name` apply to the merged result; a merged pull
    writes `.env` unless told otherwise. One `--vault`, or none, behaves exactly as before.
- **Rule packs: `evnx scan rules add | update | remove`, and a lock file**
  (C7; S2, S4, S6).
  - `evnx scan rules add <name | url | path> [--format gitleaks] [--personal]`
    writes `.evnx/rules/<name>.toml` and records its sha256 in
    `.evnx/rules.lock`; commit both. A name comes from the catalogue,
    [evnx-rules](https://github.com/urwithajit9/evnx-rules) (`gitleaks`, 221
    rules), and the download must match the sha256 its index lists.
    `EVNX_RULES_CATALOGUE` points at a mirror.
  - ⛔ A scan refuses a pack whose bytes no longer match the lock, or that is
    missing, and names `update` and `remove`. A scan never downloads
    anything. Hand-written rule files have no lock entry and are not checked.
  - `update [<name>] [-y]` fetches again, shows the rule counts and the ids
    added and removed, and asks before replacing. `remove <name>` deletes a
    pack and its lock entry, never a hand-written file.
  - `--format gitleaks` converts on import: ids get the pack name in front
    (`gitleaks-…`), Go's ASCII `\w`/`\d`/`\s` become explicit classes, and
    keywords, entropy, the secret group and allowlists (regexes and
    stopwords) carry over. Rules that cannot convert are listed with the
    reason, never dropped silently.
  - It also reads **Betterleaks**, the gitleaks fork (C13): `confidence`
    carries over, `valueGroup` is the secret group, rules marked `skipReport`
    (parts of a composite) are skipped and listed, and the leading
    `entropy(finding["secret"]) < N` clause of a CEL `filter` becomes the
    rule's entropy floor. The rest of a filter, and a composite's
    `components`, cannot be expressed; those rules are counted in the pack
    header, as lost allowlists are.
  - Downloads need the `net` feature (in every prebuilt binary) and are
    https only, or plain http to this machine.
- Rule files gain `keywords` (the rule is tried only on text holding one, so
  hundreds of rules stay fast), `secret_group` (the part that is the secret:
  judged, reported and masked), and `allow` / `allow_line` (expressions that
  drop a match). `evnx scan rules test` summarises rules with no fixtures in
  one line.
- **`evnx scan --staged` and `evnx scan hook`** (C9; S11, S12).
  - `--staged` scans what the next commit records, read from the git index
    with one `git cat-file --batch`, never from disk: a secret staged and then
    edited out on disk is still found, and an unstaged one is not. Paths limit
    it to staged files under them. Staged files are scanned whatever
    `.gitignore` says. Nothing staged exits 0 ("nothing staged, nothing
    scanned"); outside a repository exits 2. Findings carry `"git": "staged"`,
    and the next steps say `git restore --staged`, never `git filter-repo`.
  - `evnx scan hook install | uninstall | status` adds a managed block that
    runs `evnx scan --staged` to the repository's `pre-commit` hook
    (`core.hooksPath` honoured). The hook's own lines are kept, a reinstall
    replaces the block, and `uninstall` removes only the block. A hook that
    pre-commit or prek generated is left alone, with the
    `.pre-commit-config.yaml` snippet to add instead. The commit is blocked
    when secrets are staged, when the scan cannot run, and ⚠️ when evnx is not
    on `PATH`. `git config hooks.evnx-scan false` turns it off;
    `git commit --no-verify` skips it once. No secret is printed in full.
  - `.pre-commit-hooks.yaml` gains `evnx-scan-installed` (`language: system`):
    the evnx on `PATH`, no first-run build. CI runs it under pre-commit and
    prek.
  - A folder literally named `hook` is now scanned as `evnx scan ./hook`.
- **Scan rule files you write, and `evnx scan rules`** (C6; S3, S5). Rules in
  the same format as evnx's own load from `.evnx/rules/*.toml` (committed, so
  the team and CI share them), your personal `~/.config/evnx/rules/*.toml`
  (or `$EVNX_CONFIG_DIR/rules`), and each `--rules <file>`, after evnx's own.
  ⛔ They only add: an id evnx or another file already uses is an error
  naming both, never an override. A scan always says when personal rules
  apply. Caps: 2 MiB and 5,000 rules per file. A broken personal folder is a
  warning; a broken project file stops the scan. `[[scan.patterns]]` keeps
  working.
  - `evnx scan rules list [--json]`: every rule, with its id, source,
    severity and confidence.
  - `evnx scan rules new <id> [--personal]`: a rule file to fill in.
  - `evnx scan rules test [<file>]`: each rule against its own `positive` and
    `near_miss` values, every failure reported; exit 1 on any.
  - A folder literally named `rules` is now scanned as `evnx scan ./rules`.
  - `.evnx/rules` and `.evnx/baseline.json` are found beside the `.evnx.toml`
    in force, so a scan from a subfolder uses the project's.
- `evnx commands --json` gives each command `subcommand_required`: whether it
  needs a subcommand (`evnx auth`) or also runs alone (`evnx scan`).
- **`evnx:allow` markers and a baseline for `evnx scan`** (C5, RM-54).
  - `# evnx:allow <rule-id> — reason` on a finding's line or the line above
    silences that rule there, in any comment style. A marker without a reason
    works and is warned about; a bare `evnx:allow`, or one naming another
    rule, allows nothing and says so.
  - `--update-baseline` writes this run's findings to `.evnx/baseline.json`
    (or `--baseline <file>`) and exits 0; from then on a matching finding is
    `known`. The fingerprint is BLAKE3 of the rule, the file and the variable
    or line text, so a line inserted above keeps it and a changed value is new.
    ⛔ The baseline holds no value or preview, so it is safe to commit.
  - Allowed and known findings do not count towards the exit code. They are
    in the JSON's `allowed` and `known` arrays, every finding carries a
    `status` (`new`, `known`, `allowed`) and a `fingerprint`, the summary
    counts them, and `-v` lists them. `findings` and `summary.total` remain
    exactly what fails the run.
- **`evnx scan` knows 23 more providers, and every rule is tested** (C3,
  RM-51/52). New rules: Stripe restricted keys, Azure storage account keys
  and SAS tokens, Twilio, SendGrid, Mailgun, DigitalOcean, npm, PyPI, Docker
  Hub, Shopify, HashiCorp Vault, GitLab, Hugging Face, Heroku (2024 format),
  Sentry DSNs (low severity: they ship in client code) and auth tokens,
  Linear, Discord and Telegram bot tokens, Slack webhooks and Google OAuth
  client secrets. OpenSSH private keys are named as such, and OpenAI
  service-account and admin keys are recognised. 36 rules in all. A rule needs
  a documented fixed prefix, or a fixed length and charset ordinary values do
  not share: Postmark, Cloudflare and Datadog keys and Heroku's legacy UUID
  keys are left out on purpose (`src/assets/rules.toml` says why). Every rule
  has fixtures in `tests/fixtures/rules/` that must match and near misses that
  must not, checked in `.env` and YAML; a rule without fixtures fails the
  suite. On evnx-web, evnx-server and evnx-app (9,315 files) the new rules
  report nothing.
- **PKCS#12 keystores (`.p12`, `.pfx`) are reported** (C3), by their content,
  as `pkcs12-keystore`, critical. A folder walk used to skip them as binary.
- **`evnx scan` checks names in YAML, JSON and TOML** (C8). A structured file
  was read as plain text, so only provider formats and the long-random-value
  fallback applied: `password: <a real password>` in `config.yml` scanned
  clean. Each string value is now checked by its key and its value, and
  reported with its line and key path (`./config.yml:12 (db.password)`), while
  the line rules still run, comments included. A value both paths find is one
  finding. A file that does not parse (a Helm template with `{{- if }}`) is read
  as text, never an error: `-v` says so, and the JSON `files[]` gives
  `read_as: "text"` with `note: "did not parse as yaml"`. Parsed files report
  `read_as: "structured"` (additive under `schema_version: 2`). References
  (`${VAR}`) and non-strings are skipped, as in a `.env`, and a whole sentence
  or script is not judged by entropy: on a real repository's 633 structured
  files this added no findings except named secrets.
- **Rules as data** (C2). The 13 built-in rules moved to
  `src/assets/rules.toml`, compiled into the binary, each with a stable `id`.
  `[[scan.patterns]]` rules take an optional `id`, `severity` and `entropy`
  (drop matches below that Shannon entropy). A rule that re-rates a built-in
  by name keeps its id and severity. `[scan] disable` accepts ids too.
- **`evnx remove` (alias `rm`): take a variable out safely** (R1). Until now a
  variable could only be removed by hand, from up to four places, and a partial
  removal passed `validate` and `spec check` silently. `evnx remove NAME`
  removes it from the env file (`--env-name`, else `[defaults] env_name`, else
  `.env`) and then lists where it still is, with the flag that clears each
  place: `--template`, `--contract` (the `[vars.NAME]` entry in `.evnx.toml`,
  table or inline form) or `--all` (every environment file, the template and
  the contract). After `--all`, `validate`, `spec check`, `sync --check` and
  `diff` all agree.
  - Entries are found with evnx's own parser, so multiline values, `export`,
    duplicates (every one goes, each line reported), CRLF, a BOM and a missing
    final newline are handled. Every other byte stays as it was, and the
    one-line description `add` and `init` write above a variable goes with it;
    group headers and longer comment blocks stay.
  - Safe by default: the resolved file is printed with where its name came
    from; it asks first (`--yes` skips, and no terminal means exit 2, never a
    guess); `--dry-run` writes nothing; each env file is kept as `.bak` first
    (`--no-backup` needs `--yes` and is refused for a file git tracks). Every
    file is planned and checked before any is written, a file that changed
    while the command ran is not overwritten, and a failure part-way puts back
    the files already changed and names them.
  - A glob (`'TEST_*'`) that matches every variable in a file needs `--yes`.
    An argument that is an existing file name is refused, as a shell-expanded
    glob.
  - No value is printed in any mode, including `--json` (needs `--yes` or
    `--dry-run`). Exit codes: 0 removed; 2 could not run, including a name that
    is not there (`--ignore-missing` makes that 0); 4 you answered no.
  - A run ends by saying that removal is not rotation: the value is still in
    git history, older vault versions and the `.bak` copy.

### Changed
- `sync`'s "sync only adds" hint names `evnx remove NAME --template` instead
  of "by hand", and `add`'s next steps mention `evnx remove`.
- `toml_edit` is now always compiled in, not only with the `cloud` feature:
  `remove --contract` needs it. No crate is added to any build: `toml` already
  depends on it.
- **Scanner internals (C1, RM-45), no change in output.** The detection
  engine has one entry point, `core::secretscan::engine::scan_text`; the
  built-in rules and heuristics moved from `utils::patterns` (deleted) to
  `core::secretscan::rules` and `heuristic`, leaving one `Confidence` type;
  file decoding moved from `scan/runner.rs` to `scan/walk.rs`. Every scan
  golden and the behaviour lock are unchanged. For anyone using evnx as a
  library: `evnx::utils::patterns` is gone.
- The direct `blake3` dependency is gone: the push hash is
  `evnx_crypto::blob_hash`, the same function `vault rekey` uses (Q1).

### Fixed
- **`evnx cloud audit` says who was removed** (RM-57, I-308). A revoke is logged
  as a rekey; its DETAIL now reads `removed ex@acme.dev; re-wrapped for 2
  members` when the server resolves the member (evnx-server V0), and names the
  member's id when it does not. The reads a rekey makes to re-encrypt each
  version show as `read for rekey` instead of looking like someone pulling
  every version by hand (the CLI sends `purpose=rekey`; the server records it
  for an admin or the owner only). The WHO column grows to its longest address (up to 40
  characters, then `…`) instead of a fixed 26.
- ⛔ **`evnx scan` no longer hangs on a project with many gitignored files.**
  To learn which walked files git ignores, scan wrote every path to
  `git check-ignore` before reading any answer. Once the ignored paths filled
  git's output pipe (about 64 KiB, a few thousand files: a `.next/` build, a
  `.venv`, coverage output), git stopped reading and both processes waited
  forever, with only the header printed and no error. The paths are now
  written from a separate thread while the answers are read. A Next.js
  project that hung indefinitely now finishes in about 35 s.
- ⚠️ **`restore --output -` and `backup --output -` are refused** (Q1). `-`
  means stdout in `template` and `cloud pull`; here it wrote a file named `-`,
  and `restore` then suggested `evnx validate --env -`, which reads stdin. Both
  now stop with exit 2 before anything is read or asked, until stdout output
  is built. A file literally named `-` is still `./-`.
- **`cloud pull` checks the blob against the server's hash** (Q1). The server
  sends the hash it stored at push; a blob that does not match it is refused
  as damaged ("the server's blob does not match its own hash"), before the
  password is asked for. It used to reach decryption and fail as a wrong
  password or tampering. `cloud run`, `cloud export` and `cloud diff` share
  the check.
- **`init --from-source` reads the template with the parser** (Q1). It split
  lines on `=`, so `export KEY=` was a name "export KEY" and each line inside a
  multiline value was a name, showing up as phantom "missing" and "unused"
  variables.

## [0.12.0] - 2026-11-01

**Why 0.12.0 and not 0.11.1:** new commands (`evnx parse`, `update --list`),
and output that scripts read changes: `doctor`'s syntax messages,
`validate --format json`'s `"location"`, and `cloud pull` exiting 4 when
declined. In `0.x` either one is a minor bump.

⚠️ **`doctor`'s syntax messages are the parser's** (B1). `doctor` checked
syntax with its own pattern, which passed files `validate` fails on
(`P="a"junk`, an undefined `${NOPE}`); it now reports exactly what the parser
refuses, so the two agree. The wording changes —
`Line 2: invalid syntax '!!bad'` is now
`Line 2: Invalid format: missing '=' separator` — and the line's text is no
longer printed, since a line without `=` is sometimes a pasted secret.
*Migrate:* anything matching `invalid syntax` or `the quote is never closed`
in `doctor`'s output should match `.env: Line N:` instead.

### Added
- **`evnx update --list`: every copy of evnx on this machine** (B5, RM-42).
  An older copy earlier on `PATH` runs instead of a new install, silently; it
  happened on the maintainer's own machines. `--list` walks `PATH` in order,
  then the folders installers use (cargo, npm, pipx, Homebrew, `~/.local/bin`),
  counts a symlink and its target once, marks the copy that runs, and gives each
  copy's version and the command that removes it. It recommends keeping the
  newest, and says when the copy that runs is older. Versions come from what the
  installer left (Homebrew's Cellar, pip's dist-info, npm's `package.json`, the
  install script's receipt); a copy with none is run with `--version`, killed
  after two seconds, and the output says so (D7). No network; exit 0 however
  many copies (D8). `--json` gives `count` and `copies`.
- **Plain `update` and `--check` mention other copies** in one line, and
  `update --check --json` gains `other_copies`. Plain `update` also says how
  old this build's source is, from the commit date compiled in by `build.rs`
  (`SOURCE_DATE_EPOCH` wins, for reproducible builds).
- **The install script leaves a receipt**, `install-receipt.json` beside evnx's
  settings, naming the file it wrote and its version. `update` reads it before
  guessing a channel from the path.
- **npm and Homebrew warn about a shadowing copy.** A global npm install warns
  when another `evnx` comes first on `PATH`; Homebrew's caveats say how to check.
- **`EVNX_MASTER_PASSWORD` unlocks vaults without a prompt** (B4, D4), for a
  machine with no terminal that cannot use an API token. Every use prints a
  warning to stderr (never the value). It is a variable of its own:
  `EVNX_PASSWORD`, which opens backup files, never unlocks a vault, so one
  leaked variable cannot open both. `--password-stdin` still takes precedence,
  and changing or undoing a master password always asks. In CI, prefer
  `EVNX_TOKEN`.
- **`template` reads a template once, left to right** (B3, RM-39). A value
  is never read again as a template: with `A={{B|upper}}` and `B=bee`,
  `{{A|json}}` rendered `"BEE"` in one key order and the literal text in the
  other; it is now `"{{B|upper}}"` in every order (I-133). 2,000 keys over
  3,000 lines took 4.2 s; it is now a single pass (I-143).
  - **Filters chain left to right**: `{{PORT|default:8080|int}}`,
    `{{NAME|upper|json}}`. Chains were an error. Each `default:` uses its own
    text (I-134).
  - **A backslash makes a reference literal**: `\${NAME}`, `\{{NAME}}` and
    `\$NAME` render without the backslash, and `\\` before a reference is one
    backslash (DEC-T5). Every other backslash is text, so `"C:\\dir"` and
    `\n` in a JSON or YAML template stay as written. ⚠️ `\$NAME` rendered
    `\value`; it now renders `$NAME`.
  - **New filters `|yaml`, `|toml`, `|sh`**: a double-quoted YAML scalar, a
    TOML basic string, and one single-quoted shell word (DEC-T10).
  - **`${NAME:-x}` and the other shell expansions** are still written through
    as they are, now with a warning naming the line, instead of silently
    (I-136).
- **`validate` and `doctor` warn about a carriage return inside a value** (B2).
  A `\r` that ends no CRLF line — a classic Mac line ending, or a paste — is
  kept in the value by evnx and Docker Compose, while python-dotenv and Node
  dotenv end the line there and read what follows as another variable. The
  reading is unchanged. New issue type `lone_carriage_return` (a warning; JSON
  output gains it, nothing is removed).

- **`validate` and `doctor` report a NUL byte in a value as an error** (B2).
  The file parses, but no process can receive the value: `exec` refuses it, and
  Docker Compose's container fails with `contains nul byte`. So the exit code
  changes only for a file that already fails wherever it is loaded. New issue
  type `nul_byte`.

- **`validate` and `doctor` warn about a value Docker Compose reads differently
  because of the order of the file** (B2). Compose and python-dotenv expand
  `${VAR}` top to bottom, against what is assigned above the reference; evnx
  expands against each key's last value. So `B=1` / `A=${B}` / `B=2` is `A=1`
  there and `A=2` here, silently. The warning names the variable and the line
  it is assigned on below. New issue type `expansion_order`. ⚠️ **evnx's value
  is unchanged in this release, and changes in 0.13.0**, when evnx expands top
  to bottom as well.

- **`evnx parse`: what evnx reads from a `.env`** (B2, RM-36, RM-88). One row
  per entry: line, key, and whether the value is empty, a placeholder or a
  secret, **never the value**. Every problem in the file is listed, and the
  exit code is 1 when there is one. `--env -` reads stdin. `--format json`
  (`schema_version: 1`) is what `validate --input-format json` reads back.
  `--values` adds the values, and refuses a terminal unless `--yes`, where they
  would stay in the scrollback.
- **`validate --env -` reads stdin, and `--input-format json` reads JSON**
  (B2). JSON is a flat `{"KEY": "value"}` object or what
  `evnx parse --format json --values` prints; the format is never guessed,
  since `.env` text may start with `{`. A finding on input with no lines
  reads `<stdin>:—`. `--fix` refuses both, since there is no file to rewrite,
  and an empty pipe is an error rather than a pass.
- **`validate` warns about `$$` in a project Docker Compose reads** (B2).
  Compose reads `$$` as one `$`, unquoted and in double quotes; evnx keeps both
  dollars, as python-dotenv and Node dotenv do. A random password holding `$$`
  is far more common than a `$$` meant as one dollar, so evnx's value does not
  change: the `reader_mismatch` warning now covers it, and suggests single
  quotes, which Compose reads as written. Measured into `dialects.json`, whose
  script now reads Compose's real value: `docker compose config` prints each
  `$` as `$$`.

### Changed
- ⚠️ **One way to name a file: `./.env`** (B4, RM-32). `diff`, `validate` and
  `restore` printed `.env` while `scan` and `cloud pull` printed `./.env` for
  the same file; all five now say `./.env`, on Windows too (except `cloud
  pull`, which keeps `.\.env` there). The `./` also keeps a name starting with
  `-` from reading as a flag when copied into a shell.
  **`validate --format json` reports `"location": "./.env"`**, so a
  script matching `".env"` needs updating. GitHub annotations keep
  `file=.env`, and `diff --format patch` keeps `a/.env`, because programs read
  those as repository paths. `doctor` is unchanged: it names files relative to
  the project it checks, not the current folder.
- **`cloud pull` and `restore` ask the same question the same way** (B4,
  RM-34). One prompt, "Overwrite ./.env? (the current file is kept as a .bak
  copy)"; declining prints "Cancelled; ./.env was not changed." and **exits 4
  in both** (`cloud pull` exited 0, so a script could not tell that nothing was
  written). `cloud pull` takes `--yes`/`-y`, with `--force` kept as an alias;
  `restore` already took both.
- **Library: `Issue.severity` is a `Severity` enum and `Issue.issue_type` an
  `IssueType`** (B2), not strings. `validate --format json` is byte-identical;
  only Rust code using `evnx` as a library sees the change.
- **A refused key says why** (B2). `my.key`, `my-key` and `1FOO` are still
  refused, since a shell cannot hold them, and the message now says so and
  that Docker Compose and python-dotenv accept them (measured). Other names
  state the rule, and strict mode says it requires uppercase. Accepting these
  keys is planned for 0.13.0.
- **`validate` lists every problem in a file that does not parse** (B1). It
  named only the first, so a file with three problems took three runs. It
  still exits 2; a file with one problem prints exactly what it did before.

### For contributors (B6, RM-38, RM-44)
- **A classifier corpus**, `tests/fixtures/classify-corpus.tsv`: 152
  `name=value` pairs with the verdict each shared question gives (holds a
  secret, placeholder at the Strict and Lenient levels, masked text).
  `tests/classify_corpus.rs` reports every row that disagrees, not the first;
  `UPDATE_CORPUS=1` refills it for review. It found one inconsistency, pinned as
  `known_strict_placeholders_lenient_does_not_share`: RFC 2606 documentation
  hosts (`https://api.example.com/v1`) are placeholders to `validate` but not to
  `scan` and `diff`.
- **`scripts/run-doc-examples.py <evnx> <evnx-web>`** runs every `evnx …` line
  in the guides against a seeded project, offline, and sorts each into ran,
  needs-context, error or skipped. Not in CI yet. First run: 577 examples, 197
  ran, 7 errors (one is a stale `convert --to k8s-secret`).
- **Cloud tests against a real server.** `tests/e2e_cloud.rs` drives the CLI
  through register, verify, login, vault create, push, a byte-identical pull,
  share, revoke and a refused pull, on a real evnx-server; it is skipped unless
  `EVNX_E2E_SERVER` is set. Its first check is I-313: a second share sent
  straight to the API is a 409 and changes nothing. Verified both ways: it
  passes on the server production runs (`d2663fa`) and fails on one from before
  the fix (`8ffdf10`, which answers 201). `.github/workflows/cloud-e2e.yml`
  runs it nightly against that image, never on pull requests.

### Fixed
- **`validate` on stdin or JSON no longer offers `--fix`.** Findings said
  "fixable with --fix" and the next steps "Run with --fix", for input `--fix`
  refuses; `auto_fixable` is now `false` there in `--format json` too. A missing
  variable's suggestion said "Add DEBUG=<value> to <stdin>"; it now says
  "Add DEBUG=<value>".
- **`restore` names every path the same way.** One run said "Kept the previous
  ./.env as .env.bak" and then "Restored 5 variable(s) to .env"; the kept copy,
  the restored file, the fallback warning and the next-step commands now all
  read `./.env` (RM-32).
- **`parse --format json` reports `"file": "./.env"`**, as `validate` reports
  `"location": "./.env"` for the same file. `<stdin>` is unchanged.
- ⚠️ **A key that starts with `export` keeps its whole name** (B2). `export`
  was stripped as a bare prefix, so `exporter=1` was read as `er=1` and
  `exports_dir` as `s_dir`, with no warning. It is now a keyword only when
  whitespace follows it, as in Docker Compose and python-dotenv. **This changes
  a reading:** a file with such a key now gives it its full name, which is what
  every other reader gave it. Only lowercase names were affected.
- **`export =v` and a bare `export` say `` `export` is followed by no key ``**
  (B2), instead of `Invalid key: ''` and "missing '=' separator".
- **Text after a closing quote is counted, not quoted, in the error** (B2).
  `A="value" rest` was refused with the stray text in the message, and that
  text is often the rest of a secret, printed to a terminal or a CI log. The
  message now says how many characters follow the quote.
- **`${VAR:-default}` and its siblings are read as Docker Compose reads them**
  (B2). `:-`, `-`, `:+`, `+`, `:?` and `?` were all refused as an undefined
  variable named `VAR:-default`. A default is itself expanded (`${A:-$B}`), and
  `${VAR:?message}` refuses the file with your message, as Compose does. Single
  quotes still keep the text as written. One difference remains: a `${...}`
  inside a default (`${A:-${B}}`) is still an error in evnx.
- **A `.env` that starts with a UTF-8 byte-order mark is read** (B2). Some
  Windows editors save one. evnx read it into the first key's name and refused
  the file with `Invalid key '\u{feff}K'`, a fault no one could see. It is now skipped,
  as Docker Compose, Node dotenv and `docker run` skip it. `validate` warns
  where python-dotenv is a reader, since python-dotenv keeps the mark in the
  key and leaves the variable unset. `--fix` keeps the mark.
- **A line inside a multiline value is no longer read as an assignment** (B1).
  Ten readers in six commands read a `.env` line by line beside the parser,
  and each misread the inside of a quoted value. Now one reading serves them
  all. On 0.11.0, with `X=…` or `A=x` on a line inside another key's value:
  - `validate --fix` wrote a missing variable *inside* another key's value,
    corrupting it and leaving the variable missing, and a fixed multiline value
    kept its old continuation lines;
  - `diff --format patch` replaced that inner line instead of the real one;
  - `validate` reported it as a duplicate key, pointed a GitHub annotation at
    it, and warned that another reader would read it differently;
  - `restore --inspect` on a backup that does not parse listed a base64 line
    ending in `=` as a variable name: part of a key body, under "values never
    shown";
  - `add`, on a `.env` with a syntax error elsewhere, took it as a variable
    already set and did not add it;
  - `scan`, on a `.env` with a syntax error elsewhere, named the key on the
    inner line instead of the variable holding the secret.
- **`doctor` and `validate` name three or more readers in one list.** They
  printed "read by evnx and python-dotenv and Node dotenv"; now
  "read by evnx, python-dotenv and Node dotenv".

## [0.11.0] - 2026-10-29

⚠️ **Breaking changes, and how to migrate:**
- **`template`: an unresolved placeholder is an error** (RM-14, DEC-T2, I-142).
  `{{X}}` with no value used to be written through literally, exit 0; now the
  run exits 2, writes nothing, and lists every name. *Migrate:* add
  `--allow-unresolved` where the pass-through was intended. `--strict` is now
  the default; it is still accepted, with a notice, and is removed in 1.0.
- **`spec`: a regex format is written `regex:<pattern>`** (RM-15, DEC-SP6,
  I-188). A name that is not a format used to be compiled as a regex, so a typo
  (`urll`) failed every value; it is now an error when the contract is read,
  with "did you mean". *Migrate:* prefix bare patterns:
  `format = "^sk_"` → `format = "regex:^sk_"`.
- **`diff --format json`: `values_redacted` is gone; `schema_version` is 2**
  (RM-16). *Migrate:* read `value_state` (`withheld`, `masked`, `shown`);
  `value_state == "masked"` is the old `values_redacted == true`.
- **`diff --format patch` is a unified diff** (RM-40, I-072). It used to print
  `# Add these to .env:` / `+ KEY=<withheld>` sections, which `patch` rejected;
  it now prints a diff `patch -p1` applies, and a patch that would carry real
  values (`--values`, `--against`, `--reverse`) needs `--show-values`, else
  exit 2. `diff --interactive` now writes the chosen changes (keeping
  `.env.bak`). *Migrate:* anything parsing the old sections should apply the
  patch instead, or read `--format json`.
- **`restore` writes back to the file the backup was made from** (RM-18, I-029).
  A backup of `.env.staging` used to restore over `.env`; without `--output` it
  now restores to `.env.staging`, in the current folder. A recorded name that is
  not `.env` or `.env.<name>` still restores to `.env`. *Migrate:* pass
  `--output .env` to keep the old destination.
- **`update --check --json`: new `channel` values** (RM-19, DEC-UP1).
  `script-or-pip` is gone: a shared bin folder with no pip record is now
  `script`, with its `command` filled in instead of `null`. New: `pipx`, and
  `pip-externally-managed` (pip under a Python that refuses pip, whose
  `command` is `pipx install evnx`). *Migrate:* match on the new values; treat
  an unknown one as `unknown`.
- **A relative `[defaults] example` is read from the folder holding
  `.evnx.toml`** (I-332), the way `.gitignore` and `docker-compose.yml` read
  their paths. A root `.evnx.toml` naming `deploy/compose/.env.example` used to
  send a command run inside `deploy/compose` to
  `deploy/compose/deploy/compose/.env.example`. Nothing changes for a command
  run in the folder that holds the file. *Migrate:* a path written relative to
  a subfolder you run commands from should be rewritten relative to the
  `.evnx.toml`.

⚠️ **`init` and `add` honour `[defaults] env_name`.** A project whose
`.evnx.toml` sets `env_name = "production"` now has `init` and `add` write
`.env.production`, the file `validate`, `sync` and `diff` already read there,
instead of `.env`. Pass `--env-name` to choose another.

- **`doctor` checks whether an AI coding agent can read `.env`** (RM-25). For
  each agent whose configuration is already in the project:
  - **Claude Code** reads any file unless `permissions.deny` blocks it, so
    `.claude/settings.json` (or `settings.local.json`) must deny
    `Read(./.env)` and `Read(./.env.*)`. doctor prints the lines to add;
    `--fix` never rewrites that file.
  - **Cursor, Aider, Gemini CLI and Windsurf** honour `.gitignore`; `.env` is
    reported only when neither `.gitignore` nor the agent's own file
    (`.cursorignore`, `.aiderignore`, `.geminiignore`, `.codeiumignore`)
    excludes it. `--fix` adds `.env*` to that file.
  - **Copilot**'s content exclusion is an organisation setting: named as not
    checkable from the repository.

  Nothing is created for a tool the project does not use. The JSON report has
  one more check, `ai_agents`. This prevents accidental exposure only: an agent
  allowed to run shell commands can still read the file.
- **Release archives carry build provenance** (RM-26). Each `.tar.gz` and
  `.zip` has a Sigstore-signed SLSA provenance attestation tying it to the
  workflow run and commit that built it. Verify with
  `gh attestation verify <archive> -R urwithajit9/evnx`. No asset is added or
  renamed. Each archive is signed in the build job that compiled it (RM-81),
  and every release now checks its own published archives the same way
  (RM-82).
- **`install.sh` checks provenance when the GitHub CLI can** (RM-83). With a
  signed-in `gh` (2.49 or later), an archive that does not verify as built by
  evnx's release workflow from the requested tag is refused and nothing is
  installed. With no `gh`, a `gh` that is not signed in (`gh attestation verify`
  needs a login), or a release before v0.11.0, the installer prints one line
  saying the check was skipped and carries on. The checksum is still mandatory.
- **A public key is not a secret by its name** (RM-31). `VAPID_PUBLIC_KEY`,
  `STRIPE_PUBLISHABLE_KEY` and the like matched `*_KEY`, so `diff --show-values`
  and `sync` hid them and `validate` demanded a strong random value. Names
  containing `PUBLIC_KEY` or `PUBLISHABLE_KEY` are now judged on the rest of
  the name (`PUBLIC_KEY_PASSWORD` is still a secret), and a value that looks
  like a secret is still masked.
- **`cloud pull` keeps the file it replaces, and its mode** (RM-34). Replacing
  a `.env` with different contents now keeps the old one as `.env.bak` (then
  `.bak.2`, …), whether you answered yes or passed `--force`, as `restore`
  does. The kept copy is protected by `.gitignore` like the file itself. The
  write goes through the shared writer: an existing file keeps its mode, with a
  warning if others can read it (it used to be forced to 0600), and a symlink
  is written through rather than replaced.
- **Internal** (RM-35, RM-37): the deprecated, unused `utils::git` and
  `utils::string::redact` are gone, and `lazy_static` is replaced by the
  standard library's `LazyLock`, removing a dependency.
- **`template` leaves bare `$NAME` alone** (I-135, DEC-T3). `${NAME}` and
  `{{NAME}}` are references; a bare `$NAME` is substituted when the variable is
  defined and otherwise left as it is, because in nginx, shell or Makefile text
  (`$host`, `$document_root`, `$1`) it is that program's syntax. It used to be
  reported as undefined, and with unresolved references now an error (RM-14,
  above) every such template would have failed.
- **`template`: each `|default:` uses its own text** (I-134).
  `{{E|default:one}} {{E|default:two}}` with `E` empty rendered `one one`.
- **`scan` reads a plaintext `.env.backup`** (RM-84, I-293). Files named like
  an `evnx backup` (`.env.backup`, `.env.production.backup`, `.env.backup.2`)
  were skipped by name, as ciphertext, so `cp .env .env.backup` was never
  scanned: real secrets, exit 0. The content decides now, as it does for
  `doctor`: a real backup is still skipped, a plaintext copy is scanned.
- **`scan` says how it read each file** (RM-47). Name-based checks
  (`DB_PASSWORD=…` flagged by its name) run only on files named like a `.env`;
  the same line in `config.txt` gets the value patterns alone. `-v` now says so
  on each `Scanning:` line, and the JSON report has a `files` list with each
  file's `read_as`, `dotenv` or `text` (additive).
- **crates.io and PyPI publish by trusted publishing** (RM-27). A release now
  publishes to crates.io itself (`publish-crate` in `release.yml`; it was a
  manual `cargo publish`), and PyPI uploads with GitHub's OIDC token instead
  of a stored API token, adding PEP 740 attestations. No long-lived registry
  token is needed for either.
- **Internal**: a release build retries its provenance attestation once, after
  60 seconds, so a passing Sigstore timeout no longer stops the release (seen
  twice in the second fork dry run).
- **Internal** (RM-28): the release and CI workflows move to `actions/checkout`
  v7.0.1, `actions/download-artifact` v8.0.2 (a hash mismatch now fails the
  download), `actions/setup-node` v7.1.0 (its automatic cache turned off in the
  publish job), `docker/build-push-action` v7.4.0 and a newer
  `dtolnay/rust-toolchain`, all pinned by commit.
- **Cloud commands a production server can trust** (RM-85, from a paid
  user's 0.10.18 session):
  - `cloud pull` said "writing to a production vault from ./.env", which
    describes a push. It now says what a pull does, only when it would
    replace a different file: `.env exists and differs from version 3 of
    app/production (production); pulling replaces it.`
  - Server times end in `UTC` (`cloud history`, `audit`, `sessions`, …): a
    server in Seoul read `16:21` as local time.
  - `cloud link` names the folder it bound, which is the project's
    `.evnx.toml` folder and every folder below it, often not the current one.
    It said "bound this directory".
  - The binding is one aligned `vault  app/production  ([cloud] vault)` row
    under the `config` line, and the `file` line is an absolute path.
- **`[cloud] file`: a binding can name the file** (RM-86).
  `evnx cloud link app/production --file deploy/.env` records it relative to
  the `.evnx.toml`'s folder, so push and pull use the same file from every
  folder below it; they used `./.env` from wherever they ran. `--file` and
  `--env-name` still win; a path outside the project is refused.
- **`evnx cloud diff --local`** (RM-87): the local file against a version, by
  key name (`+` only in the vault, `-` only in the file, `~` value differs),
  decrypted in memory; exit 0 when identical, 1 when not. Nothing is written,
  so checking a server no longer means pulling production secrets into `/tmp`.
- **`evnx spec check`** (RM-41): the `[vars]` contract against `.env.example`
  (every declared variable in it, every name in it declared) and, when there
  is one, `.env` (every required variable present). Read-only, exit 0/1/2, a
  project without `[vars]` is skipped and says so. Shipped as the
  `evnx-spec-check` pre-commit hook.
- **`diff --format patch` is a patch** (RM-40, I-072). It is a unified diff of
  `.env` that `patch -p1` applies: the missing names are appended with the
  template's lines, keys only in `.env` are kept and named in comments. A
  patch that would carry real values (`--values`, `--against`, `--reverse`)
  needs `--show-values`; it used to print `<withheld>` lines `patch` rejected.
- **`diff --interactive` writes what you choose** (RM-40), keeping the
  previous file as `.env.bak`; batch 7 had made it say it wrote nothing.
  `--interactive --reverse` is refused: it would write `.env`'s values into
  the committed template (`evnx sync` adds names with placeholders).
- **`evnx run -- <cmd>`** (RM-43): a local `.env` into a command's
  environment block, never its arguments, as `evnx cloud run` does for a vault;
  evnx's own `EVNX_*` settings are not passed on, and variables that make a
  program load other code (`LD_PRELOAD`, `NODE_OPTIONS`, …) are refused.
- **Secrets are masked in `run` and `cloud run` output** (RM-43): values the
  classifier calls secret print as `***`, by default when output is not a
  terminal (a CI log, an agent); `--mask` and `--no-mask` decide otherwise. It
  prevents accidents, not exfiltration.
- **`validate` and `doctor` say where your `.env`'s readers disagree** (RM-04,
  phase 1). evnx's parser does not change; it reads as Docker Compose does. When
  the project uses Node `dotenv`, `validate` reports `reader_mismatch` (a
  warning, `--ignore`-able, never `--fix`ed) for lines Node reads differently:
  `KEY=   # note` and `KEY=#ff0000` (empty), `PW=a#b` (cut at `#`), and
  `${VAR}` without `dotenv-expand` (not expanded). Docker Compose and
  python-dotenv were measured to read all of these as evnx does, so they
  produce no finding. `doctor` adds one line naming the readers it detected.
  Every value comes from running the real loaders
  (`scripts/measure-dialects.py`, the weekly `dialects.yml` workflow).
- **`evnx scan -` reads stdin** (RM-48). Scan a diff, a log or a file an
  agent is about to write without putting it on disk:
  `git diff | evnx scan -`. It is read as a `.env` when it parses as one and
  as text otherwise (`-v` and the JSON `files` list say which), it can sit
  beside paths, and findings are labelled `<stdin>`. Empty stdin is an error,
  exit 2, so `cat missing-file | evnx scan -` cannot pass as clean.
- **`convert --only secrets|public`** (RM-67). Keep only the variables the
  shared classifier calls secret (by name, or by value: a provider key, a
  private key, a URL with a password), or only the rest; for example public
  values to a build system and secrets to a secret manager. Works with
  `--include` and `--exclude`.
- **Internal** (RM-46): scan's lenient placeholder check is now named
  `is_placeholder_lenient`, so it cannot be mistaken for `validate --fix`'s
  strict one, which decides whether a value is safe to overwrite.
- **`evnx update` prints a command that works for the copy that is running**
  (RM-19, UP-1 to UP-4):
  - a pipx install says `pipx upgrade evnx`; it was read as pip and told
    `pip install --upgrade evnx`, which does not upgrade it;
  - `~/.local/bin` or `/usr/local/bin` with no pip record is the install
    script's, and only its command is printed. pip used to come first, and a
    system Python that refuses pip (PEP 668) refused it;
  - a pip install under such a Python is told to move to pipx, never to pass
    `--break-system-packages`;
  - `update`, `commands` and `completions` no longer read `.evnx.toml`: a
    broken one stopped them with exit 2, and a valid one printed a `config`
    line before the completion script;
  - `--check` says "a channel can lag" only where one can: not for the install
    script, which downloads from the release `--check` reads.
- **`install.sh` reports the copy it installed, and names the one that runs**
  (RM-20). Live on `main` (and `dotenv.space/install.sh`) on merge, not with
  this release:
  - "Installed version" is the version of the file just written, not of
    whichever `evnx` is first on `PATH`; another copy ahead on `PATH` is named,
    with the command that removes it (npm, pipx, pip, Homebrew, cargo).
  - A copy that Homebrew, npm or pip owns is never replaced: the script stops
    and prints that manager's upgrade command.
  - A fresh account installs into `~/.local/bin`, created if missing, instead of
    asking for `sudo`.
  - A folder not on `PATH` ends with the `export` line and exit 0, not
    "Installation failed". Another copy on `PATH` is then named as the one
    `evnx` still runs, and never offered for removal: the first version of
    this change told the user to `rm` what could be their only working copy.
  - `EVNX_VERSION=0.10.18` pins a release; `EVNX_INSTALL_DIR=…` picks the
    folder.
- **`cloud export --to` takes `convert`'s names and collision rule** (RM-07).
  `--to gcp-secrets`, `azure-keyvault`, `heroku` and `kubernetes` wrote
  `my-project`, `my-keyvault`, `YOUR_APP_NAME` and `app-secrets`, and two names
  the format merges were both written. They now need `--project`,
  `--vault-name`, `--heroku-app` or `--name` (`--namespace` optional), refused
  before any request when missing; a collision is refused unless
  `--allow-collisions` is given. The file is what `evnx convert` prints for the
  same input and flags.
- **`sync --check --format json` sorts `missing` and `template_only` again**
  (RM-11). 0.10.12 to 0.10.18 printed them in file order, unannounced, while
  the guide said "Keys are sorted".
- **`init` names a `.env` in a subfolder** (I-331). In a monorepo, `init` at the
  root now says that `deploy/compose/.env` exists, that commands run at the
  root read the root's file, and how to set up the subfolder
  (`evnx init -p deploy/compose`). Dependency, build and hidden folders are
  skipped.
- **`init --env-name NAME` and `add … --env-name NAME`** (RM-17, MEC-2, I-027,
  I-033). `init` creates or fills `.env.NAME` from the template; `add` writes
  `.env.NAME` and the template, and no other env file. One file per run: loop
  over names for several. A name is checked as on the read side (`../x` is
  refused). The hint for a missing `.env.NAME` — "Create it with `evnx init`",
  which wrote `.env` — now says `evnx init --env-name NAME` (C-2).
- **One "did you mean" for every `--env-name`** (RM-17): an abbreviation, then
  the closest spelling, so `prodution` suggests `production`.
- 🔒 **Azure secrets never reach a command line** (RM-06, I-086). `convert --to
  azure-keyvault` and `migrate --to azure-keyvault` printed `az keyvault secret
  set --value <secret>`, visible in `ps`, shell history and `set -x` logs. Each
  secret is now written to a private temp file through a quoted heredoc and
  read with `--file … --encoding utf-8`; the file is removed afterwards.
- **`doctor` warns when `.dockerignore` lets `.env` into an image** (RM-22). With
  a `Dockerfile`, a missing `.dockerignore`, or one that does not exclude
  `.env*`, is a warning; `--fix` adds `.env*` and the template exceptions.
- **`migrate` in CI names each secret** (RM-08, I-274): with no terminal, the
  per-secret `✓`/`✗` lines were swallowed by the hidden progress bar, so a log
  said "1 failed" and named nothing. A missing token now says "Set
  `GITHUB_TOKEN`, or pass `--github-token`" (I-273); `--dry-run` says "would
  print commands for" for the destinations evnx does not upload to; menus no
  longer end in `?:`.
- **A master-password prompt with no terminal names `--password-stdin`**
  (I-330, RM-01). `cloud push`, `pull`, `run` and `export`, `vault create`,
  `share`, `revoke` and `rekey`, and `auth login`, `register`,
  `rotate-master-password` and `undo-password-change`, run in CI without the
  flag, failed with "reading the master password: IO error: not a terminal".
  They now say "no terminal to ask for the master password: pipe it with
  --password-stdin" and show the command with the flag added. Exit code
  unchanged (2).
- **`init` writes `.evnx.toml` before printing anything** (RM-03). `init
  --blueprint t3_modern --yes | head -n 1` exited 141 with `.env`,
  `.env.example` and `.gitignore` written but no `.evnx.toml`. All four are now
  written first; the lines printed, and their order, are unchanged.
- **`sync` audits real values written through `allow_actual`** (RM-05, I-284).
  They were written with no `[AUDIT]` line while the run said "placeholder
  values" and the dry-run marked them `·`. The `[AUDIT]` line now prints, the
  message says "and real values for N keys in allow_actual", and the preview
  marks them `!`.
- **`doctor` reports every detected project type** (RM-23), not the first:
  `requirements.txt` beside `package.json` gets the Python and the Node.js
  checks.
- **`validate` suggests `--fix` only when a finding shown is fixable** (RM-09).
- **Hints and messages that named the wrong thing:**
  - `org remove`, `delete` and `leave` with no terminal name the member and
    `--org <slug>`; `remove` printed a literal `<member>` (RM-02).
  - `template --output -` refused with "Nothing was written to -."; it now says
    "Nothing was printed." (RM-13).
  - `scan`: one held-back finding says "lists it" (I-290);
    `scan.max_file_size` is announced in KiB, as the skip note says it (I-291);
    `scan.disable` counts "built-in detector(s)", since the names include
    heuristics (I-292).
  - `init --dry-run -p DIR` names every file with its folder (I-333).
- **Help texts that described old behaviour** (RM-21): `auth register` (three
  public keys, ML-KEM-768 included), `auth rotate-master-password` (`evnx vault
  rekey` exists), `auth download-data` (`cloud export` has shipped), `add custom`
  (`*_PWD` is hidden too), and `validate --rotate-weak-secrets`, whose example
  rendered as one flattened line.

## [0.10.18] - 2026-10-25

The patch for `evnx org`, `vault` and `cloud` (package R-org-vault-cloud,
#223). Sharing no longer rewrites an existing member; every command proves the
master password before using it, so `vault create` no longer seals a vault
under a typo; admins can share and members can leave; every confirmation names
`--yes` when there is no terminal; `-q` works for every cloud command; `cloud
watch` reports failed polls and skips your own pushes; pushing the default
`.env` into a production vault asks first; and the README covers all of
`vault`, `cloud` and `org`, checked against the CLI.

⚠️ **Scripts:**
- `cloud push` of the default `.env` into a production vault with no terminal
  now exits 2 unless `--yes` (or `--file`/`--env-name`).
- Under `-q`, cloud commands print far less: a script that read a status line
  ("✓ pushed …") from stdout under `-q` gets nothing.
- `vault create` with upper case exits 2 before the password prompt.
- `cloud history`'s `PUSHED BY` holds emails, and its width follows them.
- `cloud pull` into a git repository may print a `.gitignore` question or
  warning; `--no-gitignore` skips it.

ⓘ **Shipped separately, on evnx-server** (`d2663fa`, live since
2026-10-25): sharing with someone already in a vault is a 409 and writes
nothing — for every client, older CLIs and the app included — and a refused
vault name says "lower-case letters, digits and hyphens" once. This release
behaves the same against the server before and after it.

🔒 **Security:** `tokio` 1.49.0 → 1.53.3 (RUSTSEC-2026-0386, published
2026-10-13, informational "unsound": `AsyncFd::new` and related constructors
violate I/O safety, which can lead to a use-after-free). evnx never calls
`AsyncFd`; tokio is there for `reqwest`'s HTTP client. 1.53.3 needs `mio` 1.2,
`socket2` 0.6.3 and, through `mio`, `libc` 0.2.183, so those move too.

🔒 Sharing with someone already in a vault rewrote their role and key —
the owner's too, so an admin could demote the owner and then remove them
(I-313). Fixed on the server (above); this release also refuses it before the
password.

- **A role is read the same way by `vault` and `org`** (A-303, DEC-VL10).
  `vault share`, `vault role`, `org invite` and `org role` had three copies of
  the rule: `org` did not trim spaces, `vault share --role owner` was refused
  without saying why, and each worded the refusal its own way. One parser now:
  spaces trimmed, any case, `owner` refused with the reason ("A vault has one
  owner, set once by whoever created it." / the organisation's), anything else
  as "role must be one of: … Got `x`.". Only the refusals' wording changed;
  every role accepted before is accepted now.
- **`evnx vault members <id>` works with a vault-scoped API token** (I-309,
  A-301). It listed every vault before asking for the members, and such a token
  is refused the list by design, so it failed with a bare "Insufficient
  permissions". An id now needs no lookup, as in `cloud pull`; by name, the
  token is told to pass the id. A vault named by id is shown by its id in the
  header, with a token or a login. The vault commands now find a vault one way
  (`list_and_pick`), where six of them had their own copy.
- 🔒 **`evnx vault share` no longer rewrites an existing member** (I-313,
  I-314). Sharing with someone already in the vault replaced their role and
  their key and printed "shared": with your own address an owner became a
  developer and could no longer delete the vault, and an admin could demote the
  owner on the way to removing them. `share` now reads the member list first,
  before the key lookup and the password: yourself and the owner are refused;
  someone at another role is pointed at `evnx vault role` with the arguments
  that would do it; someone already at the role asked for gets "already … —
  nothing changed." and exit 0, as `vault role` does. evnx-server refuses the
  same requests with a 409 since SV-3, for older CLIs and the app.
- **The master password is checked before it is used** (I-316, A-302). Every
  command that asks for it (`vault create`, `share`, `revoke`, `rekey`,
  `cloud push`, `pull`, `run`, `export`) derived a key from whatever was typed
  and found out later, at a vault key, saying the password was "probably
  wrong". `vault create` opens no vault key, so it sealed a new vault under the
  typo: created, counted against the plan, never openable with the real
  password. Now the password opens your account's sealed keypair first, and a
  wrong one is refused right after the prompt with the sentence
  `rotate-master-password` already used ("that master password did not open
  your keypair … Nothing has been changed."). A vault whose own copy still will
  not open with a proven password was created with a typo; the message says so
  and how to get out of it. Opening a vault shared with you no longer fetches
  and opens your keypair a second time.

  ⚠️ **If you created a vault with a mistyped password and pushed to it with
  that same typo**, this release refuses the typo at the check. evnx 0.10.17
  still opens it with the typo: export its versions with 0.10.17, then delete
  the vault and create it again.
- **Admins can share from the CLI** (I-311, DEC-VL5). An admin holds a copy
  shared to them, and `vault share` refused it ("re-sharing is not supported")
  after the password, though the server allows admins to share. It is opened
  with your keypair, as `vault rekey` already did. A developer or viewer is told
  that sharing needs admin or owner, and an admin asking for `--role admin` that
  only the owner can make an admin — both before the password.
- **`evnx vault leave <vault>`** (I-312, I-318, DEC-VL6). A member could not
  leave a vault from the CLI, though the server allows it; `vault revoke --user
  <yourself>` said "ask an admin to remove you" — to the owner too. `leave`
  confirms (`-y` without a terminal), deletes your membership and says the key
  was not rotated. The owner cannot leave; revoking yourself points at `leave`,
  or tells the owner why not.
- **Revoking the owner is refused before any work** (I-317). An admin revoking
  the owner re-encrypted every version and only then heard the server refuse,
  leaving the staged blobs in storage.
- **A vault name is lower-case letters, digits and hyphens, checked before the
  password** (I-315, DEC-VL8). Upper case passed the CLI and came back from the
  server as "name: name: only alphanumeric and hyphens". The refusal suggests
  the lower-case name.
- **`--version` is 1 or more** for `cloud pull`, `run` and `delete-version`, and
  a version that does not exist is named, with `evnx cloud history` to look
  (I-303, DEC-CL11). `--version 0` went to the server and came back as a raw API
  path.
- **`cloud history` names who pushed by email** (I-319); it showed an
  8-character id for everyone but you. Someone who has left keeps the short id.
- **The push hints name the vault** (I-320). `vault create`, `history`, `diff`,
  `pull`, `run` and `export` said "Push one with `evnx cloud push`", which fails
  where no directory is bound; they say `evnx cloud push --vault <vault>`. By
  name, a vault-scoped token is told to pass the vault's id without naming
  `--vault`, which `vault members` does not take.
- **Every cloud confirmation names `--yes` when there is no terminal** (I-218).
  `vault delete`, `revoke` and `rekey`, `cloud delete-version`, `auth sessions
  revoke` and `revoke-others`, `auth token revoke` and
  `rotate-master-password` failed with "IO error: not a terminal: not a
  terminal"; `cloud pull` over a different file names `--force`. Nothing was or
  is sent before the answer.
- **`-q` for every cloud command** (I-225, DEC-CL3, A-44). It reached only the
  config banner and `cloud status`/`unlink`. Now `auth`, `org`, `vault`,
  `cloud`, `auth token`, `sessions`, `devices`, `totp` and
  `rotate-master-password` print nothing on success under `-q`; tables, a new
  token (alone on stdout), recovery codes, warnings and errors still print. A
  `crate::say!` macro is the shared output handle.
- **`cloud watch` reports failed polls and skips your own pushes** (I-229,
  DEC-CL5). Failures showed only with `-v`, so an expired login looked like a
  quiet vault. From the third failed poll in a row it says so on stderr, after
  ten it stops with exit 2, and it says when polling works again. Your own
  pushes are skipped unless `--include-mine`.
- **`cloud pull` keeps the file it writes out of git** (owner, 2026-10-17): the
  `.gitignore` step `template`, `convert` and `restore` use, with `--gitignore`
  and `--no-gitignore`. `--file -` writes no file and checks nothing.
- **Pushing the default `.env` into a production vault asks first** (I-234,
  DEC-CL9). A forgotten `--file` pushed development secrets into production with
  only a warning. On a terminal it asks; without one it is refused unless
  `--yes` (`-y`, new on `push`). A file named with `--file` or `--env-name` is
  not asked about. By id, a signed-in session looks the environment up for the
  question; a vault-scoped token cannot and is not asked.
- **README: the whole of `vault`, `cloud` and `org`** (D-155 … D-158, D-301,
  D-302, DEC-VL9): the role table, `rekey`, `--no-rekey`, `leave`,
  `delete-version`, `unlink`, every `org` command, which file push and pull use,
  what works by id with a vault-scoped token, and `cloud export --output` (it
  said `--out`). A test checks the commands against the CLI both ways.
- `org` subcommands' `--org <slug>` have help text (DEC-SF12).

## [0.10.17] - 2026-10-23

The patch for `evnx auth` (package R-auth, #221). `evnx auth status` says why a
paid organisation is not raising your plan; vault commands work right after the
verification link is opened, without signing in again; a refused API token is
reported as one, not as an expired session; the `login` and `totp` help point
CI at API tokens; the README covers all of `evnx auth`; and an error code this
build does not know keeps the server's sentence.

⚠️ **Scripts that read `evnx auth` output:** with a refused `EVNX_TOKEN`,
`evnx auth status` prints `status  API token refused` where it printed
`status  session expired`, and other commands print "the API token in
EVNX_TOKEN was refused …" where they printed "your session has expired …".
Exit codes are unchanged.

ⓘ **Shipped separately, on evnx-server:** a 429 carries the real time left and
a `Retry-After` header; malformed requests, unknown routes and wrong methods
answer with `{error, code}`; plan limits add `"reason": "PLAN_LIMIT"`; login
starts are limited to 30 per 15 minutes per address (wrong passwords still lock
it after 5). This release behaves the same against the server before and after.

🔒 **Security:** `ctutils` 0.4.2 → 0.4.5 (RUSTSEC-2026-0385, published
2026-10-23: non-constant-time mask generation and `u128` comparisons). It sits
under `ml-kem`, the post-quantum half of the key wrap `evnx vault share` uses,
so the fix is a timing side channel in work done on your own machine. No
change to what is encrypted or how; nothing to rotate.

⚠️ **Building from source now needs Rust 1.87** (`rust-version` was 1.85).
Every fixed `ctutils` release requires it. Only `cargo install evnx` on an older
toolchain is affected; the npm, Homebrew, Scoop, winget, PyPI and GitHub
Release binaries are built on stable as before.

- **`evnx auth status` says why a paid organisation is not raising your plan**
  (I-321). The server applies the plan of the organisation you hold a seat in,
  else your own, and paying for seats hands none out: an organisation's owner
  is created without one. A customer whose organisation pays for Team saw
  `plan (free)` and nothing else, which reads like a failed payment. Under the
  plan block, `status` now names each organisation on a higher plan where you
  hold no seat, and the next step: `evnx org assign <you> --org <slug>` for an
  owner or admin with a seat free; release one or raise the count when every
  seat is taken; who to ask, for a member; and that your one seat is elsewhere,
  with the `evnx org release` that frees it. `-q` leaves it out, and if
  `GET /orgs` fails the block is left out rather than failing `status`.
  app.evnx.dev shows the same notice.
- **No second sign-in after verifying your email** (I-301, DEC-AU301). The
  session's access token carries `email_verified` from when it was issued, so
  for up to 15 minutes after the link was opened every vault command said
  "your email address is not verified yet" while `evnx auth status` said
  `verified  yes`. When the server answers EMAIL_NOT_VERIFIED to a signed-in
  session, the CLI now refreshes the session once and retries the request; the
  refreshed token is issued from the database. Still unverified after that,
  the message is as before. API tokens have no refresh and are unchanged.
- **A refused API token says so** (I-302, DEC-AU302; the auth I-302 in the
  review's `issues.csv` — #219 reused the number for `init`). A revoked,
  expired or mistyped `EVNX_TOKEN` was reported as "your session has expired.
  Run `evnx auth login`", the wrong cause and a fix a CI job cannot run. It now
  reads "the API token in EVNX_TOKEN was refused", with `evnx auth token
  create` as the fix, and `evnx auth status` shows `status  API token refused`
  instead of `session expired`. The exit code is unchanged (2; `status` 0). An
  expired login still says to run `evnx auth login`.
- **`evnx auth login --help` and `evnx auth totp --help` say CI uses API
  tokens** (DEC-AU11). A second factor cannot be scripted, by design, and a
  pipeline wired to `login` found out only when it stopped for a code. Both
  now point unattended jobs at `evnx auth token create` and `EVNX_TOKEN`. Help
  text only; the one-line summaries in `evnx auth --help` are unchanged.
- **README: the whole of `evnx auth`, and where it keeps your login** (D-148,
  D-150, DEC-AU9). The README named 3 of the 19 auth commands and gave
  `~/.config/evnx/config.toml` as the only config path, which is right on Linux
  alone. A new "Your account" section lists all 19, the folder on Linux, macOS
  and Windows, `EVNX_CONFIG_DIR`, `config.toml` and `credentials.json` (mode
  0600), and the three environment variables. A test checks the table against
  the CLI in both directions, so a command added or renamed later fails it.
- **An error code this build does not know keeps the server's sentence**
  (I-306). It printed "unexpected response from …: HTTP 403" and dropped the
  sentence that said what was wrong — which is why the server could not give
  plan limits a code of their own without breaking every installed CLI. A
  refusal with an unrecognised code and a sentence now prints the sentence;
  one with no sentence (a proxy's error page) still names the status. The
  server marks plan limits with `"reason": "PLAN_LIMIT"` beside `code:
  FORBIDDEN` (evnx-server, SV-4), which every version of the CLI reads as
  before.

## [0.10.16] - 2026-10-22

The patch for `evnx init` (package R-init: #217, #218, #219). init now keeps
the `.evnx.toml` contract, writes into the template the project already uses,
catches an existing `.env` up, sets up a fresh clone under `--yes`, says which
env files it leaves alone, and has `--dry-run` and `--json`. Also: what
`--from-source` finds, browser names for the framework the stack uses,
`compose.yaml`, the target folder's own `.evnx.toml`, when init may ask, and
five new components.

⚠️ **Scripts and CI jobs that run `evnx init`:**

- **init writes `.evnx.toml`** (I-242, DQ-17, DQ-18, DQ-26, DQ-27). With none
  at or above the target, one is created in the target folder (below the
  repository root too, so a package's variables are not required of its
  siblings), with a `[vars]` entry for each variable — the entries
  `spec init --with` writes — and an empty `[vars]` for a blank init. A config
  that has `[vars]` gets the new names recorded, as `evnx add` records them; one
  without gets `[vars]` entries appended, its other sections kept byte for
  byte. Commit it with the template. Every evnx command in that folder then
  prints its `config .evnx.toml` line, `validate` checks against the contract,
  and `spec init` refuses the file (it has `[vars]`): use `spec init --merge`.
- **`init --yes` on a fresh clone succeeds** (DQ-31). With the template there
  and no stack named, it keeps the template, creates `.env` from it (0600) and
  exits 0; it exited 2 ("refusing to overwrite"). With `.env` there too it says
  "already set up". `--with` or `--blueprint` over an existing template still
  exits 2 unless `--force`.
- **The project's template** (I-295, DQ-28): `[defaults] example` in
  `.evnx.toml`, else `.env.example`, `.env.sample` or `.env.template`, else a new
  `.env.example` — the rule doctor follows. Beside a `.env.sample`, init wrote a
  second template, `.env.example`; now `--with x --yes` refuses over
  `.env.sample` like over `.env.example`, and `--force` replaces it. `add`
  appends to it too.
- **An existing `.env` catches up** (I-297, DQ-29): the names the new template
  has and `.env` lacks are appended below its values, with placeholders, through
  add's writer; a name `.env` has is never touched. It kept 2 names beside a
  10-variable template, while "Next steps" told the user to replace placeholders.
- **`CI` set means no questions** (DQ-30). With `CI` set (GitHub Actions,
  GitLab CI and most others set `CI=true`), init refuses its menu and its
  confirmations the way it does without a terminal: exit 2, naming the flags.
  Runs that pass `--yes`, `--with`, `--blueprint` or `--detect` are unchanged;
  `CI=false` and `CI=0` are not CI. A terminal on stdin with stderr redirected
  (`evnx init 2>log`) is refused the same way: it failed with `IO error: not a
  terminal: not a terminal` (I-299).
- **The target folder's `.evnx.toml` is read** (I-298). With `-p <dir>`, a
  malformed `.evnx.toml` or a bare `evnx.toml` there stops init before anything
  is written (exit 2), as it already did in the working folder. When the
  target's config is another file than the working folder's, its `config` line
  and its warnings are printed too.
- **`NEXT_PUBLIC_*` names only on Next.js** (I-002b, DQ-23). Clerk's
  `NEXT_PUBLIC_CLERK_PUBLISHABLE_KEY` and Vercel's `NEXT_PUBLIC_VERCEL_ENV` are
  written only when the stack has Next.js. Another browser framework gets
  Clerk's key under its own prefix (`VITE_CLERK_PUBLISHABLE_KEY`, …), as before;
  a server stack gets neither. The same for `--detect`, `add service` and
  `add blueprint`: the `content_marketing` blueprint (Nuxt) has one variable
  fewer. A name already in your files is not removed.

### init

- **`--dry-run` and `--json`** (IN-16, DQ-21). `--dry-run` lists what the run
  would write — the template, `.env`, `.gitignore`, `.evnx.toml` and the notices
  — and writes nothing; it asks no confirmation (a menu is still shown when
  nothing was named), and refuses over an existing template as `--yes` does.
  `--json` prints the result, or with `--dry-run` the plan, as one document with
  `add --json`'s fields (`template`, `gitignore`, `contract`, `notices` are new
  in both); like add's, it needs `--yes` or `--dry-run`.
- **The env files init does not write are named** (I-296, DQ-32): `not changed:
  .env.production, .env.staging — check one with: evnx validate --env-name
  production`; `.env.local` is said to be read before `.env` by Next.js and
  Vite; a `[defaults] env_name` pointing at another file is a warning.
  `--env-name` for init is planned for 0.11.0.
- **`.envrc`** (I-174, DQ-33) stays ignored by `.env*`; when an untracked one is
  there, one line says so and how to commit it (`!.envrc`).
- **Five components** (IN-14, DQ-25): Astro (browser prefix `PUBLIC_`; `HOST`,
  `PORT` for `@astrojs/node`), Hono, Neon (`DATABASE_URL` pooled,
  `DATABASE_URL_UNPOOLED` direct), Cloudflare Turnstile (the site key is
  browser-safe and gets prefixed copies, the secret key does not; the
  descriptions name Cloudflare's test keys) and Fly.io (`FLY_API_TOKEN`).
  `--detect` reads `astro`, `hono`, `@neondatabase/serverless` and `fly.toml`.
  `--list-components` lists 56; each new entry is last in its group, so in the
  Architect services list the items after the databases move down one.
- "Next steps" says to commit the template and `.evnx.toml`.
- **A stack refused over an existing template** (I-302) now also says how to
  add its variables to the template instead, keeping what is there: `evnx add
  blueprint <id>` or `evnx add service <id>`. It named only `--force` and
  removing the file.
- **Under `CI`, the refusal gives `CI` as the reason** (I-303): `CI is set, so
  init does not ask`. At a real terminal it said "there is no terminal to show
  the menu on".
- `--from-source` with nothing new to add creates `.env` from the template when
  there is none, as its other paths do (N-06).
- **A `.env` git would still commit** gets the shared warning (E6): `'.env' is
  still not ignored: a later rule re-includes it`, or, for a tracked `.env`,
  `'.env' is tracked by git` with `git rm --cached .env`; it was told a rule
  re-included it.
- **`--from-source` finds more of what the code reads** (I-236, DQ-22):
  destructuring — `const { API_KEY, DB_URL: db, PORT = 3000 } = process.env`,
  and the same from `import.meta.env` and `Bun.env`, over several lines or with
  a TypeScript annotation; a rest element names nothing —, a member access split
  across lines (`process` ⏎ `.env.X`) and `process.env?.X`; `os.getenv("X")`
  (Python), `ENV.fetch("X")` (Ruby), `getenv("X")` (PHP), and `env!("X")`,
  `option_env!("X")` and `env::var_os("X")` (Rust). Each is reported at the line
  the name is on.
- **`--detect` reads `compose.yaml`** (I-257), the name Docker Compose prefers.
  It read `docker-compose.yml`, `docker-compose.yaml` and `compose.yml` only. The
  four names are now one list with validate's and doctor's (`core::project`).
- **An unknown blueprint gets the hint a component gets** (I-235):
  `--blueprint mern` suggests `mern_v2` (a prefix or substring, then a near
  spelling). A blueprint id given to `--with` says `t3_modern is a blueprint:
  use --blueprint t3_modern`; a component id given to `--blueprint` says
  `postgresql is a component: use --with postgresql`.
- The menu asks `How do you want to start?`, without a colon after the
  question mark.

### add

- **The project's template** (I-295, DQ-28): `add` appends to `[defaults]
  example`, or the `.env.example`, `.env.sample` or `.env.template` the folder
  has, and names it in its messages; it always wrote `.env.example`. A
  `.evnx.toml` in `--path` that does not parse stops `add` before it writes
  (it wrote, then said it could not update `[vars]`).
- **`--json`** gains `template`, `gitignore` (entries a new `.env` added),
  `contract` (`action`, `file`, `added`) and `notices`, the fields `init --json`
  prints (DQ-21).
- **A `.env` git would commit** gets the shared warning (E6): `'.env' may
  contain secrets and is not in .gitignore`, then `evnx doctor --fix`; it said
  `.env is not covered by .gitignore`.
- `add blueprint` with an unknown id prints the same "Did you mean" line as
  `init --blueprint` (I-235): the two commands share one message.
- `add service clerk`, `add service vercel` and `add blueprint` write
  `NEXT_PUBLIC_*` names only in a Next.js project (I-002b, above): `add service
  vercel` in a project without Next.js adds 3 variables, not 4.
- Its menus (`add` with no target, `add custom`'s category) no longer add a
  colon after a question: `Which framework?`, not `Which framework?:`.

### scan

- A variable the contract declares `secret = true` is not reported when its
  value is a stand-in: evnx's own `postgresql://user:password@localhost…`, a run
  of `x` after a key prefix, the placeholders the other rules already drop
  (`core::classify::is_stand_in`). With init declaring `DATABASE_URL` secret, a
  new project's `.env` was a high "Declared secret" and no longer scanned clean
  (N-20).

### Tests

- `backup_pty`'s two `t_br32` tests wait 60 s for the question restore asks
  after deriving the key: two debug-build Argon2 derivations came before it, and
  they timed out once on a macOS runner (I-300).

## [0.10.15] - 2026-10-22

The patch for `evnx doctor` (package R-doctor). Doctor now checks every env
file, plaintext copies included, and stops calling `.envrc` one. Syntax errors
and a template without `.env` are errors, and a check that cannot run is
reported by name instead of stopping the run. The template is the project's
own: `[defaults] example` in `.evnx.toml`, else `.env.example`, `.env.sample`
or `.env.template` (#215).

⚠️ **Scripts, CI jobs and hooks that run `evnx doctor`:**

- **A syntax error is an error** (I-161, DEC-D7): exit 1, the verdict `validate`
  gives. It was a warning, so a `.env` the parser rejects passed with exit 0. A
  file doctor cannot read — no permission, not UTF-8 — is an error that says
  which.
- **No env file is a verdict of its own** (I-162, DEC-D8). Beside a template
  (`.env.example`) a missing `.env` is an error, exit 1, with the command that
  creates it (`evnx sync --direction reverse`). In a project without a template
  it stays a warning. A folder with no env file, no template and no project
  files is exit 2, "nothing to diagnose here": an empty or wrong checkout used
  to be "healthy".
- **`--skip-without-env`** (DEC-D17): with no env file, say so on stderr and
  exit 0, as for `diff` and `sync`. **The `evnx-doctor` pre-commit hook** now
  runs `evnx doctor --skip-without-env`, so a fresh clone can commit; its
  description says what fails a commit (errors) and what does not (warnings,
  D-120).
- **A check that cannot run no longer stops the others** (I-163, DEC-D9). A
  directory named `requirements.txt` ended the run with `Error: Is a directory
  (os error 21)`: no check name, no path, no summary, and in JSON mode nothing on
  stdout. That check now reads `could not run: Is a directory
  (requirements.txt)`, the rest finish, and the run exits 2 with "No complete
  verdict". JSON gains `ran` on every check (`false` for one that could not
  run). A fix that cannot write — a read-only folder — is "not fixed", with the
  reason, exit 1; it aborted the run too.
- **`.envrc`, `.environment` and `.env-notes.md` are not env files** (I-173,
  DEC-D3): only `.env` and `.env.<name>` are. A committed direnv `.envrc` was a
  security error with exit 1. ⓘ `--fix` still writes `.env*`, which also
  matches `.envrc`; that is `init`'s decision (I-174).
- **Plaintext copies are checked** (I-160, DEC-D5, DEC-D18). `.env.backup`,
  `.env.bak`, `.env.old`, `.env.save` and `.env~` that hold plain text are
  errors until git ignores them, like the file they copy, and their permissions
  are checked. An `evnx backup` file is recognised by its content and skipped:
  every name containing `.backup` used to be skipped, so `cp .env .env.backup`
  was never checked.
- **Structured files named after `.env`** (`.env.json`, `.env.yaml`) are
  checked for ignore and permissions, but not as dotenv (DEC-D19).

### doctor

- **Every env file's permissions** (I-158, DEC-D4), each named:
  `.env.production: permissions 644 (recommended: 600)`. Only `.env` was
  checked, so `.env.production` at 644 gave "checks passed". `--fix` sets each
  readable one to 600, never a template. Private means no access for group or
  others (I-170): `700` and `500` pass; doctor accepted exactly 600 and 400.
- **Symlinked env files are seen** (I-159, DEC-D6). A symlinked `.env` was "not
  found" (no ignore or syntax check), while the permission check followed the
  link and `--fix` chmod'ed its target outside the project. It is now listed as
  `.env (symlink to …)`, checked like a file, and `--fix` changes a target only
  inside the project; outside, it prints the `chmod` to run.
- **The template is the project's, not always `.env.example`** (I-294). The
  `env_example` check uses `[defaults] example` from `.evnx.toml` — the rule
  `validate`, `sync`, `diff` and `spec init` follow — else the first of
  `.env.example`, `.env.sample`, `.env.template`. A project using `.env.sample`
  was told ".env.example not found". `doctor PATH` reads PATH's own
  `.evnx.toml`. The JSON check keeps its name and description; `details` names
  the file, and the verbose line says `.env.example is tracked in Git`.
- `EVNX_AUTO_FIX=1` says on stderr that it turned repair on (I-167, DEC-D12).
- `--help` has Environment, Examples and Exit codes sections (D-118, DEC-D12),
  and `--fix`'s help says what it changes (D-119).
- A skipped permission check keeps its description; the reason is in `details`
  (I-166).
- README and Getting Started describe what doctor checks; the Getting Started
  sample is real output (D-114, D-115, D-116, D-117).

### `--env-name`

- `.env.old` and `.env.save` are copies, not environments (DEC-D20): the
  "Available" list in an `--env-name` error and `validate`'s known environments
  no longer offer `old` or `save`. One copy rule with `doctor`.

### Internal

- `core::env_name::kind` classifies a file name (env, template, copy, other)
  for `doctor`, `--env-name` and `scan`; `TEMPLATE_SUFFIXES` and
  `STRUCTURED_EXTENSIONS` are the one list each (scan output unchanged).
  `core::envfile::is_evnx_backup` recognises a backup without the `backup`
  feature; `core::permissions::is_private_mode` is the one rule.
  `utils::fs::{has,set}_secure_permissions` are deprecated wrappers over
  `core::permissions` (I-170). `doctor`'s and `scan`'s exit codes are
  `core::verdict`'s. `core::gitignore::is_tracked` is public; doctor used its
  own `git ls-files`.
- One loop builds doctor's report for both renderers (I-169).

## [0.10.14] - 2026-10-21

The patch for `evnx scan` (package R-scan). In a git repository a folder walk
counts what git would commit, so a filled-in `.env` that `.gitignore` covers no
longer fails the scan. Placeholders and addresses are no longer reported as
secrets, and the advice under the findings names the real files.

⚠️ **Scripts, CI jobs and hooks that run `evnx scan`:**

- **Files git ignores and does not track are summarised, not counted**
  (I-285, DEC-SC1). In a git repository a folder walk still reads them, but
  their findings are one line — `git ignores ./.env — 4 findings there are not
  counted, because it is not committed` — and do not make the run exit 1. A
  tracked file is reported whatever `.gitignore` says now; a file git would
  take on the next `git add .` is reported. A file named on the command line,
  `--include-ignored`, and any folder outside a repository report everything,
  as before. In CI the checkout has no ignored files, so a gate there is
  unchanged. JSON gains `ignored_by_git` (per file) and
  `summary.ignored_by_git`, and each finding a `git` field (`tracked`,
  `unignored`, `ignored`) — all absent outside a repository. SARIF and
  `--format github` leave ignored files out.
- **Stand-ins are not findings** (I-050, N-20). A format match on a run of
  filler (`sk_live_xxxx…`, `ghp_0000…`), the documented AWS example key, or the
  `user:password@localhost` URL evnx itself writes into new projects is no
  longer reported, with or without `--ignore-placeholders`. `init --blueprint
  fastapi_ai` (or `rust_high_perf`, `django_enterprise`) then `scan` is clean.
- **A name-only finding needs a value that could be a secret** (I-287,
  DEC-SC2). `NEXTAUTH_URL=http://localhost:3000`, `AUTH0_DOMAIN=…auth0.com`,
  `TOKEN_URL=https://…/token`, `SECRET_MANAGER_REGION=us-east-1` and an email
  address are no longer reported for the `AUTH`/`TOKEN`/`SECRET` in their
  names. A URL with a password, a query string or a token-like path segment
  (a Slack or Discord webhook) still is.
- **`--exclude NAME` matches whole path components** (I-053). It was a
  substring of the whole path: `--exclude env` dropped `.env`, and `--exclude
  test` dropped `latest/` and `contest.py`. A value with `*`, `?` or `[` is a
  glob, as before.
- **`[scan] disable` silences the name-based finding too** (I-056). Disabling
  `GitHub Token` left `Sensitive config key: GITHUB_TOKEN`, high, for the same
  value. The heuristics can be disabled by name: `Sensitive config key`,
  `High-entropy string`, `AWS Secret Access Key`. `scan --help` lists every
  name `disable` takes.
- **`*.env` files are read as `.env`** (I-254): `app.env`, `production.env`.
  `[vars]` applies to them, and findings name the variable
  (`app.env:2 (APP_NAME)`).
- **Output is sorted** by path, then line, then rule (I-062), and a path given
  twice, or a file inside a folder also given, is scanned once (I-054).
- **`-q` keeps the line saying the project config weakens the scan** (I-060):
  `config .evnx.toml (scan.severity=high, …)`. Otherwise `-q` is findings only.

### scan

- **"Next steps" follow what git knows** (I-286). History rewriting is advised
  only for files that may have been committed, as `git filter-repo --path
  <file>` with the real file — it said `--path .env` whatever held the key.
  A file git would commit gets "keep it out of git"; an ignored file named on
  the command line gets "nothing was committed".
- New flags: `--include-ignored` (above); `--max-file-size SIZE` and
  `[scan] max_file_size` (`500K`, `5MB`, `2MiB`; default 1 MiB, DEC-SC4) for the
  walk's size limit, announced when a project sets it lower (I-061);
  `--no-ignore-placeholders` undoes `[scan] ignore_placeholders = true` for one
  run (I-057).
- "Nothing was scanned" names the files a walk skipped and why, and no longer
  advises `--include`, a flag that never existed (I-048, I-289).
- A private key's preview shows its header, `-----BEGIN RSA PRIVATE KEY-----`,
  not `----…----` (I-051); a connection-string finding says `a password in a
  postgres:// URL` instead of "matches a live key format" (I-052).
- A `[[scan.patterns]]` rule no longer reports its own `regex = "…"`
  declaration in `.evnx.toml` (D-36); the file is still scanned.
- `-v` counts built-in rules and custom patterns apart and names them (I-058):
  it called the 13 built-ins "13 custom pattern(s)".
- `--help`: `path` and `--exclude` have help text (DEC-SF12); `--severity
  high` is described correctly — it keeps long values under secret-like names
  too, so a committed `JWT_SECRET` still fails the gate (I-288, DEC-SC3); a new
  epilogue says what a walk reads, the rule names and the exit codes.

### Internal

- The rule engine (`PatternSet`, `DetectorRegistry`, `Confidence`) moved from
  `commands::scan` to `core::secretscan` (A-09); the old paths re-export it.
  `sync` no longer imports a command, and `core::classify` uses the same
  compiled rules instead of compiling them a second time.
- `core::gitignore::exposures` answers for many files at once, two git
  processes per repository. `core::classify::is_stand_in`,
  `core::placeholder::is_url_placeholder`, `core::args::parse_size` and
  `core::config::either` are new shared helpers.

## [0.10.13] - 2026-10-21

The patch for `evnx diff` (package R-diff). Against a template, `diff` compares
key names only; between two environments it compares values too.

It also updates the TLS certificate checks that the cloud commands,
`migrate --to github-actions` and `update` rely on: two advisories published
after 0.10.12 apply to every earlier prebuilt binary (see "Security —
dependency" below).

⚠️ **Scripts, CI jobs and hooks that run `evnx diff`:**

- **Against a template only key names are compared** (I-078, DEC-DF1). That
  means the default `.env.example`, `[defaults] example` or `--example`. A
  filled-in `.env` differs from its placeholders in every value,
  so `evnx diff` exited 1 on every real project. A `.env` with exactly the
  template's keys now exits 0 and says "have the same keys", not "Files are
  identical". `--values` compares values against a template as before.
  `--against NAME` compares two environments, values included, and is
  unchanged. `--format json` reports `"compared": "keys"` or `"values"`; with
  `keys`, `different` is empty. `--format patch` has no update section against
  a template (it replaced real values with placeholders), and `--interactive`
  asks no update questions.
- **`--fail-on missing,extra,different`** (I-078) chooses what exits 1. The
  default is all three; the report is the same either way. `--fail-on missing`
  fails only when `.env` lacks a key the template has. `different` against a
  template without `--values` is exit 2: it could never fail.
- **The `evnx-diff` pre-commit hook** runs `evnx diff --fail-on missing
  --skip-without-env` (D-39, DEC-DF3). Plain `evnx diff` blocked every commit on a
  working setup, and exited 2 in a fresh clone; the README said it "warns". It
  now blocks only when `.env` lacks a key `.env.example` declares, and skips a
  clone with no `.env`, saying so. `--skip-without-env` is new: with no `.env`
  it exits 0 and says it skipped; a missing template is still exit 2.
- **Flags that did nothing are exit 2** (I-075): `--with-stats` without
  `--format json`, `--interactive` without `--format patch`.
- **Without `--show-values` no value is shown, not even `***`** (DEC-DF2). A
  secret-named key printed `SECRET_KEY = ***`, and two `***`
  lines under a changed value, beside plain keys that printed their name only.
  In JSON its `example_value`/`env_value` are now `null` and `values_redacted`
  is `false` unless values were asked for.
- **JSON** gains `schema_version` (1), `compared`, `ignored` (the ignored keys
  that were in either file, I-077) and, per changed key, `value_state`:
  `withheld`, `masked` or `shown` (I-076b). `values_redacted` stays for one
  release; `value_state == "masked"` is the same test.

### diff

- The summary counts ignored keys (`1 key ignored`) (I-077). `-v` lists ignore
  names that matched no key; `--ignore-keys` is case-sensitive, and the help
  now says so and that it adds to `[diff] ignore_keys`.
- `-v` says which files were compared, with how many keys, whether values were
  compared and what fails the run (I-079). It printed "Running diff in verbose
  mode". `-q` also hides the new "values not compared" note.
- An error is no longer printed under a header announcing the comparison
  (I-080): both files are read before the header. With `--reverse` the header
  names the files in the order compared (`.env.example ↔ .env`).
- `--help` states what is compared, the exit codes and examples; `--format
  patch` says it is not `patch(1)` input, and `--interactive` that it writes
  nothing yet (D-44; I-073 is planned for 0.11.0).

### Shared

- `diff` takes its template from `Config::example_path()`, the rule `validate`,
  `sync` and `spec init` use (`--example`, `[defaults] example`,
  `.env.example`); the result is the same as its own copy.
- `core::verdict::skipped` prints the one-line skip notice for `sync` and
  `diff` (`sync`'s output is unchanged).
- `core::mask::disclose` withholds every value that was not asked for
  (`diff` is its only caller), and `core::mask::ValueState` names the three
  states a report prints.

### Security — dependency

- `rustls-webpki` 0.103.15 → 0.103.16 and `webpki-roots` 1.0.6 → 1.0.10
  (through `reqwest`, used by the cloud commands, `migrate --to github-actions`
  and `update`): RUSTSEC-2026-0382 (certificate verification could accept a
  distrusted intermediate) and RUSTSEC-2026-0381 (the bundled roots trusted the
  distrusted emSign intermediates). Both were published after 0.10.12 shipped and
  are in every prebuilt binary up to it, which are built with `--all-features`.

## [0.10.12] - 2026-10-20

The patch for `evnx sync` (package R-sync). `--check` gives one verdict whatever
the output format, looks both ways for a developer and one way for CI and the
pre-commit hook, and every run without a terminal finishes instead of failing on
a prompt.

⚠️ **Scripts, CI jobs and hooks that run `evnx sync`:**

- **`sync --check` without `--direction` is two-way** (DEC-S3, DEC-S17): a name
  only `.env.example` has — a stale entry, or a `.env` that has not caught up —
  is drift, exit 1. Naming a direction keeps the old one-way check, and that is
  the form for CI and hooks: `evnx sync --check --direction forward`. The
  shipped `evnx-sync` pre-commit hook now runs exactly that, so a teammate whose
  `.env` lacks a template name can still commit. `--format json` adds
  `template_only` and `summary.template_only` to two-way reports (I-119).
- **`--check --format json` is the same verdict as the pretty output** (I-117).
  It now includes the names `[vars]` requires in reverse, refuses a credential
  in `allow_actual` and a name `--naming-policy error` refuses (both exit 2, was
  1), and reports a missing `.env` in reverse as drift, exit 1 (was 2), listing
  every name.
- `--check` with an empty `.env` beside a populated template is **exit 2**, no
  verdict (I-127, DEC-S14); it passed with a warning. Plain `sync` still warns.
- **No terminal, or `CI` set** (to anything but empty, `0` or `false`): sync uses
  placeholder values on an existing template and in reverse too, and says so,
  instead of failing with "IO error: not a terminal" (I-124, DEC-S9, DEC-S18).
  Only `sync` reads `CI`. `--placeholder` is deprecated and does what `--force`
  does, with a notice.
- A misspelt key in a `--template-config` file (`allow_actaul`) and an invalid
  `[sync] naming_policy` in `.evnx.toml` are **exit 2**, naming the accepted
  values; both were ignored without a word (I-121, DEC-S11). The file's value is
  checked even when `--naming-policy` overrides it, as `[validate] fail_on` is.
- `--direction` has no default in the parser any more (it is still forward):
  `evnx::commands::sync::run` takes `Option<SyncDirection>`.

### sync

- Placeholders are chosen by whole words of the name (I-120, DEC-S10):
  `SUPPORT_EMAIL` got `8000`, `MONKEY_COUNT` `YOUR_KEY_HERE`, `BYPASS_CACHE` a
  password placeholder and `GHOST_MODE` `localhost`; now `YOUR_VALUE_HERE`.
  `DEBUG=false` stays `false` (it became `true`). A URL placeholder follows the
  value's scheme — `postgres`, `postgresql`, `mysql`, `mongodb`(`+srv`), `amqp`(`s`),
  `redis`, `rediss`, `http(s)` — where only `postgresql://`, `redis://` and
  `http(s)://` were recognised; `URI` and `DSN` names count as URLs. `add custom`
  writes the same placeholders.
- Reverse with no `.env`: the template's own "# Generated from .env" header is
  not copied into the new `.env` (I-129), and names the spec requires are added
  under "# Added by evnx sync" (I-275, DEC-S20) — they were left out, so the new
  file failed `validate`.
- Reverse lists a name that only `[vars]` requires as such, not as "in
  .env.example" (I-255).
- The naming policy also covers the names sync writes into a new
  `.env.example`; it skipped them, so `--naming-policy error` let a template
  with a lowercase name through on its first run.
- ⛔ **Creating `.env.example` with actual values no longer copies a refused
  credential** (I-277). The template was `.env`'s text rewritten line by line,
  so a multi-line value's continuation lines (a PEM private key's body) and a
  line written `export<TAB>KEY=…` were copied as they were — while the run
  said those keys were "kept out" and written as placeholders. The file is now
  built from the parsed values, as every other write to the template is; it no
  longer carries `.env`'s comments. Its advice to "re-create it with `evnx sync
  --force`" did nothing on the existing file; it now says to delete it first
  (I-278).
- With no `.env`, `--check` and `--skip-without-env` load `--template-config`
  too: a misspelt key or a missing file is exit 2 in CI as it is locally
  (I-279).
- A prompt needs stderr to be a terminal as well as stdin: `evnx sync 2>log`
  failed "IO error: not a terminal" (I-280). It uses placeholders and says so.
- `--check` and `--dry-run` say a missing file "would" be created rather than
  "creating" it (I-281). The empty-`.env` warning and the no-`.env` check name
  the files in the command they suggest (I-282). A new `.env` keeps a first
  line of the template's own that starts "# Generated from"; only the two
  lines sync writes are replaced; and choosing no names in reverse writes
  nothing (I-283).
- The `--check` verdict names the command that fixes each side, with
  `--env`/`--example` when they are not the defaults; reverse no longer says
  "commit the result" of writing a git-ignored `.env` (I-118).
- Messages name the files in play: `--env nope.env` said "File not found: .env",
  and "Created", "Updated", "Failed to parse" named `.env`/`.env.example`
  whatever was passed (I-125).
- "Added 1 variable", not "1 variables"; one warning for a readable `.env`,
  worded as everywhere else ("readable by other users (mode 644)" and the
  `chmod`), where reverse printed two, one in `0o644` form (I-126, I-276).
- An interactive comment is written above the variables it describes, in the
  same write; it was appended after them (I-126).
- The `--dry-run` preview names a symlinked file's target, as the write does.
- The "replace placeholders" reminder appears only when something added is one.

### Docs

- README: the sync section lists every flag, the two `--check` forms and what
  each is for (D-66, D-67); the `[sync]` config line says a bad value is an
  error and where placeholder rules go (D-71). Getting Started step 8 shows the
  template sync really writes (D-64). `--help` reworded for `--direction`,
  `--check`, `--force`, `--template-config` and `--naming-policy` (D-69).

### Shared code

- `core::placeholder`: the placeholder generator and `PlaceholderConfig`, moved
  from `commands::sync` so `add` no longer imports from another command
  (DEC-S19). `commands::sync::PlaceholderConfig` is re-exported. `init` and
  `validate --fix` keep their own placeholder shapes.
- `utils::term::can_prompt`: stdin and stderr are both terminals (I-280);
  `sync` uses it, the other prompts still check stdin only.
- `core::classify::has_word`, `core::envfile::only_in` (now also behind
  `diff`'s missing/extra lists, output unchanged), `utils::term::ci`,
  `utils::string::count` (moved from `add`), `core::permissions::warn_if_readable`
  and `readable_warning` (`safe_write::report` prints through it, unchanged;
  `report_link` is its symlink half), `NamingPolicy::from_config` on
  `core::args::one_of`.

## [0.10.11] - 2026-10-20

The patch for `evnx backup` and `evnx restore` (package R-backup-restore).
Neither can be pointed at a file it would destroy any more, a new backup needs
an 8-character passphrase from every source, a script can replace an existing
`.env` with `restore --yes`, and a backup that cannot be opened says why.

⚠️ **Scripts that run `evnx backup` or `evnx restore`:**

- **A key file or `EVNX_PASSWORD` under 8 characters is refused by `backup`**,
  exit 2, as the prompt always was (I-147, DEC-B2). `restore` takes any length,
  so a backup made earlier with a shorter one still opens.
- `backup --output` naming the source file — by path, symlink or hard link —
  is refused with exit 2: it turned the `.env` into ciphertext and left the
  plaintext only in `.env.1` (I-146). So is an output whose rotation would move
  the source (`backup out.1 --output out`), a directory at the output (exit 2,
  was 5) or in a rotation slot (DEC-B3). `restore --output` naming the backup
  itself is refused too.
- **`restore --yes`** (alias `--force`, `-y`) replaces an existing output
  without asking, for scripts (I-148, DEC-B1). Without it and without a terminal
  the run stops with exit 2 and a line naming `--yes` and `--output`, instead of
  "IO error: not a terminal". Whichever way the replacement is confirmed, the
  replaced file is kept as `<output>.bak` (`.bak.2`, … when one exists), with its
  mode (DEC-B11). An output that already holds exactly the backup's content is
  left alone: no question, no write, exit 0, "already up to date" (DEC-B12).
- `restore cloud://…` is an ordinary missing file, **exit 3**, with a line
  pointing at `evnx cloud pull`; it was exit 6, "evnx-cloud restore is not yet
  available in this build" (DEC-B4). Exit 6 is retired for `restore`.
- A backup that cannot be opened says why: not an evnx backup, truncated, or
  made by a newer evnx ("Upgrade evnx to restore it"). All of them read "Wrong
  password or corrupt backup" before; a wrong password and a tampered file still
  do, deliberately (I-149, DEC-B6). Still exit 2.
- With both `--key-file` and `EVNX_PASSWORD` set, a warning says the key file
  won and the variable was not used (I-155).
- `restore`'s key-file line is `backup`'s: "Using key file for decryption
  (non-interactive mode)", no longer a "less secure" warning; `EVNX_PASSWORD`
  keeps its warning. With no key file, no variable and no terminal, both
  commands name `--key-file` and `EVNX_PASSWORD` instead of "IO error: not a
  terminal".

### backup

- Rotating through a symlinked `--output` rotates the file it points to; it
  renamed the link itself to `.1`, so the output's name stopped existing.
- `--help` lists the exit codes `backup` produces: no 1, and 2 is "could not
  run", not only "source not found" (DEC-B9, D-101). `--verify` costs "a fraction
  of a second to about a second", not "~1 s" (D-103); `--keep` says which file
  the shift replaces (D-104).

### restore

- The `.restored` fallback no longer prints "✓ Restored 0 variable(s)" beside
  exit 5; a warning says where the content went (I-154, DEC-B5).
- In a git repository the restored file gets the `.gitignore` step `template`
  and `convert -o` have: asked with a terminal, a warning without one,
  `--gitignore` to add it, `--no-gitignore` to skip.
- `--help` describes `<BACKUP>` and `--output`, the overwrite rule and the exit
  codes, and says a backup file is not a vault (D-108, D-109, D-112, D-113).

### Docs

- README: the backup/restore section, which was two lines — the passphrase
  sources, rotation, replacing a file, a CI recipe, the exit codes, and a table
  of `backup`/`restore` against `cloud push`/`pull` (D-111, D-113). The module
  headers' `--env` example and exit-1 rows are gone (D-107, D-110).

### Shared code

- `utils::secret_source`: the passphrase from a key file, `EVNX_PASSWORD` or a
  prompt, with the floor, the notices and the no-terminal message, for `backup`
  and `restore` (DEC-B13). `read_key_file` moved here from `backup`. The cloud
  master-password prompts are not on it yet (B-WP3, 0.11.0).
- `zeroize::Zeroizing<String>` replaces the two private `ZeroizeOnDrop` guards;
  the restored plaintext is zeroized on the cancel and up-to-date paths too.
- One `KdfParams::V1` for encrypt and decrypt, where the Argon2id numbers were
  written twice. The 0.10.0 and 0.10.2 golden backups still open, and a 0.10.10
  backup made with a 3-character key joins them as a fixture.
- `core::env_name`: copies are not environments. `--env-name`'s "Available"
  list showed `.env.bak` (from `validate --fix`), `.env.1` and `.env.restored`
  as `bak`, `1`, `restored`, and `validate` counted them as known environments
  (I-272).

## [0.10.10] - 2026-10-20

The patch for `evnx migrate` (package R-migrate). Every destination was checked
against its tool's latest release on 2026-10-20: two printed commands their tool
rejects, gcp printed no values, and the GitHub upload replaced secrets that
`--skip-existing` promised to keep. Names that a rename or a case-blind
platform turns into one are refused, `--print-only` saves a runnable script, and
`--env-name` reads the environment every other command reads.

⚠️ **Scripts that run `evnx migrate`:**

- **`--to github-actions --skip-existing` (and `--yes` without `--overwrite`)
  replaced existing secrets** past the first 30 in GitHub's list, or spelled in
  another case (I-266). Every page is read now and names are compared as GitHub
  stores them, uppercase, so those secrets are skipped, or refused under `--yes`.
- `--to vercel --vercel-project P` printed `--project-id P`, which vercel does not
  have; it prints `--project P --force --yes` (I-268). `--force` replaces a
  variable that exists, as every other destination's command does.
- `--to railway` printed `railway --project P variables set …`, which does not
  parse; it prints `railway variable set --project P --environment E …`.
  `--railway-project` now needs the new `--railway-environment`, as Railway does;
  `--railway-service` is optional (I-269, DEC-MG1).
- `--to gcp-secret-manager` needs `--project`, as `convert --to gcp-secrets` does,
  and prints the value: `printf '%s' 'VALUE' | upsert_secret NAME`, the script
  convert prints. It printed `echo -n "${NAME}"`, which sent whatever your shell
  held under that name — usually nothing, so an empty secret — created only, so a
  second run failed, and dropped `--project` (I-100, DEC-MG2). Names stay as in
  the `.env`.
- `--to infisical` refuses a value that is empty or starts with `@`: the CLI
  rejects the first, and reads the second as a **file path** when signed in with
  `infisical login` (I-270, DEC-MG4).
- Two names that become one are exit 2, naming both: `--strip-prefix API_` on
  `API_X` and `X` printed one `X` and lost a value, and Azure Key Vault and GitHub
  ignore case, so `A_B` and `a_b` were one secret there. `--allow-collisions`
  keeps the last value (I-104, DEC-PL2).
- `--add-prefix` and `--strip-prefix` must keep names variable names (letters,
  digits, `_`, not starting with a digit): `--add-prefix 'X;touch PWNED;'` ran
  `touch` through the gcp commands, and a strip could leave an empty name
  (I-267). Names GitHub reserves (`GITHUB_…`) and values over 48 KB are refused
  before anything is uploaded.
- With `[defaults] env_name` in `.evnx.toml`, migrate reads `.env.<name>`, like
  every other command; it read `.env` (I-031). `--source-file` still wins.
- doppler, infisical and railway no longer need their CLI installed to print the
  commands (I-110).
- The load line names the file it read (`Loaded 3 secrets from .env.staging`),
  not `env-file`.

### migrate

- **`--print-only`** (I-111): stdout holds only the commands, so
  `evnx migrate … --print-only > upload.sh` is a script `sh` runs; the header,
  status lines and summary go to stderr. Without the flag the output is where it
  was. Not for github-actions, which prints no commands, nor with `--dry-run`.
- **`--env-name NAME`** reads `.env.NAME` (S-M1); a name with no file is an error
  listing the environments there are. Not with `--from environment`.
- `-q` also hides each destination's own lines ("Requires Heroku CLI",
  "Install: …", "Run this command…"), leaving the commands and the summary
  (I-105). `--from`'s help says what happens with no terminal: `env-file`.
- `--github-token` on the command line gets a warning: it is in your shell history
  and in `ps`. `GITHUB_TOKEN` is read when the flag is absent, without one (I-108).
- The GitHub upload uses evnx's one HTTP client: a 30 s timeout per request
  (there was none), user agent `evnx/<version>`, `X-GitHub-Api-Version:
  2022-11-28`, and one second between uploads, as GitHub asks for writes; at
  100 ms, more than 80 secrets ran into its secondary rate limit (I-112,
  DEC-MG3).
- `--help` says what migrate does — prints commands for eight destinations,
  uploads to one — with examples laid out as written, the flag each destination
  needs, and the exit codes (D-59, D-60). The "use `evnx convert`" gcp tip is
  gone: migrate prints that script itself.

### Docs

- README: what each destination prints or does and needs, `--print-only`,
  `--env-name`, collisions, the flags that only apply to github-actions, exit
  codes; `GITHUB_TOKEN` rather than `--github-token $GITHUB_TOKEN`; the feature
  table as `Cargo.toml` has it; migrate in the `--env-name` list; "migrate runs
  entirely offline" corrected for github-actions (D-54..D-58, D-61, D-63). The
  README's one-line migrate examples run in a test.
- GETTING_STARTED: a migrate step (D-62).

### Shared code

- `core::converter`: `ConvertOptions::prepare` takes any `Naming` — a
  converter, or a migrate destination — and gains `strip_prefix`,
  `prepare_with` (the refusal says what was not done) and `announce_kept`
  (convert's `--allow-collisions` warning). migrate's `filtering::apply_filters`,
  the third filter → strip → add pipeline and the only one with no collision
  check, is now a wrapper over it. convert's output is unchanged.
- `formats::gcp::{upsert_function, upsert_line}` and `formats::azure::secret_name`:
  one gcp script and one Key Vault name rule for convert and migrate.
- `core::http::client` for the GitHub upload; the architecture guard now flags
  reqwest's `Client::new()` as well as `Client::builder()`.

## [0.10.9] - 2026-10-20

The patch for `evnx convert` (package R-convert): the names a target needs are
flags instead of placeholders, the gcp script updates as well as creates, a
format's own renaming can no longer merge two variables in silence, and
filters use the same globs as `migrate`. And, in every command, a yes/no
question shows the key you press before Enter, and one Enter answers one
question (I-264, I-265).

⚠️ **Scripts that run `evnx convert`:**

- `gcp-secrets`, `azure-keyvault`, `heroku` and `kubernetes` need the place
  they write to: `--project`, `--vault-name`, `--heroku-app`, `--name`
  (`--namespace` is optional). Without it they exit 2 and print nothing; they
  printed `my-project`, `my-keyvault`, `YOUR_APP_NAME` and `app-secrets` to be
  edited by hand (I-084, DEC-CV1). A name flag for another format is exit 2 too.
- A filter that leaves nothing, or an empty `.env`, is exit 2 with stdout empty;
  it printed `{}` and exited 0. `--allow-empty` keeps the old output (I-089,
  DEC-CV3).
- Two names that become one name in the output are exit 2 for every format,
  not only after `--transform`: gcp-secrets lowercases and hyphenates and
  terraform lowercases, so `A_B` and `a_b` were two `gcloud secrets create a-b`
  or two `a_b =` lines; Azure Key Vault and GitHub ignore case, so they were one
  secret. `--allow-collisions` keeps the last value (I-249, DEC-PL2).
- `--include` and `--exclude` are `migrate`'s globs: `?` is one character, `*`
  works in the middle (`DB_*_URL`), and a comma list or a repeated flag gives
  several patterns. `P?RT` and `PORT,DEBUG` matched nothing before (I-090).
- An unknown `--transform` is exit 2 listing the modes; it was ignored (I-090).
- `--prefix` must be letters, digits and `_`, not starting with a digit (I-263).
- Errors no longer start with `Convert command failed:` (I-091).

⚠️ **Scripts that answer evnx's yes/no questions through a pty or `expect`:**
every question now waits for Enter after `y` or `n`. Twelve of them (in `sync`,
`restore`, `cloud`, `auth` and `vault`) took the first key alone (I-265).

### convert

- **The gcp script creates a secret or adds a version** (I-099). It ran
  `gcloud secrets create` alone, which fails for a secret that exists, so
  running the script again to update a value failed for every secret. Each
  value is still printed once and reaches gcloud on stdin.
- **`--prefix` reached the generated scripts unquoted** (I-263): `--prefix
  'X;touch PWNED;'` ran `touch` when the azure, heroku, shell or gcp script
  ran. The prefix is checked, and every name and flag value in a script goes
  through `core::shell::word`.
- No terminal and no `--to`: one error naming `--to` and the formats, in
  `migrate`'s words. It said "Format selection cancelled by user: IO error: not
  a terminal: not a terminal" under a header for a menu that never opened
  (I-083).
- A missing `--env` file gives validate's and diff's error, `.env does not
  exist` and how to create it, instead of three nested contexts (I-091).
- `--help` lost two developer notes it printed ("clap strips the markdown
  fence…", "This said … exactly backwards"), says 14 formats rather than 14+,
  names the flag each target needs, and lists the exit codes (I-082, D-47,
  D-49, D-50).
- The selector's labels say what each format prints: `aws-secrets` is JSON for
  `create-secret --secret-string` (it said "CLI commands"), `kubernetes` is
  `stringData` unless `--base64` (it said "base64 encoded"), `github-actions`
  is text for the web form (I-085, I-087).
- `doppler`, `vercel` and `railway` are marked experimental in `--help`, the
  selector and the docs, and say so on stderr when chosen: Doppler documents
  flat JSON for `doppler secrets upload` (what `--to json` prints), Vercel's
  API takes `{key, value, type, target}` objects, and Railway documents no
  import for this JSON (I-087, I-097, DEC-CV4). Their output is unchanged.
- `--output` in a git repository checks `.gitignore` for the file, as `template
  --output` does: a question with a terminal, a warning without one,
  `--gitignore` / `--no-gitignore` to decide without asking. The refusal to
  write over the input uses template's wording.
- `kubernetes` gains `--namespace`, written as `metadata.namespace`.

### migrate

- The gcp destination's tip names `--project`: it suggested `evnx convert --to
  gcp-secrets > upload.sh`, which now exits 2 without it.
- The "--to is required when there is no terminal" error is unchanged; it comes
  from the helper `convert` now shares.

### cloud export

- `--to gcp-secrets` writes the create-or-add-version script too (it uses the
  same converter). Placeholders (`my-project`, …) and unchecked collisions stay
  as they were for `cloud export`; whether it should require names and refuse
  collisions is left to its own patch (R-org-vault-cloud).

### Every command: yes/no questions

- **The key you press shows before Enter** (I-264). At "Generate .env files
  with these variables? [Y/n]", pressing `n` printed nothing: the cursor was
  hidden, the key was not echoed, and only the hint's capitals changed
  (`[Y/n]` ↔ `[y/N]`; under a No default, `n` changed nothing), so a keypress
  looked ignored until Enter. Now the line reads `[Y/n] n`, Backspace takes
  the answer back, and Enter answers; Enter alone still takes the default and
  Esc then Enter still cancels. The line left behind is unchanged
  (`… ? no`). Reported on `init`; every yes/no question in evnx asks this way.
- **One Enter answers one question** (I-265). Twelve questions — `sync`
  (two), `restore`, `cloud pull` (overwrite a file), `cloud delete-version`,
  `auth token revoke`, `auth sessions revoke` and `revoke-others`,
  `auth rotate-master-password`, `vault delete`, `vault revoke` and
  `vault rekey` — were answered on the first key, so the
  Enter typed after `y` answered the next question too: in `sync`, "Add a
  comment explaining these variables?" took its default and opened the
  Comment prompt. They now wait for Enter like init, add and the rest (N-09).

### Docs

- README and GETTING_STARTED: every target with the flag it needs, which
  targets are experimental, the glob rules, `--allow-empty`,
  `--allow-collisions`, `.gitignore` for `--output`, and that the AWS pipe
  example needs Linux or macOS and that evnx does not run `aws` (D-45, D-46,
  D-47, D-48, D-53). The README's one-line examples run in a test.

### Shared code

One definition each, where commands had their own:

- `ConvertOptions::prepare` (A-12): the one pipeline every format renders from
  — filter, prefix and transform, the format's own name rule
  (`Converter::target_name`, `names_ignore_case`), the collision rule
  (`Collisions`), base64. The 14 formats each repeated it inline.
- `core::glob` for convert's filters (A-13). Its own `glob_match` (`*` only at
  the ends, arguments reversed) is removed; `tests/architecture.rs` keeps one.
- `formats::FORMATS`: one table of the 14 formats (names, aliases, menu label,
  extension, experimental note) behind `get_converter`, `format_help`,
  `extension_for` and the selector; `formats::converter_for` and `Targets` for
  the name flags.
- `core::glob::nothing_left`: the "left nothing to …" wording, for `cloud run`
  (unchanged) and `convert`.
- `utils::prompt::choice_needed`: a choice with a flag and no terminal, for
  `migrate --to` (unchanged) and `convert --to`.
- `Parser::MISSING_ENV_HINT`: the missing `--env` hint, for validate and diff
  (unchanged) and convert.
- `core::safe_write::refuse_same_file`: `--output` naming an input, for
  template (unchanged) and convert. `GitignoreMode::from_flags` for both.
- `core::args::Name` gains `GcpProject`, `K8sName`, `K8sNamespace`,
  `VarPrefix`.

- `utils::prompt::yes_no` is evnx's own question (on `console`, which
  dialoguer already uses) rather than dialoguer's `Confirm`; every yes/no in
  evnx goes through it, and `tests/architecture.rs` keeps it that way.
  `utils::ui::prompt_yes_no` (deprecated in 0.10.5, no callers) is removed.

### Library

- `ConvertOptions` has `include` / `exclude` lists and `collisions` in place of
  `include_pattern` / `exclude_pattern`; `check_collisions` is replaced by
  `prepare` and `collisions_in`. `KeyTransform::parse` is new.
- `ConvertConfig` gains `targets`, `allow_empty`, `gitignore`; its builder
  takes `include` / `exclude` / `targets` / `allow_empty` /
  `allow_collisions` / `gitignore`. `ConvertConfig::validate_input` is removed
  (the parser reports a missing file).
- `KubernetesSecretConverter` gains `namespace`. `GitignoreMode` derives
  `Debug`, `Clone`, `Copy`, `PartialEq`, `Eq`.

## [0.10.8] - 2026-10-18

The patch for `evnx validate` (package R-validate): counts that count what they
say, one finding per problem, a `--fix` that tells a repair from a placeholder,
and the checks the review asked for — environment names, Docker files beside
the env file, and `.gitignore`.

⚠️ **Scripts that read validate's exit code or JSON:**

- In a git repository, an env file **already tracked by git** is an error
  (exit 1); one that `.gitignore` does not cover is a warning (exit 0). Outside
  a repository nothing changes (D-27, DEC-VA1).
- An unknown issue type in `--ignore` or `[validate] ignore` is exit 2, listing
  the valid types (I-038). It was accepted and ignored nothing.
- JSON: `fixed` and `summary.fixed_count` hold only completed repairs; the
  variables `--fix` could only add with a placeholder are in the new
  `needs_input` array and `summary.needs_input`, and keep their
  `placeholder_value` finding in `issues` (I-037). `dry_run` is new.
  `required_present` counts the declared variables that are present (I-034).
- `SECRET_KEY=changeme` is one finding (the placeholder), not also
  `weak_secret`, so error counts can drop (I-035).
- `--fix` no longer generates a value for a key a provider issues
  (`STRIPE_KEY`, `AWS_SECRET_ACCESS_KEY`, `VERCEL_TOKEN`, …), even with
  `--rotate-weak-secrets`; those findings are `auto_fixable: false` (I-260).

### validate

- **`required_present` counts declared variables that are there** (I-034). It
  was `min(variables in .env, variables in .env.example)`: two of eight missing
  plus one extra read 7 of 8, and a file of extras alone read as complete.
- **One problem, one finding** (I-035). A placeholder in a secret-shaped name
  is reported as a placeholder only; "too weak or predictable" is for a real
  value. `--ignore placeholder_value` still leaves the weak-secret finding.
- **`--fix` separates "Fixed" from "Needs your input"** (I-037). A variable it
  could only add with a placeholder is listed once, under "Needs your input",
  not counted as fixed and not repeated as a fresh error; the run exits 1 until
  it is filled in. A missing variable gets the template's value (`8080`,
  `localhost`, or empty for `OPTIONAL_X=`), and the generic placeholder only
  when its name looks like a secret (D-25). It was `your_value_here` for every
  name.
- **`--fix --dry-run`** shows what `--fix` would change and writes nothing — no
  `.env` change, no backup. The report and exit code are the file's as it
  stands; a secret it would generate is not shown (S1).
- **`--fail-on warning|error`**, and `[validate] fail_on` in `.evnx.toml`:
  `warning` makes warnings exit 1. The flag wins; `--exit-zero` still wins over
  both (S2).
- **An unknown `--ignore` type is an error** (I-038), and `--format` takes any
  case, as `scan` and `doctor` already did (`--format JSON`).
- **With a contract, `--strict` measures against `[vars]`** (I-039), as its help
  always said: the message names `[vars]` and suggests declaring the name, not
  adding it to `.env.example`. A variable whose `environments` exclude this
  file is reported too — "declared for production only, but set in
  .env.staging" (I-043).
- **`environments` names are checked** (I-042): a name that matches no
  `.env.<name>` file and no common name warns, with the one it was probably
  meant to be (`prodution` → `production`), and so does a file named close to a
  listed one (`.env.prod` against `"production"`). Exit code unchanged.
- **Docker files are looked for beside the env file**, then in each folder up to
  the repository root, then the current directory (I-046), and
  `compose.yaml` / `compose.yml` count (I-257). It looked only in the current
  directory, and only for `docker-compose.*`, `Dockerfile` and `Containerfile`.
- **`.gitignore`** (D-27, DEC-VA1): new findings `env_not_ignored` (warning)
  and `env_tracked` (error), from the same git check `doctor` uses.
- An empty template value that is missing from `.env` says how to make it
  optional: `evnx spec init`, then `required = false` (I-036, D-29).
- `--fix` writes `.env` atomically through the shared writer: the file keeps its
  mode, a symlinked `.env` is written through, and a file others can read gets
  the same `chmod` warning every other command gives. The backup is written at
  the original's mode from the start.
- `DEBUG=True`'s advice says "Use true or 1"; it said "true or 0" (I-261).
- **`--fix` invents only what nothing else holds** (I-260, DEC-VA4..VA6). It
  generated 64 random hex characters for every secret-shaped name holding a
  placeholder, so `STRIPE_KEY=changeme` became a fake Stripe key that then
  passed validate. It now generates only for the app's own secrets — an exact
  list: `SECRET_KEY`, `DJANGO_SECRET_KEY`, `FLASK_SECRET_KEY`,
  `SECRET_KEY_BASE`, `JWT_SECRET`, `NEXTAUTH_SECRET`, `AUTH_SECRET`,
  `BETTER_AUTH_SECRET`, `SESSION_SECRET`, `COOKIE_SECRET`, `APP_SECRET` — and
  for passwords (`*_PASSWORD`, `*_PASSWD`, `*_PWD`). Any other key keeps its
  placeholder and is reported, with "get it from where it is issued";
  `--rotate-weak-secrets` follows the same rule. A missing secret of that kind
  is generated in one run instead of a placeholder and a second `--fix`.

### add

- **`evnx add custom NAME --optional`** (I-036, DEC-VA2). With a `[vars]`
  contract it writes `required = false` — what `add custom` declares by
  default; the flag says so — and an `(optional)` comment in `.env.example`.
  Without a contract the variable is still added, and the run says how to make
  it optional. It conflicts with `--required`.

### doctor

- `docker_config` recognises `compose.yaml` and `compose.yml` (I-257,
  DEC-VA3).

### Docs

- README and GETTING_STARTED: `--strict` does **not** make warnings exit 1 —
  both said it did; `--fail-on warning` does. The GETTING_STARTED sample output
  is real output; the one it replaced was a format evnx never printed. Both
  list `--fix --dry-run` and `[validate] fail_on`.

### Shared code

One definition each, where commands had their own:

- `core::args::one_of`: a value from a fixed list, any case, or an error listing
  them — validate's `--format`, `--ignore` and `--fail-on`, scan's `--format`
  and `--severity`, doctor's `--format`. scan's and doctor's messages are
  unchanged.
- `core::project`: the Docker file list and the upward walk to the repository
  root, for validate and doctor (DEC-VA3).
- `core::safe_write::backup`: the numbered `.bak` that never overwrites an
  earlier one, at the original's mode. `utils::fs::backup_file` (never called;
  it wrote `.backup`) is removed.
- `core::classify::may_generate` and `APP_SECRETS`: which secrets evnx may
  generate (I-260), beside the name and placeholder rules it already holds.
- `core::env_name::abbreviation_of` and `meant`, and
  `core::spec::environment_problems`, for the environment-name check; the
  `--env-name` error's "did you mean" uses the same abbreviation rule as
  before.

### Library

- `commands::validate::run` takes `validate::Options`. `IssueType` gains
  `UnknownEnvironment`, `EnvNotIgnored`, `EnvTracked` and `IssueType::ALL`;
  `ValidationResult` gains `dry_run` and `needs_input`, `Summary` gains
  `needs_input`, `core::config::ValidatePolicy` gains `fail_on`.
  `validate::fixer::write_fixed_file` returns the backup path and the
  `safe_write::Written`; `fixer::fill_for_missing` and `FixAction::AddSecret`
  are new.

## [0.10.7] - 2026-10-17

The patch for the three commands about evnx itself — `commands`, `completions`
and `update` (package R-surface) — plus one HTTP client and one cargo command
where there were several.

⚠️ **Scripts that read these exit codes or this output:**

- `evnx update --check` exits **1** when a newer release exists (it was 0 either
  way) and 2 when it could not check. It gains `--json`.
- `evnx completions` takes its shell from a fixed list, so an unknown one is
  clap's usage error (exit 2, with the list) instead of evnx's "unsupported
  shell" line and the "No verdict" banner.
- `evnx update -q` prints only the upgrade command, and `update --check -q` the
  status line and the command. `--check`'s "asking api.github.com…" line is on
  stderr.

### commands (alias `surface`)

- **The closing line counts what it lists** (I-196):
  `20 commands (83 with sub-commands).` It said `83 commands` under a list of 20.
- **The warning for a build without `cloud` names no release** (I-197). It said
  `pip install evnx` lacked the cloud commands "up to and including 0.9.0",
  which is history and would be wrong on any later such build. It points at
  `evnx update` for the channels, and at `cargo install evnx --all-features`.
- `completions` and `update` have a guide entry, so `--json` fills their
  `docs_url` and their `--help` ends with the guide (I-195). Every top-level
  command has one.
- `surface` is the command's name before 0.10.0 and still works as an alias
  (D-138: no entry said so). `-q` has no effect, as before, and `--help` now
  says so (DEC-SF5).

### completions

- **`evnx completions bash | head -1` exits 141**, not 101 (I-185).
  clap_complete panicked on the closed pipe with a message the broken-pipe
  handler did not match.
- **Five shells, in any case: `bash`, `zsh`, `fish`, `powershell`, and `elvish`,
  which is new** (I-194, DEC-SF6). `--help` lists them, says where each shell
  reads the script, and links the guide. The scripts complete the shell names
  after `evnx completions` (they offered `<SHELL>`).

### update

- **The cargo upgrade keeps every feature** (I-199):
  `cargo install evnx --all-features --force`. It was `--features cloud
  --force`, which rebuilt an `--all-features` install without `migrate`,
  `backup` and `restore`.
- **A pip install is recognised by what pip leaves** (I-193): a virtual
  environment of any name (`pyvenv.cfg` beside `bin/` or `Scripts\`), or an
  `evnx-*.dist-info` record under the prefix's `site-packages`. `pip install
  --user` and system pip put the binary in `~/.local/bin` and `/usr/local/bin`,
  which read as the install script, so pip users were told to run the curl
  installer. With no such evidence, those two folders get both commands.
  Checked against the published 0.10.5 wheel.
- **`--check` answers with its exit code** (I-198, DEC-SF4): 0 for the latest
  release or newer, 1 when a newer one exists, 2 when it could not check.
  `--check --json` prints `schema` (1), `installed`, `latest`, `status`,
  `channel`, `command` and `release_url`. A release with no page link still
  answers.
- `--help` names the seven channels it detects — it said "nine install
  channels" and named none (D-140) — and lists the exit codes.
- The `--check` message for a build with no network support names
  `cargo install evnx --all-features` (it said `--features cloud`).
- Debug builds read `EVNX_UPDATE_URL`, for the tests; a release binary ignores
  it and always asks api.github.com.

### Every command: `--help` of a build without every feature

- The note at the end of `evnx --help` in a `cargo install evnx` build names
  what each feature adds (with `org`, which it left out) and gives one cargo
  line, `--all-features`, instead of one per feature.

### Release checks

- **`scripts/check-build-features.sh <evnx>`** reads the feature list from
  `evnx commands --json` and exits 1 naming what is missing (I-200). The PyPI
  wheel check uses it instead of grepping `--help` for four command names, which
  could not see `migrate` or `backup`; the npm check runs it on the global
  install; `docs/RELEASING.md` uses it for every channel.

### npm

- **A slow registry no longer fails a correct npm release, and re-running a
  failed one finishes it** (I-256). v0.10.6 uploaded all five platform packages,
  then gave up after 300 s on one that npm showed 8.5 minutes after its publish;
  the re-run stopped on that package, which npm was still processing, and the
  wrapper step could not be re-run at all. Both publishes now go through
  `scripts/npm-publish-packages.sh`: a version already in the registry is
  skipped, an authentication failure (npm's `404 Not Found - PUT` included)
  stops at once and names `NPM_TOKEN`, and any other failure waits for the
  version to appear. Each phase shares one deadline — 20 minutes for the five
  platform packages, 20 for the wrapper, 10 for `latest` — through
  `npm-await.sh`'s new `NPM_AWAIT_DEADLINE`, and the job stops after an hour.

### Docs

- README: sections for `evnx commands`, `evnx completions` and `evnx update`;
  *Verify* runs `evnx commands` (D-137, D-142); the cargo line for cloud support
  is `--all-features`, the one `update` prints (D-141).

### Shared code

One definition each, where commands had their own:

- `core::build`: the feature list (`commands`), and `CARGO_INSTALL` and
  `CARGO_UPGRADE`, the cargo command every message names. Five copies carried
  three flag sets; a test now fails on any other `cargo install evnx --…`.
- `core::http` (with `net`): the HTTP client builder and `transport_reason`, for
  `update --check` and every cloud command, whose copies differed only in the
  timeout they named. The private-CA fix (I-192, DEC-SF1, still open) will land
  there once.
- `utils::term::write_stdout()`: writes an answer and exits 141 on a closed
  pipe, for output that does not pass through `println!`.
- Tests: one `commands --json` reader (three files had their own), a
  closed-stdout runner, and the binary placed in a fake install location.

### Library

- `Commands::Completions { shell }` is a `clap_complete::Shell`, not a `String`.
- `commands::update::Channel::Script` is `Channel::ScriptOrPip`;
  `Channel::candidates()`, `Channel::id()` and `Channel::from_install()` are
  new. `commands::update::run` takes `json` and returns a `Verdict`.

## [0.10.6] - 2026-10-17

The `spec` patch: the review fixes left after 0.10.3 (package R-spec), the
`.evnx.toml` locator and writer that `spec`, `add` and `cloud link` each had a
copy of, and the npm install forms that never worked (I-253).

⚠️ **Some runs that passed on 0.10.5 now stop with exit 2**, and write nothing:

- any command, in a project with a bare `evnx.toml` (no leading dot) and no
  `.evnx.toml` beside it. That file was never read; now it says so. Rename it:
  `mv evnx.toml .evnx.toml`.
- `spec init` given `--env FILE`, `--example FILE` or `[defaults] example`
  naming a file that does not exist (it was read as empty), `--with` together
  with `--env`, `--example` or `--env-name` (they were ignored), or with
  nothing to write, `--with ""` (it was exit 0).

And `validate` exits 1 on an unknown key under `[vars.NAME]`.

### spec

#### Fixed

- **A generated contract passes the project it came from** (I-180). A `format`
  is written only when the sample value passes it; `PORT=0`, `REDIS_PORT=70000`,
  `DEBUG=2` and a 20-digit id each got one before, and the next `validate`
  failed four times. Each format left out is named on stderr, without the value.
  `--with django` no longer declares `DATABASE_URL` a `url`: the catalogue's
  sample is `sqlite:///db.sqlite3`, which has no host.
- **It writes the project's one `.evnx.toml`** (I-177). From a subfolder it
  loaded `../.evnx.toml` and then wrote a new `./.evnx.toml` that shadowed it.
  It now writes the config in force — at or above the folder — or, with none,
  creates one at the git root; the success line names it (`../.evnx.toml`).
  The `[vars]` guard reads that file too.
- **`--env-name` and `[defaults]`** (I-189): `--env-name staging` reads
  `.env.staging`, and `[defaults] env_name` and `[defaults] example` apply, as
  they do for `validate` and `sync`.
- **A file named by a flag must exist** (I-182): `--env`, `--example` and
  `[defaults] example` naming a missing file are exit 2. The default `.env` and
  `.env.example` may still be absent. `--with` with `--env`, `--example` or
  `--env-name` is refused, since `--with` reads no project file.
- **Nothing to write is exit 2** (I-186), so `spec init --with "$X" && git add
  .evnx.toml` does not carry on with no file.
- **The template's order, and names only in `.env`** (I-183). Entries follow
  `.env.example` instead of the alphabet; a name only in the environment file
  follows them as `required = false`, marked `# only in .env` (or the file's
  name). It used to be dropped without a word.
- **A URL with a password is `secret = true`** (I-184): `DATABASE_URL=postgres://u:p@db/app`.
- **`-q`** prints nothing on success (fixed in 0.10.3; the demo now checks it).

#### Changed

- **`secret` from a name follows `validate`'s rule** (I-190): `*_PWD` is now
  declared secret; `SENTRY_DSN`, `*_PRIVATE` and bare `TOKEN` no longer are.
  One rule, so the contract declares secret what `validate` demands a strong
  value for.
- **`format = "bool"` accepts `on`, `off`, `y` and `n`** as well, in any case —
  the one list template's `|bool` uses. A contract that checked these values
  now passes them.
- **A symlinked `.evnx.toml` is written through** to its target, which stays a
  link, with a `wrote through` notice — as `sync`, `backup` and `template` do.
- `spec init --help` lists the exit codes, and `--stdout` says only TOML goes
  to stdout.

### Every command: reading `.evnx.toml`

- **A key evnx does not know under `[vars.NAME]` is named** (I-187):
  `requird = false` left the variable required and `secrett = true` left it
  undeclared, silently. Every command now warns, with the key meant
  ("did you mean `required`?"), and `validate` reports it as an error,
  type `unknown_spec_key`, so it exits 1.
- **A bare `evnx.toml` is not ignored silently** (I-040): with no `.evnx.toml`
  beside it, exit 2 and the rename to make; beside one, a warning.

### add

- New variables are recorded with `spec init`'s inference: a format the
  catalogue's example value fails is left out, and a URL with a password, or
  a `*_PWD` name, is declared secret.
- An inline `vars = { … }` table is reported as one that cannot be extended,
  instead of as "no [vars] section".
- The config line names the file from where you are (`../.evnx.toml` from a
  subfolder), and a symlinked config is written through with a notice.

### cloud

- **`cloud link` from a subfolder with no config creates `.evnx.toml` at the
  git root**, where `spec init` writes, not in the subfolder. With a config at
  or above the folder, nothing changes.

### npm

- **`npx @evnx/cli` and `npm install --save-dev @evnx/cli` give an `evnx`
  command** (I-253). Only `npm install -g` worked, on every release since
  0.4.0: the five platform packages declared the `evnx` command too, and with
  two claims npm linked neither. The wrapper alone declares it now, and the
  release workflow checks all three install forms.

### Shared code

One definition each, where commands had their own:

- `core::config::project_file()`: which `.evnx.toml` a command records into —
  `spec init`, the `[vars]` writeback (`add`) and `cloud link`.
- `core::config::save()`: the one writer for it. It refuses text that does not
  parse and writes through `core::safe_write` (atomic, mode kept). All three
  wrote with `std::fs::write`, and only `spec init` checked the result parsed.
- `core::config::has_vars_section()`: one answer, from the parsed file
  (two textual copies, which missed an inline `vars = { … }`).
- `Config::example_path()`: the template path from `--example` and
  `[defaults] example`, for `validate`, `sync` and `spec init`.
- `spec::infer::guess()` and one `[vars.NAME]` renderer for `spec init` and the
  writeback; spec's secret-name list and bool words are gone for
  `core::classify` and `core::value`.
- `ui::short_path()` is public: a path as the person would type it from here.

## [0.10.5] - 2026-10-17

The `template` patch: the review fixes left after 0.10.3 (package R-template),
and code that several commands had their own copy of, moved into one place.

⚠️ **A template run that passed on 0.10.4 can now stop with exit 2**, and
write nothing, in three cases that used to put the wrong text into the
output silently: a filter evnx does not know (`{{PORT|innt}}`, or another
tool's `{{ item | quote }}`), two filters chained (`{{X|upper|json}}`), and
`|bool` on a value that is not one of `true yes on 1 y` / `false no off 0 n`
(`enabled`, `maybe`, empty). The error names each placeholder and its line.
Check a template before deploying with `evnx template … --dry-run`.

### template

#### Fixed

- **An unknown filter is an error.** `{{PORT|innt}}`, `{{ X | Upper }}` and
  `{{X|bogus}}` were written into the output unchanged with exit 0. Now the run
  stops before writing, names every one with its line, and suggests a close
  name ("did you mean `upper`?"). It applies to any `{{NAME|filter}}`, whether
  `NAME` is defined or not; `{{ .Values.x | quote }}` (Helm) is not an evnx
  reference and still passes through (DEC-T7).
- **Chained filters are an error**, `{{X|upper|json}}`, instead of being
  written through. Chaining arrives with the one substitution engine in 0.11.0;
  until then, one filter per placeholder. A filter after a default is a chain
  too: `{{PORT|default:8080|int}}` rendered `8080|int`. A pipe followed by
  anything else stays part of the default's text (`{{X|default:a|b}}` → `a|b`).
- **`|bool` reads `true yes on 1 y` and `false no off 0 n`**, in any case.
  Anything else (`enabled`, `maybe`, a typo, an empty value) is an error, as a
  bad `|int` already was; it was `false`, silently (I-138).
- **`|title` is title case:** `hello wORLD` → `Hello World` (Jinja's rule). It
  capitalised the first character only (I-137); that is now `|capitalize`.
- A bad `|bool` or `|int` value is not printed when its name looks secret
  (`DB_PASSWORD`).
- A missing output directory says how to create it (I-144).
- **An `--output` with `..` is resolved before it goes into `.gitignore`.**
  `--output sub/../out.yml --gitignore` added the line `sub/../out.yml`, and
  `--output ../x.conf` added `../x.conf`; git matches neither, and evnx said
  "Added". Now the first adds `out.yml`, and the second, outside the
  repository, gets the warning an absolute path already got (I-252).
- `--env-name production` names the file `.env.production`, as `.env` is named,
  not `./.env.production` (I-144). `sync` and `diff` print the same label,
  and so does the `# Synced from` line `sync` writes into `.env.example`.

#### Added

- **`--dry-run`**: render and say what would be written (the file, new or
  replaced, through which link, which directory `--mkdir` would create). It
  fails where the real run would, writes nothing, prints no value and leaves
  `.gitignore` alone (DEC-T9).
- **`--mkdir`**: create the output's missing directories, each one readable by
  you only (0700); directories that already exist keep their mode (I-144).
- `|capitalize`, the old `|title`.
- `--help` lists the reference styles and every filter (D-93).

#### Changed

- The question "add it to .gitignore?" is answered on Enter, like every other
  evnx question (N-09); it was answered by a raw line read of its own.

#### Docs

- The module documentation no longer shows `-i`/`-o`, which do not exist (D-88),
  or "configurable in future" for what `--strict` does (D-89). The README has an
  options table and a filter table (D-91); Getting Started has a template step
  (D-97); the 0.5.0 notes carry a correction: strictness is opt-in (D-94).

### Shared code

One definition each, where commands had their own (no output changes beyond
the label above):

- `utils::term::interactive()`: every "is there a terminal?" check (ten of them
  in add, init, migrate, sync and the shared prompts).
- `utils::protect`: template's `.gitignore` step, for the commands that write
  secrets to a path you name. `init`, `add`, `convert -o`, `restore` and
  `cloud pull --file` adopt it in their own patches.
- `utils::string::closest()`: the "did you mean" helper, from `init`'s component
  hints, now also used by template's filters.
- `core::value::parse_bool()`: the boolean words, for `|bool` now and `spec`'s
  `format = "bool"` in its own patch.
- `core::safe_write::{preview, create_dirs, create_dirs_private, is_stdout}`:
  what a write would do, without writing; directory creation (`init`,
  `cloud export`, `template --mkdir`); what `-` means for an output
  (`template --output -`, `cloud pull --file -`). `cloud export -o a/b/c`
  now makes a missing `a` and `a/b` 0700 as well, not only `c`.
- `ui::prompt_yes_no` and `utils::file_ops::ensure_dir` are deprecated: nothing
  in evnx calls them any more.

## [0.10.4] - 2026-10-17

The `add` patch: the review fixes left after 0.10.3 (package R-add), and one
0.10.3 regression. Only `add` changed, plus the `DATABASE_URL` that
`init --blueprint` writes for three blueprints.

⚠️ **If you ran `evnx add custom NAME=value` on 0.10.3 in a git repository that
had no `.env` yet**, that `.env` was created without a `.gitignore` entry (I-251,
below). Run `git status` and `git log --all -- .env`; if a `.env` holding a real
value was committed, rotate that value. `evnx doctor --fix` adds the ignore rule.

### add

#### Fixed

- **`add custom` no longer shows a secret on screen.** In the prompt loop, a
  secret-looking name (`STRIPE_SECRET_KEY`, `ADMIN_PWD`, …) now has its value
  read without echo, as the argument form already did; it was typed visibly.
  Both forms use one rule, the shared secret-name rule at its strict level
  (`*_SECRET`, `*_KEY`, `*_TOKEN`, `*_PASSWORD`, `*_PWD`, …): `ADMIN_PWD` is
  now asked for hidden in the argument form too, and `SENTRY_DSN`, a public
  value, no longer is (I-247).
- The confirm question names every file the run writes: "Add these 5 variables
  to .env.example and .env?" — it named only `.env.example` while `.env` got the
  names too (I-247).
- **Stacks with PostgreSQL write PostgreSQL's `DATABASE_URL`.** `fastapi_ai`,
  `rust_high_perf` and `django_enterprise` (in `init --blueprint` and
  `add blueprint`) wrote `DATABASE_URL=https://example.com`, the framework's
  generic placeholder, because the first value seen won. A service's own
  default now wins over a framework's, in either order (I-250).
- Django's `DATABASE_URL` default is `sqlite:///db.sqlite3`, Django's own
  out-of-the-box database; it was `https://example.com` (N-21).
- **`add custom` writes `.gitignore` before the `.env` it creates.** Since
  0.10.3 the values go to `.env` only, and in a folder with no `.env` that file
  was created without `.gitignore`, so in a git repository the real values were
  committable (a warning was printed). It is now ignored first, as every other
  `add` flow and `init` do, and the dry run says what it will create (I-251).

#### Changed

- "No browser framework found in this project …" is printed only with `-v`.
  In a backend project it appeared on every add of a service with public
  values (Stripe, Sentry, Auth0 …). When a framework is found, the line about
  the copies is unchanged (N-22).

#### Documentation

- README: `-q` is not yet silent in the cloud commands (until CG-06), and
  `--path` records names in the nearest `.evnx.toml` at or above the folder.

## [0.10.3] - 2026-10-17

⚠️ **Why 0.10.3.** By `docs/RELEASING.md` this would be a minor bump: it changes
the output and exit codes of shipped commands and removes a flag. It is a patch
by decision, the convention set in 0.10.1: each review release ships as a
`0.10.x`, and **0.11.0 stays reserved for the first stable release** after the
command-by-command review, which is not finished (the per-command docs pass and
the issues still marked `KNOWN` in the demo locks remain).

ⓘ **This release is the cross-command pass.** 0.10.1 and 0.10.2 fixed one
command each. The reviews of the other commands found the same defects again
and again — files written world-readable, secrets printed or committed, exit
codes that meant different things, values truncated at ` #` — so this release
fixes them once, in shared modules every command now goes through, and then
fixes each command's remaining critical issues. Every changed output is in a
reviewed demo golden, and 34 demo checks across 8 commands fail on the released
0.10.2 — each names the issue it fixes.

### ⚠️ Breaking, at a glance

Each is explained in its section below.

- `diff --format patch` and `diff --interactive` print `<withheld>` instead of
  values; add `--show-values` to a script that applies the patch.
- `convert -o FILE` refuses an existing FILE without `--force`, and creates it 0600.
- Exit codes: 0 clean, 1 findings, 2 no verdict (`backup` and `restore` keep
  their own documented codes) — `sync --naming-policy error` is now 2,
  `migrate --to github-actions` exits 1 when an upload failed, an unknown
  `--format` is 2.
- The banner and notices are on stderr; stdout carries only what a command
  produces. `-q` prints nothing on success.
- `spec init --force` is gone (exit 2, pointing at the new `--merge`).
- `validate` asks a strong value of `*_PWD`, `*_APIKEY`, `*CREDENTIALS` and
  `PASSWD` names.
- `scan` reads every file in a folder; a scan of a large repository may read and
  find more. `--extensions` restores a list, and says so.
- `add custom` writes placeholders, not your values, into `.env.example`.
- `restore` sends a file it cannot fully parse to `.restored`.
- Library: see *Library* below; `commands::validate::checks::is_secret_shaped`
  was removed and several `run` functions changed signature.

### ⛔ Security — `diff` printed secrets

- **`diff --format patch` and `diff --interactive` print `<withheld>`** in place
  of values unless `--show-values` is given (I-071, DEC-G7). They printed every
  real value from `.env` — database passwords, API secrets — with no flag. With
  `--show-values` they print the exact values (a patch has to apply), and a
  warning on stderr says the output holds secrets.
  ⚠️ A script that saves `diff --format patch` and applies it must now add
  `--show-values`.
- **`--show-values` masks credentials inside values** (I-076, DEC-G9). It masked
  by the variable's name only, so `DATABASE_URL=postgres://admin:s3cr3t@db/app`
  printed the password. A URL now keeps its structure with the password masked
  (`postgres://admin:***@db/app`), and a token-shaped value is masked whole
  even under a harmless name — the same built-in rules `scan` uses. In `pretty`
  and `json`; without `--show-values` nothing about a value is shown, as before.

### ⛔ Security — `sync`'s "actual values" choices copied credentials into `.env.example`

- **The two interactive "actual values" choices of `sync` now refuse
  credentials** (I-113, DEC-S1), as `allow_actual` already did: "Yes, add with
  actual values" for an existing template, and "Actual values copied from .env"
  for a new one. A key whose value holds a credential — by the detectors `evnx
  scan` uses — gets its placeholder instead and is named in a warning; the other
  keys keep their real values. One `y` used to commit `sk_live_…` or a database
  password. A new template keeps the `.env`'s comments and order.
- `[AUDIT] actual values written to .env.example for: …` goes to stderr every
  time real values are written, not only with `--verbose`.

### ⛔ Security — `convert -o` wrote every secret world-readable

- **`convert -o FILE` creates FILE with mode 0600**, not the umask's 0644 (I-081).
  The file holds every value from `.env`.
- ⚠️ **An existing FILE is refused unless `--force`** (exit 2, nothing written).
  It used to be replaced in silence. A script that reruns `convert -o` must add
  `--force`. With it, the file is replaced atomically, keeps its mode, and evnx
  prints `Replaced FILE`; if that kept mode lets others read it, a warning names
  the `chmod` command (DEC-G5, DEC-G6).
- The input is never the output: `-o .env`, or a symlink or hard link to it, is
  refused even with `--force`. It used to replace `.env` with its own conversion.
- A symlinked FILE is written through to its target, and the link stays.
- A missing output directory says so in one line.

### ⛔ Security — files holding secrets were created readable by everyone

Every file evnx writes now goes through one writer (`core::safe_write`): written
to a temp file beside it and renamed into place, so a crash leaves the old file
or the new one, never half of either.

- **`template`**: the rendered file is created 0600 (it was 0644 while holding
  real values, I-130). `--output` naming the template or the env file — by path,
  symlink or hard link — is refused and nothing is written (it used to replace
  the template with real values, I-131). An existing output is replaced with
  `Replaced FILE` (I-132). New `--mode 0640` sets a mode on request.
  `--output -` prints the rendered text on stdout and writes no file; it used to
  write a file named `-` (DEC-T8).
- **`init` and `add`** create `.env` 0600 and `.env.example` 0644 (I-237). `doctor`
  no longer warns about the `.env` that `init` just made.
- **`backup`**: rotation of older backups happens only after the new one is on
  disk; a failure before then leaves your previous backup where it was (I-150).
  An existing directory at `--output` is refused and no longer renamed aside
  (part of I-146).
- **`restore`** replaces its output atomically; a crash could leave a half-written
  `.env` (I-151).

### ⛔ Fixed — `doctor --fix` reported repairs it had not made

- **`doctor --fix` checks again after every fix** (I-156, DEC-D1). With
  `.gitignore` reading `.env*` then `!.env`, it showed ✓ and exited 0 while git
  still committed `.env`. Now a problem that is still there after the fix is
  "not fixed", the exit is 1, and doctor stops offering `--fix` for it. A later
  `!.env` is your line: doctor reports it and does not edit it.
- **A committed `.env` is reported as tracked by git** (I-157, DEC-D2), with
  `git rm --cached .env` and a pointer to `evnx scan` — its values are already in
  the repository history. It used to say "NOT in .gitignore", which is false
  when `.gitignore` covers it. `--fix` never runs git.
- `--fix` prints one `Fixed:` line per change, on stderr (I-165): the
  `.gitignore` lines it added, and `.env mode 644 → 600`.
- `doctor --fix` writes its `.gitignore` lines under the same evnx section as
  `init` (I-168).
- **`template --gitignore` asks git** whether the output is ignored (I-139,
  DEC-T11). `*.yml` already covering `out.yml` no longer adds a redundant line;
  `out.yml` then `!out.yml` is no longer called "already in .gitignore"; a tracked
  output gets `git rm --cached` instead of a `.gitignore` line.
- One `.gitignore` writer for `init`, `add`, `doctor` and `template`; a `.gitignore`
  with CRLF line endings keeps them.

### Changed — exit codes mean the same thing in every command

0 is "ran, nothing to report", 1 is "ran, and the answer is no", 2 is "could
not run — no verdict". ⓘ `backup` and `restore` keep their own specific codes
(2–6, listed in their guides), unchanged. Four places broke that:

- **`sync --naming-policy error` exits 2, not 1** (I-116, DEC-S13). Under
  `--check`, 1 means "out of sync", so a refused variable name read as drift.
  The error now ends with the same "No verdict" line as every other command.
- **`diff --format` and `sync --check --format` refuse an unknown value** with
  exit 2 and the valid values (I-074). `diff --format xml` used to print the
  pretty report and exit 1, so a typo in a CI step quietly broke a JSON
  contract.
- **`migrate --to github-actions` exits 1 when an upload failed** (I-106). It
  listed "✗ 1 failed" and exited 0, so a step that migrated half its secrets
  passed. A run that cannot start (no token, GitHub unreachable) is still 2.
- `diff` and `sync --check` errors end with "No verdict: evnx did not finish"
  like every other command; `sync --check`'s own "evnx could not check:" line
  is replaced by the shared `Error:` line.

### Added — `migrate --to github-actions` runs unattended

- **`--yes` (`-y`) uploads without asking "Proceed with migration?"** (I-109).
  Without a terminal and without `--yes`, the upload now stops before contacting
  GitHub, exit 2, and names `--yes`; it used to fail with "not a terminal" after
  listing the repository's secrets, so it could not run in CI at all.
- `--yes` never replaces a secret that already exists: with neither
  `--overwrite` nor `--skip-existing` the run lists them and uploads nothing
  (exit 2).
- At a terminal both questions are answered on Enter, like every other yes/no
  prompt, and Esc cancels: "Cancelled. Nothing was uploaded."

### ⛔ Security — `add custom` put your values in `.env.example`

- **`evnx add custom NAME=value` writes a placeholder into `.env.example` and
  the value only into `.env`** (I-245, DEC-U8-1; numbered I-240 in #182). The
  value went into both, so `add custom STRIPE_SECRET_KEY=sk_live_…` put a live
  key in the committed file.
  Every name gets a placeholder (the same ones `sync` writes, such as
  `YOUR_KEY_HERE`), not only secret-looking ones. ⚠️ If `.env` does not exist
  it is created, mode 0600, so the value is not lost.
- A name given without a value gets the same placeholder in both files
  (`FEATURE_FLAG=YOUR_VALUE_HERE`, `STRIPE_SECRET_KEY=YOUR_KEY_HERE`). `.env`
  got `your_value_here` while `.env.example` got the uppercase one.
- The prompt for a value says where it goes — `Value for NAME (.env only;
  .env.example gets YOUR_KEY_HERE)`. It said "Example/placeholder value", true
  only before the fix above.

### ⛔ Security — `scan` did not read a `.pem` file in a folder

- **A folder scan reads every file** (I-047, DEC-U8-2). It read only files with
  an extension on a built-in list, so `config/id_rsa.pem` — a private key — or a
  live key in `app.swift` was never opened, and the scan said "No secrets
  detected" and exited 0.
- Binary files and files over 1024 KiB in a folder are skipped, and the scan
  says so: `skipped N file(s) …` on stderr, each file and why with `-v`, and a
  new `skipped` list (and `summary.files_skipped`) in `--format json` — added
  keys only. A file named on the command line is
  read whatever its size or extension, as before.
- ⚠️ **The old behaviour is opt-in and announced**: `--extensions env,yml,json`,
  or `[scan] extensions = ["env"]` in `.evnx.toml`. A run limited this way says
  `scanning only files ending in …` and where the list came from, and the
  config key is shown as an override. A CI scan of a large repository may read
  more files than before and find more.

### ⚠️ Breaking — `spec init --force` is gone; `--merge` replaces it

- **`evnx spec init --merge` adds only the variables `[vars]` does not declare
  yet** (I-178, DEC-SP3), and keeps every existing entry and the rest of
  `.evnx.toml` byte for byte. `--force` appended a second `[vars]` "to be merged
  by hand"; with any repeated name TOML refused the file, and every command
  that reads the config exited 2 until someone did. ⚠️ `--force` now exits 2
  with a pointer to `--merge`.
- **`spec init` never writes a `.evnx.toml` that does not parse** (I-179). An
  inline `vars = { … }` slipped past the old check and the append broke the
  file; now it is seen, and a write that would not parse is refused with the
  file left as it was.

### Fixed — `sync --check` without a `.env`, and the `evnx-sync` hook

- **With no `.env`, `sync --check` checks `.env.example` against the spec**
  (DEC-S4): every required `[vars]` name must be declared in the template —
  exit 1 names the ones that are not. CI, which has no `.env`, can now use
  `sync --check` as a gate. With no spec either there is nothing to compare:
  exit 2, `nothing to compare`. `--format json` adds `"compared_with": "spec"`
  in that case only.
- **New `--skip-without-env`**: with no `.env` and nothing to compare, skip
  (exit 0) and say so on stderr. For pre-commit hooks; not for CI.
- **The `evnx-sync` pre-commit hook works** (I-128, DEC-S15). It ran
  `evnx sync --direction forward --placeholder`, which with no terminal failed
  "not a terminal" on any drift and "file not found" on a clone with no `.env`
  — blocking every new contributor. It now runs
  `evnx sync --check --skip-without-env`: drift blocks the commit with the
  command that fixes it; a fresh clone commits. New optional hook
  `evnx-sync-fix` (`evnx sync --force --skip-without-env`) writes the missing
  names with placeholder values.

### Fixed — `sync --direction reverse` keeps the template's values

- **Reverse copies `.env.example`'s own values into `.env`** (I-115, DEC-S2),
  and generates a placeholder only where the template has none — through
  `--template-config`, which reverse used to ignore. `REDIS_URL=redis://localhost:6379`
  came back as `…/0`, `API_PORT=8080` as `8000`, `LOG_LEVEL=info` as
  `YOUR_VALUE_HERE`.

### Fixed — `doctor`, `init --from-source` and `init --detect`

- **`doctor` gives a verdict on a Pipenv or `poetry.lock`-only project**
  (I-175). It read `pyproject.toml` unconditionally and aborted: "No such file
  or directory", exit 2. It now reads whichever manifest exists, and only under
  `--verbose`, where the answer is used.
- **`init --from-source` no longer calls a variable the code reads "named
  nowhere in the source"** (I-239). `process.env.X` and `import.meta.env.X`
  were found, listed as already in the template, and in the same report listed
  as unused.
- **`init --detect` finds the database an `sqlx` project uses** (I-240). `sqlx`
  names no database itself — its features do — so an Axum + sqlx project got no
  database at all. Feature `postgres` proposes PostgreSQL and `mysql` proposes
  MySQL / MariaDB, shown as `sqlx (postgres)`; `sqlite`, or no database feature,
  proposes none and says so in one line.
- **`init --from-source` no longer proposes values the framework fills itself**
  (I-246). `import.meta.env.DEV`, `MODE`, `PROD`, `SSR`, `BASE_URL` (Vite) and
  `SITE`, `ASSETS_PREFIX` (Astro) were written into `.env.example` as variables
  to set. They are never proposed now, and a template that already lists one is
  not called unused.

### Changed — one secret-name rule, at two levels

- **`validate` asks a strong value of `*_PWD`, `*_APIKEY`, `*CREDENTIALS` and
  `PASSWD`** (F6, DEC-G14). It had its own name rule, and `ADMIN_PWD=123`,
  `STRIPE_APIKEY=123`, `CREDENTIALS=123` and `PASSWD=123` validated clean while
  `diff` and `scan` already treated those names as secrets. ⚠️ A `.env` that
  passed `validate` may now report `weak_secret` for one of them (exit 1).
  `--fix` still replaces a real value only with `--rotate-weak-secrets`.
- Unchanged, on purpose: `validate` still ignores a setting whose name merely
  contains a credential word (`AUTH_ENABLED`, `QUOTA_FREE_TOKENS`, `API_KEY_ID`,
  `SECRET_KEY_ROTATION_DAYS`) and the shell's `PWD`; masking, `scan` and `sync`
  still hide all of them. Both levels now live in `core::classify`.

### Fixed — `convert` and `cloud pull`

- **`convert` refuses names that become one name after renaming** (I-088,
  DEC-U8-3). With `db_host=a` and `DB_HOST=b`, `--transform uppercase` printed
  `{"DB_HOST":"b"}` and exited 0 — one value silently gone. Now exit 2, both
  names listed, nothing written.
- **`cloud pull --file -` writes to stdout** (I-244, DEC-U8-4), with the status
  lines on stderr. It wrote the plaintext to a file named `-` in the working
  directory.

### ⛔ Security — `cloud run`, and what an API token may do

- **`cloud run` refuses vault variables that make a program run other code**
  (I-228, DEC-CL1): `PATH`, `LD_*`, `DYLD_*`, `NODE_OPTIONS`, `BASH_ENV`,
  `PYTHONPATH`, `JAVA_TOOL_OPTIONS` and similar. Any name from the vault was
  injected, so anyone who could push to a vault could run code in every
  reader's process. Nothing runs; `--exclude` them, or pass
  `--allow-unsafe-names` if the vault is meant to set them.
- **`cloud run` no longer hands evnx's own settings to the child** (I-227):
  `EVNX_TOKEN`, `EVNX_PASSWORD`, `EVNX_SERVER` and the rest stay with evnx.
- **An API token can no longer delete a vault or a version, share, change a
  role, revoke or re-key** (I-220, DEC-VL1): refused before any request. The
  server refuses them too (evnx-server SV-1). Push, pull, run, list and members
  stay open to tokens — what CI needs.

### Fixed — `evnx org`, `vault` and `cloud`

- **`org delete --force` is the gate it says it is** (I-214, DEC-OR1): it sent
  `force: true` whenever seats were assigned, so `--yes` alone deleted an
  organisation with seat holders. Without `--force` that is now refused, naming
  the flag.
- `org create` checks the slug and name, and `org invite` the email, against the
  server's own rules before sending anything (I-215, I-216).
- `org remove`, `delete`, `leave` and `auth devices disavow` ask with the shared
  confirmation: piped `y` no longer confirms, and without a terminal they stop
  and name `--yes` (I-218).
- `org invites` shows `2026-10-20 09:00`, not the raw timestamp (I-219); every
  cloud command now formats times one way.
- `vault share` and `vault role` accept `--role Admin` (I-223).
- `cloud link <vault-id>` writes the vault's name, not `vault = "/"` (I-221).
- `cloud unlink` removes `.evnx.toml` when nothing else is left in it (I-224).
- `cloud status` reports an `EVNX_TOKEN` instead of "not signed in" (I-232).
- **`cloud export` refuses to write into a git repository** unless `-o` names the
  place or `--force` accepts it, and every export gets a `.gitignore` of `*`
  (I-230, DEC-CL6). The default `./evnx-export` is plaintext.

### Fixed — `evnx auth`

- **An API token can no longer change the master password, download the
  account's data or delete the account** (I-211, DEC-AU3). With `EVNX_TOKEN` set
  those three went to the server — the other account commands already refused
  locally. All of them now refuse before any request, with the same message.
- **`auth sessions revoke` needs at least 4 characters of a session id**
  (I-204, DEC-AU1). An empty target matched every session, so
  `evnx auth sessions revoke "$ID" -y` with `$ID` unset signed the machine out.
- **Revoking the session you are signed in with signs this machine out** (I-209):
  it said so but kept the dead login, so the next command failed instead.
- `auth status` says which credential it used (`using API token (from
  EVNX_TOKEN)` or `signed in on this machine`); `auth logout` with only
  `EVNX_TOKEN` says a token is ended with `evnx auth token revoke`, not "nothing
  to do" (I-212, DEC-AU10).
- Hints that named commands which do not run are fixed: `auth totp
  recovery-codes` (was `backup-codes`, I-202) and `auth sessions list` (was the
  group `auth sessions`, twice, I-208).
- `auth token list` lines its columns up by display width, so accented and CJK
  token names no longer push the columns out (I-207).

### ⛔ Security — cloud requests stay on the resource you named

- **Text you give a cloud command can no longer change which API resource it
  reaches** (I-217, DEC-OR2). It was pasted into request paths, so `evnx org
  uninvite "../members/u-bob"` sent `DELETE /orgs/<org>/members/u-bob` — removing
  a member instead of revoking an invite — and a value with a space, `?` or `#`
  became a query string. Every value is now encoded as one path segment, and
  `.`, `..` and empty values are refused before anything is sent: the URL
  standard collapses `..` (and `%2E%2E`) whatever the encoding.
- **`auth token create --expires-in-days` takes 1 to 3650** (I-205, I-210,
  DEC-AU2). `0` and `-5` created a token that had already expired. The server now
  enforces the same range.
- **`cloud audit --last` takes `1d` to `3650d` or `all`** (I-231, DEC-CL7). A huge
  value such as `9223372036854775807d` crashed the command (exit 101).
- `-y` now works as `--yes` on `auth rotate-master-password`, `org remove`,
  `org delete`, `org leave` and `cloud delete-version`, as it already did on every
  other command with `--yes` (I-213).

### ⛔ Security — the commands `migrate` prints ran parts of your values

- **vercel and azure put values in double quotes** (I-101). Running the printed
  commands emptied `$5`, replaced `$HOME` with your home folder, and **ran**
  `$(…)` and backticks inside a value. Every value is now single-quoted; vercel
  gets it through `printf '%s'` instead of `echo`, which also stops a trailing
  newline being stored.
- **aws escaped an apostrophe as `\'` inside single quotes** (I-094), which ends
  the string: the printed command was a syntax error, or ran the rest of the
  value. It is now written `'\''`.
- **Names are checked before anything is printed** (I-102, I-107).
  `--heroku-app`, `--vault-name`, `--secret-name`, `--aws-profile`,
  `--vercel-project`, `--project`, `--doppler-config`, `--infisical-env`,
  `--railway-project` and `--repo` were pasted into commands unvalidated, so
  `--heroku-app 'x;echo PWNED'` printed a second command. A name the platform
  cannot accept is refused (exit 2, naming the flag and the rule): Heroku app
  names 3–30 lowercase letters, digits and dashes; Key Vault names 3–24; AWS
  secret names `A-Za-z0-9/_+=.@-`; `--repo` must be `owner/repo`; the others
  allow letters, digits and `._-@+=:/`. Names that pass are still quoted.
- **`--from environment` needs `--include`** (I-103). It sent the whole process
  environment minus 14 system names — in CI, the runner's own tokens with it.
  Now it refuses without `--include`, and lists on stderr the names it will
  send.

### ⛔ Fixed — values written into `.env` files lost everything after ` #`

- **`sync` and `add custom` quote a value when it needs it** (I-114). They wrote
  `KEY=value` raw, so `APP_NAME="My App # prod"` came back as `My App` — the
  rest read as a comment — and `MSG=hello # world` as `hello`; leading and
  trailing spaces were lost too. One writer now serves `sync`, `add`, `init`'s
  schema output and `validate --fix`: plain values stay bare, a value with `$`
  or `\` goes in single quotes (literal in every dotenv reader), anything else
  in double quotes, and a line break is written as `\n` (`validate --fix` used
  to refuse one).
- **`restore` puts a valid `.env` back where it belongs** (I-145). Its "is this
  a `.env`?" check was a line heuristic that rejected `export A=1` and files with
  a PEM block, and wrote such backups to `.env.restored`. It now asks the parser
  every command reads `.env` with. `backup` no longer warns about those files.
  ⚠️ The other direction changed too: a file with a line the parser cannot read
  (up to a fifth of the lines used to be tolerated) now restores to `.restored`,
  the side that cannot overwrite a good `.env`.

### Changed — one placeholder rule, with the variable's name

`validate` and `scan` each kept their own list of placeholder values, and they
disagreed on 32 of 56 common values. Both now ask one rule, at one of two levels:
**Strict** for `validate` (a placeholder verdict lets `--fix` overwrite the
value) and **Lenient** for `scan` and display. The lists moved unchanged; what
changes for you:

- **`validate` reports more placeholders**: `API_KEY=dev`, `DB_PASSWORD=test`
  (a placeholder word under a secret name, DEC-G11), `*****` and AWS's
  documentation key `AKIAIOSFODNN7EXAMPLE` (DEC-G10). `ENVIRONMENT=development`
  and `MODE=test` are still real values.
- **`scan` treats `<set-me>`, `change-me`, `none`, `null` and an empty value as
  placeholders** (DEC-G10).
- `validate --fix` still never treats prefix forms such as `test_db_pass`,
  `example_value` or `abc123` as placeholders, so it never overwrites them
  (DEC-G13).

### Changed — symlinks and existing file modes

⚠️ **One rule now, in every command:** a symlink at the output is written
through to its target and the link stays, with `· wrote through LINK -> TARGET`;
an existing file keeps the mode you gave it (DEC-S6, DEC-S7, DEC-B7, DEC-G6).

- `sync` used to replace a symlinked `.env.example` with a plain file (I-122), and
  forced 0600 on a `.env` you had set to 0640 (I-123). A new `.env.example` from
  `sync` is now 0644 (it came out 0600 by accident).
- `backup` and `restore` refused a symlinked output; they now write through it.
- `restore` over an existing `.env` used to force it to 0600; it now keeps its
  mode. When a file that holds secrets is readable by other users, evnx warns
  and names `chmod 600 FILE` instead of changing it.

### Security — dependency

- `rustls` 0.23.45 → 0.23.46 (through `reqwest`, used by the cloud commands,
  `migrate --to github-actions` and `update`): RUSTSEC-2026-0346 (`Debug` output of
  client session values exposed TLS secrets, medium), -0347, -0348, -0349 (low).
  Landed in #170; this entry was missing there.

### Changed — what goes to stdout and what to stderr

⚠️ **Scripts that read stderr or stdout line by line should check this.**
Stdout carries what a command produces; notices about the run go to stderr. A
terminal shows both exactly as before.

- **The command banner is on stderr**, for every command (`  evnx sync  .env ↔
  .env.example`). `evnx spec init --stdout > spec.toml` now writes valid TOML;
  it used to start with the banner, which made the file unreadable by the next
  command (I-176). A script that captured stdout and looked for the banner must
  read stderr.
- **Warnings and errors printed by evnx (`! …`, `✗ …`) are on stderr**, with
  their detail lines: the permissions hint in `sync`, the `.gitignore` remedy and
  conflict list in `add`, the `.restored` fallback note in `restore`.
- `scan -q` no longer prints the banner (part of I-060).
- `cloud pull`, `push`, `run`, `history` and the other vault commands print
  "using <vault> from <file>" on stderr, and not at all under `-q` (I-226). It
  used to be the first line of stdout, ahead of the pulled file or the child's
  output.
- Not changed yet, and announced here one release ahead: success lines (`✓ …`),
  tips (`· …`) and "Next steps" stay on stdout in this release and are planned to
  move to stderr in a later one.

### Changed — `-q` is silent on success

`-q` now means what its help says: **nothing on success**; findings, warnings,
errors and data you asked for still print (I-007). A script that ran with `-q`
and read a success line must check the exit code instead.

- `diff` (no differences), `convert -o`, `scan` (clean), `doctor` (healthy),
  `backup`, `restore`, `cloud link` and `cloud unlink` print nothing on success.
  `backup` drops the "Important" reminder too (I-079, I-060, I-164, I-153).
- `doctor -q` with a finding prints the full report and exits 1, as before.
- `migrate -q` drops "Loaded N secrets" and "Next steps" (I-105). The
  destination's own intro lines stay until `--print-only` (I-111).
- `cloud status -q` and `auth status -q` print the answer only (server, account,
  status, token, vault): no heading, hints or Docs line.
- `restore -q --inspect` and `--dry-run` still print the backup information.
- The `-q` help text says this, instead of "Suppress non-essential output".

### Library

- New: `core::safe_write` (`write_private`, `write_shared`, `write_with_mode`,
  `same_file`, `report`, `Written`) and `core::permissions` (`is_private`,
  `make_private`, `mode`, `PRIVATE`, `SHARED`, `MODES_APPLY`) — the one way evnx
  writes files (C-04).
- `core::safe_write::stage_private` and `Staged::commit`: prepare a write, do
  something else (backup rotates), then make it visible.
- `commands::template::run_with` adds the output's file mode; `run` is unchanged.
- `utils::write_secure` is deprecated in favour of `core::safe_write::write_private`.
- New: `core::classify` (`is_secret_shaped`, `is_sensitive_key`, `holds_secret`,
  `url_password`) and `core::mask` (`mask`, `disclose`, `Disclosure`, `MASK`,
  `WITHHELD`) — one answer to "is this a secret" and one way to show it (C-05).
- New: `core::gitignore::{is_protected, exposure, Exposure, append_entries}`.
  `env_file_is_protected` now delegates to `is_protected`. Deprecated:
  `utils::git::{is_in_gitignore, add_to_gitignore}` and
  `utils::file_ops::append_if_missing` (text matching; no callers left).
- `core::classify::{is_placeholder, Strictness}`: the one placeholder rule.
  `utils::patterns::is_placeholder(value)` now asks it (Lenient, no key) and
  answers as before except for DEC-G10. ⚠️ `commands::validate::checks::is_placeholder`
  now takes the variable's name: `is_placeholder(name, value)`.
- `commands::convert::ConvertConfig` has a new public field `force` (and
  `ConfigBuilder::force`). Code that builds the struct literally must add it;
  the builder and `Default` are unaffected.
- `utils::ui::print_header_stderr` is deprecated: `print_header` writes to stderr
  now, and both are hidden by `-q`. New: `utils::ui::warning_detail`.
- `utils::ui::warning` and `utils::ui::error` write to stderr.
- New: `core::verdict` (`EXIT_OK`, `EXIT_FINDINGS`, `EXIT_ERROR`, `Verdict`,
  `finish`, `no_verdict`, `Stage`) — the exit-code contract (C-04).
  ⚠️ `commands::sync::run` and `commands::migrate::run` return
  `Result<Verdict>` instead of `Result<()>` and no longer exit the process;
  `sync::EXIT_*` are now aliases of the `core::verdict` constants.
- New: `utils::prompt::NoTerminal`, the typed error `require_terminal` and
  `require_terminal_or` return (same message as before).
- `commands::migrate::MigrateArgs` and `MigrationOptions` have a new public
  field `yes`. `MigrationOptions` literals with `..Default::default()` are
  unaffected; a full `MigrateArgs` literal must add it.
- New: `core::envfile` (`quote`, `line`, `is_dotenv`, `count_vars`) — the one
  way evnx writes a `.env` line and decides whether text is a `.env` (C-01).
  `utils::looks_like_dotenv` and `utils::count_dotenv_vars` now ask it.
- New: `core::shell` (`quote`, `word`, `assignment`), the one way evnx writes a
  shell word (A-16); `formats::quoting::shell_single` now asks it.
  `core::args` (`check`, `check_opt`, `Name`) checks names (A-17).
  `core::envsource` (`SKIP`, `is_skipped`, `require_include`, `read`) reads the
  environment (A-18); `migrate::sources::is_system_variable` asks it.
- New (U7, C-09): `cloud::client::api_path` builds every cloud request path;
  `Client::require_user_session` and `Client::require_credential` are the one
  credential guard (the five `require_login` copies delegate; `vault::require_session`
  is gone); `core::args::{MAX_DAYS, parse_days, days_before}`;
  `utils::prompt::confirm`; `core::envsource::{UNSAFE_NAMES, UNSAFE_PREFIXES,
  is_unsafe_name, is_evnx_own}`.
- New: `cloud::when` (one timestamp format), `core::args::{Name::OrgSlug,
  check_email}`, `core::gitignore::in_work_tree`, `cloud run --allow-unsafe-names`.
- U8: ⚠️ `commands::validate::checks::is_secret_shaped` is removed — use
  `core::classify::is_secret_name(key, Strictness::Strict)`; the Lenient level
  is what `is_sensitive_key` answers. `commands::scan::run` takes a trailing
  `extensions: Option<(Vec<String>, &str)>`, `commands::sync::run` a trailing
  `skip_without_env: bool`, and `commands::spec::run` a `merge: bool` before
  `force`. New: `scan::filters::{Collected, MAX_WALK_BYTES}`,
  `FileFilter::{with_extensions, extensions, collect}`,
  `ScanRunner::with_extensions`; `ScanResults::skipped` and
  `Summary::files_skipped`; `core::config::ScanPolicy::extensions`.

### Fixed

- **`scan` and `init --from-source` walk folders in name order.** They followed
  the order the filesystem returns, which differs between machines, so the same
  project printed a different `scanning …` line and findings order (including in
  JSON and SARIF) in CI than on a laptop, and `init --from-source` could report a
  variable at a different file (I-243).

### Tests

- The training demos for `sync`, `template`, `convert`, `diff`, `doctor`,
  `migrate`, `spec`, `scan`, `validate`, `init` and `backup`/`restore` run in CI
  scene by scene (`tests/<cmd>_runner.rs`, 140 scenes). Each scene must match
  `tests/golden/demos/<cmd>/<scene>.txt`, and a check marked `KNOWN` that flips
  fails the test until its runner line is changed on purpose. Linux only.
- `tests/backup_format_lock.rs`: backups made by 0.10.0 and 0.10.2 must keep
  restoring byte for byte. The key file there is a published test passphrase.
- `tests/spec_golden.rs` pins the `[vars]` block `spec init --stdout` prints;
  `spec_integration` parses that stdout as TOML (T-SP-20).
- `scripts/behaviour-lock.sh <cmd> [old] [new]` runs a demo twice, or with two
  binaries, and lists every line that moved.
- `tests/convert_output.rs` (8 tests) pins how `convert -o` writes: mode, refusal
  without `--force`, same file by path/symlink/hard link, write-through, `-q`.
- `tests/template_output.rs` (9), `tests/env_modes.rs` (4, T-INIT-27), a sync
  symlink test and backup/sync unit tests pin the writer's rules per command.
- `tests/doctor_gitignore.rs` (5) pins I-156, I-157, DEC-D1, DEC-D2 and JSON
  under `--fix`; three template tests pin I-139; `core::gitignore` gains unit
  tests against a real git repository and a CRLF file.
- `tests/diff_values.rs` (4) pins I-071 and I-076; `core::classify` and
  `core::mask` have unit tests (URL structure, no prefix, UTF-8).
- `tests/sync_pty.rs` (2) drives both "actual values" choices through a real
  terminal (I-113).
- `tests/architecture.rs` (T-SHARE-01): `core` imports no command, and no
  placeholder or mask function outside `core` decides on its own.
  `tests/validate_placeholders.rs` pins DEC-G11 end to end; `core::classify`
  unit tests pin DEC-G10, G11 and G13 at both levels.
- `tests/quiet_walk.rs` (T-SHARE-60) reads every command from `evnx commands
  --json`: each one has a `-q` success case that must print nothing, or a stated
  reason it has none. A new command fails the test until it is classified.
- `tests/exit_verdicts.rs` (6) pins I-116 and I-074; `tests/migrate_exit.rs`
  (2, Unix) drives `migrate --to github-actions` against a local mock of the
  GitHub API and pins I-106; `tests/architecture.rs` adds that `sync` and
  `migrate` never call `process::exit` themselves.
- `tests/migrate_exit.rs` adds I-109 (no terminal without and with `--yes`,
  existing secrets under `--yes`, Esc at the confirmation) and T-MIG-28
  (`--skip-existing`), all against the mock GitHub API.
- `tests/env_writer.rs` (5) pins I-114 for `sync` and `add custom` and I-145 for
  `restore`; `core::envfile` round-trips 24 awkward values (CRLF, PEM, `$NAME`
  next to a defined variable, mixed quotes) through the real parser;
  `tests/architecture.rs` refuses a raw `KEY=value` write in sync, add or schema.
- `tests/migrate_quoting.rs` (8, Unix) runs the printed commands of aws, azure,
  vercel, heroku, doppler, infisical and railway through `sh` with stub tools and
  checks each of 10 values arrives exactly and nothing runs (T-MIG-01..04, 07);
  names refused and accepted (T-MIG-09, 32); `--from environment` (T-MIG-17,
  18). `core::shell` unit test feeds 15 values through `sh` (T-SHARE-11).
- `tests/cloud_inputs.rs` (3): token lifetime, audit window and `-y` on every
  `--yes` (T-SHARE-52), each refused with no request. `api_path` is tested against
  what `reqwest::Url` really sends; `tests/architecture.rs` refuses a hand-built
  `/api/v1` path in `src/cloud` and a credential check outside `Client`.
- `tests/cloud_auth.rs` (5): T-SHARE-51 (8 account commands refuse a token with
  no request), I-204, I-209 (a real stored login is removed), DEC-AU10 for
  status and logout. `tests/quoted_commands.rs` (T-SHARE-49): every
  `` `evnx …` `` quoted in `src/` is a real command, not a bare group, with real
  flags — it catches I-202 and both I-208 on the old source and nothing else.
- `tests/add_custom_example.rs` (3): I-245 with and without `.env`, and a rerun is
  not a conflict; `tests/convert_output.rs` adds I-088; `cloud::sync` unit test for
  `--file -` (I-244, also checked against a local server).
- `tests/scan_walk.rs` (5): I-047 — a `.pem` and a `.swift` file are read,
  binary and over-size files are skipped and named, the list is opt-in from the
  flag and from `.evnx.toml` and announced either way, a named file is always
  read. The scan demo's `KNOWN I-047` line is flipped to `FIXED`.
- `tests/secret_names.rs` (3): F6 — validate checks the four credential names
  of U3's eight (red first), leaves the other four and `PWD` alone, and masking
  stays lenient; `core::classify` unit test for all eight at both levels; the
  one-definition guard now covers the secret-name rules (red first: it found
  both copies).
- `tests/init_integration.rs`: two more tests compared whole `.env.example`
  files including the minute-stamped `# Generated by` footer and failed on the
  Windows runner when the runs straddled a minute (T-074, missed by its first
  fix). Both now use `without_generated_stamp`.
- U8d: `tests/sync_reverse_values.rs` (5, I-115, T-SYNC-35),
  `tests/sync_check_without_env.rs` (10: DEC-S4, DEC-U8-5, and T-SYNC-51 reading
  the shipped `.pre-commit-hooks.yaml`), `tests/doctor_python.rs` (3, I-175),
  `tests/spec_merge.rs` (5, I-178, I-179), and an `init::source` unit test for
  I-239 (T-INIT-29), `init::detect` unit tests for I-240 (T-INIT-30) and an
  `init::source` unit test for I-246 — each red first. Demo scenes flipped from
  `KNOWN` to `FIXED`: sync S4 and S10, doctor DR10, spec SP3 and SP4.
- `tests/migrate_exit.rs`: `t_i109_esc_at_the_confirmation_uploads_nothing` sent
  Esc and Enter together and hung on a slow CI runner — the race #156 fixed
  elsewhere (the two bytes read as one escape sequence, the Enter lost). It now
  uses `cancel_yes_no`; 20 of 20 runs passed with every core loaded.
- `tests/cloud_org.rs` (5), `tests/cloud_vault.rs` (3), `tests/cloud_cloud.rs` (4):
  every Part D fix against a mock server, refusals with zero requests; the
  architecture guard now reads the path text, after six multi-line hand-built
  paths had passed it.

## [0.10.2] - 2026-10-14

⚠️ **Why 0.10.2.** As 0.10.1 explains, each reviewed command ships as its own
`0.10.x` and 0.11.0 is reserved for the first stable release. This one is
**`evnx add`**: every issue from its review, re-verified against the shipped
0.10.1 binary, plus one parser fix that every command benefits from.

ⓘ **Library API.** Unlike 0.10.1, this patch release changes evnx's public
library surface (see *Library* below). crates.io lists no crate that depends on
evnx, so nobody is known to be affected; it is stated so that nobody is
surprised.

### ⚠️ Breaking

**Yes/no questions in `evnx add` answer on Enter**, as in `evnx init` since
0.10.1. Type `y` or `n` and press Enter; Enter alone takes the default. Before,
the `y` answered at once and the Enter after it silently answered the next
question.

**`evnx add custom` asks less.** Per variable: name, value, and one `More
options? (description, category, required)`; an empty name finishes. `Add
another variable?` and the separate description and category questions are
gone, and the category list starts on `None`. Scripts should use the new
argument form instead (below).

### ⛔ Fixed — adding a variable again replaced your real value

`evnx add` appended every name every time. A second `add service redis` wrote
`REDIS_URL` twice into `.env.example` and `.env` and still said "Added 5
variables". Because dotenv uses the **last** assignment, the placeholder
appended to `.env` silently replaced the value you had set, so the app read
`redis://localhost` instead of your server. `evnx init --from-source` did the
same through the same code. Now each name is checked in each file:

- a name a file already has is **skipped** in that file;
- a name `.env.example` has with a **different value** is kept, listed, and
  not added to `.env` either;
- `.env` catches up with names `.env.example` already had.

The result says what happened: `Added 4 variables for PostgreSQL, skipped 2
already present`, or `Nothing to add`. Values in `.env` are never compared or
printed.

### Added

- **`evnx add custom NAME=value …`**: your own variables as arguments, with
  `--desc`, `--category` and `--required` for all of them. Works without a
  terminal under `--yes`, so scripts, CI and agents can use it. A name alone
  gets a placeholder; a secret-looking one (`*_SECRET`, `*_TOKEN`, `*_KEY`, …),
  in a terminal, is asked for without echo instead. Every name is checked
  before anything is written.
- **`evnx add --list`**: every id `add` takes, the same catalogue as `init
  --list-components`, plus the blueprints. Leave the id out
  (`evnx add blueprint`) to pick one in a terminal.
- **`--dry-run`** on every `add` subcommand: what would be added to each file,
  skipped and kept, and whether `.env` would be created. Writes nothing; needs
  no terminal.
- **`--json`** (with `--yes` or `--dry-run`): one document on stdout, with
  `added`, `skipped`, `conflicts`, `env_added`, `env_created`,
  `env_committable`, `written`, `dry_run`. Names only, and `.env.example`
  values for conflicts; nothing from `.env`.
- **`evnx add framework nextjs`** works: `--language` is optional (framework
  ids are unique). When given, it is checked, and a mismatch names the right
  language.
- **One id space**: `add service` and `add framework` take any catalogue id and
  say what it is (`vercel is an infra component; adding it.`). `evnx add infra`
  is a new alias of `add service`.
- **Browser copies in `add service`**: in a Vite, Next.js, SvelteKit, Nuxt or
  Laravel project (read from `package.json`, as `init --detect` reads it), the
  public values get their prefixed copy, as `init --with` writes them:
  `add service supabase` in a Vite project adds `VITE_SUPABASE_URL`.
- Esc cancels any `evnx add` confirmation or menu without writing anything
  (exit 0); at a yes/no question, Esc then Enter.

### Changed

- With no `.env`, `evnx add` creates one from `.env.example`, as `init` does:
  `.gitignore` first, asking in a terminal and not under `--yes`.
- `--yes` never shows the preview, in any `add` subcommand (`framework` and
  `blueprint` used to); `-q` leaves only warnings, conflicts and errors.
- The preview lists framework, service, infra in a fixed order (also `init`).

### Fixed

- **All commands: a bare `$NAME` in a `.env` value kept the character after
  it out.** `URL=$BASE/api` read as `http://localhostapi`, `$B:8080` as
  `app8080`, in `convert`, `template`, `validate`, `scan`, `diff`, `sync` and
  `migrate`. `${NAME}` was always correct.
- `evnx add custom`: a category with no description commented the variable out
  (`# [Application] NAME=value`) while reporting it added.
- A file `add` cannot write stops the run before anything is written; a
  read-only `.env` used to leave `.env.example` already appended. The error
  names the file.
- Without a terminal and without `--yes`, `add` says to add `--yes` (or, for
  `add custom`, to pass the variables as arguments) instead of `IO error: not a
  terminal: not a terminal`, and prints no preview first. Exit code still 2.
- "Next steps" no longer follows "Aborted.".
- Appended lines follow the file's line endings, so a CRLF `.env.example` no
  longer comes back mixed.
- Wording: `1 variable`, `1 conflict`; `-v` no longer mentions "TODO
  placeholders", which `add` stopped writing in 0.5.0.

### Library

- Removed: `commands::add::shared::{AppendMode, detect_conflicts,
  append_to_env_files}`. Use `commands::add::shared::{plan, apply}`.
- Changed: `commands::add::shared::Conflict` has no `existing_line`;
  `commands::add::run` takes `(Option<AddTarget>, add::Options)`; the
  subcommand handlers take a `shared::Mode`.
- Changed: `AddTarget` (re-exported as `evnx::AddTarget`): ids are
  `Option<String>`, `Framework.language` is `Option<String>`, and `Custom` has
  fields (`vars`, `desc`, `category`, `required`). `Commands::Add` gained
  `list`, `dry_run` and `json`.
- Added: `utils::prompt::{yes_no, require_terminal, require_terminal_or}`
  (moved from `init`, which re-exports them internally).

### Tests

`tests/support/` is a shared module for integration tests (temp projects, a
real isolated git repository, snapshot normalising, the pty driver).
`tests/add_golden.rs` pins what `add` writes byte for byte, and
`tests/add_runner.rs` runs the training demo's scenes in CI.

## [0.10.1] - 2026-10-13

⚠️ **Why 0.10.1 and not 0.11.0.** By the rule in `docs/RELEASING.md` this would
be a minor bump: it adds features (component aliases, browser variables, `-p`)
and changes the output of a shipped command (`init`). It is a patch by decision:
from 0.10.1 each reviewed command ships as its own `0.10.x` release (`init` here,
`add` next), and **0.11.0 is reserved as the first stable release** after the
command-by-command review. The breaking changes are few and listed first. The
library API only gained items (`schema::format_addition_from`,
`schema::component::{ALIASES, canonical, CLIENT_PREFIX, CLIENT_SAFE}`,
`utils::ui::{set_quiet, is_quiet, say}`, `utils::term`); no reachable public item
was removed or changed its signature, so a crate depending on `evnx = "0.10"`
still compiles.

ⓘ **This release is mainly `evnx init`.** Every issue found by re-verifying the
0.10.0 review against the shipped binary is fixed here, plus three behaviours
shared by every command: `-q`, a closed pipe, and Ctrl-C at a prompt. It also
carries the Windows fixes for `scan` and `doctor` listed under Fixed.

### ⚠️ Breaking

**`evnx init --from-source --force` is now an error** (exit 2, `the argument
'--from-source' cannot be used with '--force'`). `--force` never had an effect
there, because `--from-source` only appends. Drop the flag.

**The `evnx init` start menu pre-selects Blank**, where it pre-selected
Blueprint. Enter, Enter used to write a 27-variable T3 stack into whatever
directory you were in. Press Down once for Blueprint.

**Yes/no questions in `evnx init` answer on Enter.** Type `y` or `n` (or `yes` /
`no`) and press Enter; Enter alone takes the default. Before, the `y` answered
at once and the Enter typed after it answered the *next* question with its
default, unseen: `y⏎` at "Generate .env files?" silently answered "Overwrite
it?" with No, so the stack you asked for was never written.

**All commands: a closed stdout exits 141, quietly.** `evnx … | head` used to
end with `thread 'main' panicked … Broken pipe` and exit 101. ⓘ Only a closed
pipe is affected: SIGPIPE handling is unchanged, so a write to a closed network
socket is still reported as an error, and so is every other failure.

### ⛔ Security — `init` could leave `.env` without its `.gitignore` rule

`init` wrote `.env`, printed "Created .env from template", and only then
updated `.gitignore`. With stdout closed early (`evnx init … | head -n 3`) that
print panicked, `.gitignore` was never written, and a `.env` that git would
commit was left on disk: 4 to 33% of runs on 0.10.0. `init` now writes
`.gitignore` before any env file and prints only after every write. The lines
printed, and their order, are unchanged.

It also warns `.env is still not ignored` when a later line in `.gitignore`
(such as `!.env`) re-includes it. It checks with git, and never edits your file.

### Added

- **Browser variables.** For Vite, Next.js, SvelteKit, Nuxt and Laravel stacks,
  `init` adds a prefixed copy (`VITE_`, `NEXT_PUBLIC_`, `PUBLIC_`,
  `NUXT_PUBLIC_`) of each service value designed to be public: the Supabase URL
  and anon key, the Firebase web config, the Auth0 domain, client ID and
  audience, the Clerk publishable key, the Google OAuth client ID, the Sentry
  DSN, the Stripe publishable key, the Razorpay key ID and the Cloudinary cloud
  name. A Vite + Supabase stack now gets `VITE_SUPABASE_URL` next to
  `SUPABASE_URL`. Additive only: nothing is removed, and secrets are never
  copied. `evnx add blueprint` writes the same.
- **Component aliases**: `postgres`, `pg`, `mysql`, `mariadb`, `mongo`,
  `express`, `fastify`, `fastapi`, `flask`, `axum`, `actix`, `gin`, `echo`,
  `next`, `k8s`. They write exactly what the full id writes, and work in
  `init --with`, `add service`, `add framework` and `spec init --with` (the
  `spec --help` example `--with django,postgres,redis` now works).
- **Typo suggestions** for unknown components and blueprints: `supabse` →
  `Did you mean: supabase`, `t3modern` → `t3_modern`. Existing hints are
  unchanged.
- **`.env` from a template you keep.** Answer "no" to "Overwrite it?" and `init`
  offers to create `.env` as a copy of your `.env.example`. `--from-source` on a
  project with a template but no `.env` creates it too (asking first unless
  `--yes`), and writes the `.gitignore` rules. An existing `.env` is never
  replaced.
- `-p` as the short form of `init --path`, as `evnx add` has.
- `--detect` recognises more packages: `@clerk/react` (and the deprecated
  `@clerk/clerk-react`), `@clerk/react-router`, `@clerk/remix`, `@clerk/astro`,
  `@clerk/express`, `@clerk/backend`, `@sentry/react`, `@sentry/browser`,
  `@sentry/vue`, `@sentry/sveltekit`, `@supabase/ssr`. `@stripe/stripe-js` is
  deliberately not recognised: it is the browser SDK, and the Stripe component
  carries a secret key.
- Esc or `q` cancels any `init` prompt without writing anything (exit 0).

### Changed

- **`-q/--quiet` is silent on success, for every command.** Headers, success
  lines, tips, "Next steps" and the docs hint are suppressed. Errors, warnings,
  findings and data output (`convert`, `spec --stdout`) still print, and exit
  codes are unchanged. Without `-q`, output is unchanged.
- `init --from-source` recognises `import.meta.env.X` and `import.meta.env["X"]`
  (Vite, Astro, SvelteKit), `Deno.env.get("X")`, `Bun.env.X` and `Bun.env["X"]`,
  and scans `.mts`, `.cts`, `.vue`, `.svelte` and `.astro` files. Component
  files are read for direct access only, so a label in the markup is never
  proposed. Re-running it may append newly found names.
- `init --from-source` no longer follows directory symlinks (it says how many it
  skipped), and warns when it stops at 5,000 files, after which it calls
  nothing unused.
- Generated files have one `Authentication` section: `NEXTAUTH_SECRET` no longer
  sits under a separate `Auth` heading. No variable or value changes.
- Appends by `init --from-source` are stamped `# Added by evnx init
  --from-source` (they said `evnx add`). Library: `format_addition_from(vars,
  origin)` is new; `format_addition` is unchanged.

### Fixed

- **`init`: no "Next steps" after an abort**, and no "✓ Created .env.example"
  after you chose to keep your own template. Both told you to edit a `.env` that
  did not exist.
- **`init` without a terminal** says which flags to use (`--yes`, `--blueprint`,
  `--with`, `--detect`) instead of `IO error: not a terminal: not a terminal`.
  `--with` and `--blueprint` without `--yes` say to add `--yes`. Exit code
  still 2.
- Ctrl-C at a prompt no longer leaves the terminal cursor hidden (Unix).
- `init` wording: `Created .env.example (no variables yet)` instead of "empty";
  `1 component`; one colon after prompts; `PHP`; infrastructure shown by name
  (`AWS (Advanced)`) rather than id; `Nothing detected in this project` instead
  of an empty list.
- Removed an unreachable Spring Boot detection row: `pom.xml` and Gradle files
  are not read. Name the stack with `--with spring_boot`.

#### ⛔ `scan` emitted Windows path separators into machine-readable output

Three outputs that other programs parse carried `.\.env` instead of `./.env`
on Windows, and each one broke differently:

- **SARIF `artifactLocation.uri`** is specified as a URI, which uses `/`.
  GitHub code scanning could not associate the alert with a file in the
  repository, so it attached to nothing.
- **GitHub Actions annotations** (`::error file=…`) are matched against
  repository paths. `evnx-action` on a windows runner reported findings that
  annotated no file.
- **SARIF `partialFingerprints`** is the *identity* of a finding across runs —
  it exists so that inserting a line above a secret does not close one alert
  and open another. ⚠️ With a platform-dependent separator inside it, the same
  secret in the same file had a different identity depending on which runner
  scanned it, so a matrix build duplicated every alert and a dismissal made on
  one platform was lost on the other. That is precisely the failure the
  fingerprint was added to prevent.

ⓘ Normalisation is Windows-only. `\` is reserved in a Windows filename so the
rewrite is lossless there; on Unix it is an ordinary character and a file
really can be called `weird\name.env`, where rewriting it would report the
wrong path.

#### ⛔ `--exclude` glob patterns were inert on Windows

`--exclude "fixtures/**"` excluded nothing. `glob::Pattern` treats `/` as its
only separator, so it could never match the `.\fixtures\.env` the walker
produces, and the leading `.\` defeated the `./` prefix strip as well.

⚠️ This is the branch the previous release's exclusion fix missed. That one
corrected the hardcoded directory list and the plain-substring patterns and
left globs untouched — so `--exclude` appeared to work, and silently did not.

ⓘ The substring branch is narrowed in the same change. It previously matched
both the raw path and a normalised copy on *every* platform, which widened Unix
by accident: a file genuinely named `a\b` began matching `--exclude a/b`. For a
scanner an over-exclusion is a **silent miss** — the file is never read and the
output still says no secrets were detected.

#### ⚠️ `doctor` on Windows reports file permissions as skipped

Unchanged behaviour, now pinned by a test. File modes are a Unix concept, so
the check reports `info` / "Skipped: Windows platform" rather than a warning.
The assertion exists so the check cannot quietly disappear from the report
while the summary counts still add up.

#### ⛔ `scan`'s directory exclusions never fired on Windows

`.git`, `node_modules`, `target`, `dist` and `build` were scanned in full on
every Windows machine, and had been since the exclusions were written.

They were forward-slash substrings — `"node_modules/"` — tested with
`path.to_string_lossy().contains(…)`. On Windows that string is
`node_modules\pkg\.env`, so not one of the five ever matched. Directories are
now matched **by path component**, which lets the platform's own path parser
handle separators instead of comparing a `/` pattern against a `\` string.

ⓘ The direction matters: it over-scanned, so no secret was ever missed because
of this. What users got was a slow walk of `node_modules` and a flood of
findings from lockfile hashes and vendored fixtures — which is its own way to
teach someone the tool cries wolf.

Two smaller defects in the same comparison, both found while fixing it:

- **A directory whose name *ended with* an excluded one was also skipped** —
  `contains("dist/")` is true for `redist/`, `contains("target/")` for
  `my_target/`, `contains("build/")` for `prebuild/`. All silently excluded
  from every scan, on every platform. ⚠️ Note the shape: the extra text has to
  come *before* the name, so `my-node_modules-notes/` was never affected.
- **`.env.example` was a substring, not a file name**, so `.env.example.bak`
  and `my.env.example-notes` were excluded too. A copy of a template with a
  real key pasted into it is exactly what should be read.

Your own `--exclude` patterns are also now matched against the path with
separators normalised, as well as the path as written — so `--exclude
node_modules/`, the spelling `.gitignore` and every tutorial use, works on
Windows. ⓘ Trying both spellings can only *add* a match for a pattern you
typed on purpose, so no existing exclusion changes meaning.

⚠️ **CI now runs this module's tests on `windows-latest`.** Nothing in the repo
had ever run a test on Windows, which is why a Windows-only defect could ship;
a note in the tracker claimed otherwise. It is scoped to the module the fix
touches — the other 786 tests have still never executed there, and finding out
what they do is a separate task rather than something to discover inside a
bug-fix.

## [0.10.0] - 2026-10-10

### ⚠️ Four dependencies that were compiled for nothing

Each verified by building, not by reading the manifest:

- **`serde_json` in `[build-dependencies]`** — and there is no `build.rs`.
  Cargo reports the crate's build-script target as `NONE`, so this was fetched
  and compiled on every build of every install, for a script that does not
  exist. ⓘ The `[dependencies]` and `[dev-dependencies]` entries are real and
  untouched.
- **`dotenvy`** and **`console`** — zero code references. `console` is still
  in the tree through `dialoguer` and `indicatif`; only the redundant direct
  declaration is gone.
- **`rand`** — a direct optional dependency of the `backup` feature, and
  `cargo check --features backup` succeeds without it. The randomness that
  feature actually uses comes from `aes_gcm::aead::OsRng` and `getrandom`.

`chacha20`, `dotenvy` and `rand` leave the dependency tree. `src/utils/selection.rs`
is removed too — it was **0 bytes** and declared in no `mod`.

ⓘ Verified against all seven feature combinations — default, `net`, `migrate`,
`backup`, `cloud`, `full`, `--all-features` — before and after each removal,
one at a time so a failure would name its own cause.

### ⚠️ `rust-version = "1.85"` was a promise nothing checked

CI now has an MSRV job pinned to 1.85.0, running
`cargo check --all-features --all-targets`.

The floor held when measured — this does not fix a break, it stops one
happening quietly. A dependency bump can raise the real minimum at any time,
and without this the first person to find out is a user on 1.85 getting an
error from a crate they have never heard of.

ⓘ `--all-targets` so tests and benches are covered: a dev-dependency raising
the floor breaks `cargo test` for the same people.


⚠️ **Why 0.10.0 and not 0.9.1.** Three new commands (`cloud audit`, `cloud
diff`, `cloud watch`) and two changes to the output of commands that already
shipped — `diff --format json` lost its `*_redacted` fields, and `scan` now
reports credential classes it did not before. In `0.x` a feature is a minor
bump, and a change to the output of a shipped command is a compatibility
change, which is also a minor bump.

ⓘ **This is the release every security fix from the 2026-10-07 review has
been held for.** S1–S5 plus the external review's A1, B1, C5, S7, S8 and C3.
Anyone on 0.9.0 or earlier is running at least four known defects, two of
which leak credentials.

### ⛔ Security — `validate --fix` overwrote working credentials

A user read the source and reported six defects. Four were real. This is the
first of them.

`evnx validate --fix` replaced a **real** credential with random hex, printed
the one it replaced to stdout, wrote no backup, and reported `✓ All checks
passed`:

```text
DATABASE_PASSWORD="p@ss word#1"  →  DATABASE_PASSWORD=ad0da713…c508
  • DATABASE_PASSWORD: "p@ss word#1" → ad0da713…
  ✓ All checks passed                                            exit 0
```

It also rewrote **every** line in the file for a single repair, because it
looked each key up in the whole parsed map rather than in the set of fixes. So
quoting, trailing comments and `export ` prefixes were lost — and the first of
those is not cosmetic:

```text
QUOTED="has spaces and #hash"   →   QUOTED=has spaces and #hash

$ . ./.env
./.env: line 1: spaces: command not found
$ echo "[$QUOTED]"
[]
```

**What changed**

- `--fix` repairs a weak secret **only when the value is a placeholder**. The
  check judges length and wording; it cannot tell a placeholder nobody filled
  in from the real password, short because someone chose a short one — and the
  second is the common case, because shortness is what trips it. The finding
  still fires, with advice to rotate the credential where it is issued.
- **`--rotate-weak-secrets`** (new) does it deliberately, for when nothing
  outside the file holds the value.
- A line whose key was not repaired is **copied byte for byte**.
- A value evnx writes is quoted when it would not survive being read back, and
  a value containing a line break is refused rather than truncated.
- **`.env.bak`** is written before anything is touched, and never clobbers an
  earlier one (`.env.bak`, `.env.bak.2`, …).
- The replaced value is withheld for a credential-shaped variable that held a
  real value — in the struct, not the printer, because `--format json`
  serialises it. `old_value_withheld: true` distinguishes "withheld" from "the
  variable was added".

### ⛔ Security — `diff --format json` printed secret values

The defect the GitHub Action leaked through. The action is forced to use
`--format json`, because `diff`'s exit code is unusable for CI.

`DiffItem` held the raw value **and** a redacted copy, and serde serialised the
struct — so the human output picked the mask and the JSON output picked the
secret:

```console
$ evnx diff --format json | jq '.different[0]'
{
  "key": "DB_PASSWORD",
  "example_value": "example_pw",
  "env_value": "HUNTER2_live",      ← the live password
  "env_value_redacted": "HU***"
}
```

`--show-values` was inert in both directions: `pretty` masked regardless of it,
`json` leaked regardless of it.

Three more defects turned up while reproducing that one:

- **`diff` panicked on a non-ASCII secret.** The mask was
  `format!("{}***", &v[..v.len().min(2)])`, and byte 2 is not a character
  boundary when the value starts with a 3-byte character. `DB_PASSWORD=日本語`
  exited **101**.
- **`--show-values` printed sensitive values from the `missing` and `extra`
  sections completely unredacted.** The redaction lookup searched `different`
  for a mask — and a key present on only one side is never in `different`, so
  the lookup always missed and the raw fallback always won.
- **`diff` and `validate` disagreed about what a secret is.** `STRIPE_KEY`,
  `ENCRYPTION_KEY` and `SIGNING_KEY` were credential-shaped to `validate` and
  not sensitive to `diff`, because `is_sensitive_key` matched `API_KEY` and
  `PRIVATE_KEY` as substrings but had no `*_KEY` suffix rule.

**What changed**

- One function, `disclose`, decides what may be shown, and all three output
  sections call it. The report and the human output can no longer disagree,
  which is how they came to.
- The mask is a fixed `***` with **no prefix of the real value**. `sk***`
  identified the issuer; the key name beside it already said more. This also
  removes the slicing, so the panic is gone by construction.
- `is_sensitive_key` gained a `*_KEY` / `*_SECRET` / `*_PASSWORD` / `*_TOKEN`
  suffix rule. Deliberately broader than `validate`'s rule — masking a rotation
  interval costs a line of information, printing a signing key costs the key.
- ⓘ `--format patch` still emits real values, because a patch exists to be
  applied and a masked one would write `***` into the file. It is reachable
  only by asking for it: `pretty` is the default and the Action forces `json`.

### ⛔ Security — `scan` reported a clean bill of health on files it never read

A `.env` saved as UTF-16 — which is what a Windows editor produces when you
pick "Unicode" — scanned clean:

```console
$ evnx scan
  ✓  No secrets detected
     1 file scanned
$ echo $?
0
```

over a live Stripe key. Verified against the released 0.9.0 binary:

```text
                  before          after
UTF-8             found=1 exit=1  found=1 exit=1
UTF-16 + BOM      found=0 exit=0  found=1 exit=1
UTF-16LE no BOM   found=0 exit=0  found=1 exit=1
UTF-16BE no BOM   found=0 exit=0  found=1 exit=1
```

**Two different routes to the same false all-clear**, which is why fixing one
is not enough:

- **With a byte-order mark**, `read_to_string` fails — `0xFF` is not valid
  UTF-8 — and the error arm was `Err(_) => return Ok(())`, a comment-labelled
  "Skip binary/unreadable files".
- **Without one it succeeds.** UTF-16LE ASCII *is* valid UTF-8: every byte is
  either an ASCII character or `0x00`, and `0x00` is a legal UTF-8 code unit.
  The scanner received `"S\0T\0R\0I\0P\0E\0"` and genuinely found nothing
  in it.

And `1 file scanned` was a lie independent of either: the count came from
`files.len()`, the number of files *found*, set before any was opened.

**What changed**

- UTF-16 is **decoded and scanned**, at both endiannesses, with or without a
  BOM. A UTF-8 BOM is stripped rather than left to become part of the first
  key's name.
- A file this command selected and could not read is **reported, named, and
  given a reason**, counted in `summary.files_unreadable`, and **exits 1**.
  "I could not read it" must not share an exit code with "it is clean".
- `summary.files_scanned` counts files actually read.
- Editor swap files (`.swp`, `.swo`, `.swn`, `.swm`, `.swl`) are no longer
  selected. `.env*` matched `.env.swp`, which is binary — so without this, a
  `.env` left open in vim would fail CI. ⓘ **Not** `.env.bak` or `.env~`: those
  hold the same secrets as the file they copy, and `evnx validate --fix` writes
  the first one.

ⓘ This is the third appearance of one shape — `is_scannable` skipping
`.env.production` (task 23), `validate --fix` reporting "All checks passed" over
a credential it had destroyed, and this. A tool that reports success for work it
did not do is worse than one that fails.

### ⛔ A comment after a closing quote silently lost whole variables

```bash
KEY="value" # a trailing comment
```

Valid in every dotenv implementation there is, and documented on evnx.dev's own
syntax page. It was read as an **unclosed** quote, because `opens_multiline`
asked whether the *line* ended with a quote rather than where the quote closed.
The parser then scanned forward for a quote it had already passed.

**What happened next depended entirely on the following lines**, which is why
this was reported as a loud failure and is worse than that:

```text
A="x" # c          A="x" # c
B=plain            B="y"
  → exit 2           → ONE variable, exit 0
```

The second shape is the common one — most `.env` files have more than one
quoted value. The runaway value closed on the next quote it found, swallowing
every line in between, and the parse *succeeded*:

```console
$ cat .env
A="a" # c
B=plain
C="c"
D=plain
E="e"
$ evnx convert --to json | jq 'length'
3                                        # five variables in the file
$ echo $?
0
```

`convert`, `cloud push`, `cloud run` and `cloud export` all read through this
parser, so a push could upload a subset of a vault and a `cloud run` child
could start with part of its environment missing — in both cases silently.

ⓘ `scan` still found a secret in a swallowed line, because its detectors read
values and the secret had become part of one. It attributed it to the wrong
variable.

**What changed**

- `closing_quote_index` finds where the quote closes. `opens_multiline` and the
  value parser both use it, so the two cannot disagree about whether a value is
  complete.
- A `#` after a closing quote is a comment, in every quoting form. A `#` inside
  the quotes is still part of the value — the closing quote is what ends it.
- Anything else after a closing quote is **an error naming what it found**,
  rather than silently discarded: dropping it would hide a missing quote or a
  stray paste.
- A genuinely unterminated quote is still an error, and real multiline values
  still span lines.

⚠️ evnx.dev documented `KEY="value # here"   # kept` as yielding
`value # here`. It yielded this page's own annotation text appended to the
value. The documentation described the intent correctly and the code did not
implement it — the same shape as `diff`'s `is_sensitive_key`, which listed
`ADMIN_PWD` and `STRIPE_APIKEY` as redacted and matched neither.

### ⛔ `validate --fix` still destroyed real values, by a second route

The weak-secret gate added earlier in this release stopped `--fix` overwriting a
credential it judged *weak*. It left the **placeholder** path doing the same
damage, and that path reaches values the first one never would:

```console
$ cat .env
DB_PASSWORD=Tr0ub4dor<3horse
DATABASE_URL=postgres://u:pw@db/todos
MAIL_FROM=ops@acme.example.corp

$ evnx validate --fix
  • DB_PASSWORD: "Tr0ub4dor<3horse" → 3a7567fbe982f2bb…
  • DATABASE_URL: "postgres://u:pw@db/todos" → https://example.com
  • MAIL_FROM: "ops@acme.example.corp" → user@example.com
```

Three real values, replaced. The passphrase matched on `<`, the database URL on
`todo`, the sender address on `example` — every placeholder pattern was a
**substring** test, and `--fix` acts on its verdict by overwriting the value.
The old value was printed too, because the redaction asks the same broken
question.

**What changed**

- The patterns are **anchored**. `<…>` counts only when it wraps the whole
  value; `your_`, `change_me`, `todo`, `xxx` and the rest count as a prefix or
  as the whole value, never as a fragment inside one.
- A host under an RFC 2606 documentation domain (`example.com` and friends) is
  a placeholder — that is what those domains are for — so
  `https://api.example.com/v1` is caught while `postgres://u:p@db/example_db`
  is not.
- **`--fix` no longer replaces URLs or emails at all.** `https://example.com` is
  not anyone's database, and substituting one placeholder for a less
  informative one is the no-op this module already declined to do for `DB_NAME`.
  `PORT` keeps its `8080`, which is a working default rather than a stand-in.

ⓘ This is the same defect as the weak-secret one, found by an external review
that read the code without running it. Fixing one path and not the other is why
it survived.

### ⛔ The PyPI wheels still had no cloud commands — the fix never ran

`#111` set `--all-features` in `python-publish.yml` to put `auth`, `vault`,
`cloud` and `org` into the PyPI wheels. It could not work.

**`#` is not a comment inside `args: >-`.** A YAML folded block scalar is a
string, so the explanatory comment block was argument text. Parsing the file
returns:

```text
--release --out dist --find-interpreter --strip # ⚠️ --all-features, NOT --features full. # …
```

maturin-action writes that into a shell script on Linux, so everything from the
first `#` was dropped — taking `--strip` and `--all-features` with it.

And `pyproject.toml` carried a **second** switch, `features = ["full"]`, which
excludes `cloud` and applies on top of whatever the workflow passes. Fixing
either alone would have changed nothing.

**What changed**

- Every comment moved out of all three `args:` scalars, to above `with:`.
- `pyproject.toml` is `features = ["full", "cloud"]`.
- A release step installs the built wheel and **asserts the commands are
  there**. Verified non-vacuous: it passes on the corrected build and fails on
  exactly the build that shipped for five releases.

⚠️ Every release check before this read `evnx --version`, which is identical
with or without the feature. That is why five releases went green over a wheel
missing its headline feature.

### ⛔ Secrets written world-readable, and `--help` printing the token

Two small leaks from the external review, both reaching real credentials.

**`write_secure` applied `0600` only when it created the file.** `.mode()` on
`OpenOptions` is consulted on creation and ignored otherwise, so writing over an
existing file kept that file's permissions:

```text
new file                → 600
pre-existing file at    → 644 (before)
after write_secure      → 644   ⛔ secrets world-readable
via symlink → target is → 644   ⛔ wrote through the symlink
```

Restoring a backup over a `.env` that already exists is the normal case, not the
edge case — so the decrypted secrets were readable by every account on the
machine, under messages that said "written 0600".

`set_permissions` now runs **after** opening, which applies to the file that is
open rather than only to one being created. `O_NOFOLLOW` makes a symlink where a
`.env` was expected an error rather than a write to wherever it points.

**"0600" was printed on Windows, where nothing sets a mode.** The Windows branch
of `write_secure` is a plain `fs::write`, while `cloud/sync.rs` and
`cloud/export.rs` printed the literal string regardless of platform. Both now
say what actually happened — "mode 0600" on unix, "inherited from the parent
directory" elsewhere.

**`--help` printed the GitHub token.** clap prints the current value of an
`env =` fallback by default, so with `GITHUB_TOKEN` exported — which is how CI
runs — `evnx migrate --help` printed `[env: GITHUB_TOKEN=<the real token>]`.
It now prints `[env: GITHUB_TOKEN]`: the variable stays discoverable, its value
does not.

ⓘ `libc` is a new direct dependency, unix-only, for `O_NOFOLLOW`. It adds
nothing to the build — it was already compiled in through `console`,
`indicatif` and `dialoguer`.

### ⚠️ The cloud guarantee was overstated — corrected

The README said the server holds no key that can open your data "not with full
database access, not with a court order, **not after a breach**". The last one
does not hold.

`unwrap_vault_key` decides how to open a vault key from two fields the *server*
sends: both absent means "your own copy, under your master key", both present
means "shared with you, under the hybrid wrap". The hybrid wrap is not
authenticated to a sender and needs only the recipient's public keys, which the
server already holds. Nothing local records which vaults you own, so the client
cannot tell a genuine share from a fabricated one.

So an attacker with database write access can set those fields on a vault **you
created and never shared**, to a wrap of a key they chose, and read what you push
next.

**What still holds**, and is what the claim should have said: data already stored
stays closed. A database dump, a court order against stored data, a passive
observer — none of them yield plaintext, because the key never leaves your
machine. What a compromised server can influence is what *future* pushes are
encrypted under.

⚠️ `SECURITY.md` already carried this limit but scoped it to "the moment you
share". That was too narrow for the same reason: the client cannot tell. Both
documents now say the same thing, and cloud sync is labelled **beta**.

ⓘ No code change. This is the claim catching up with the code — the fix needs
signed wraps plus locally pinned identities, and a server change. The offline
commands are unaffected.

### ⛔ Converter output ran code, or did not parse

Every format emitter escaped values inline, and each got it differently wrong.
Measured against the shipped 0.9.0 converter with
`CMD_SUB='$(touch /tmp/evnx-pwned)'` in a `.env`:

```console
$ evnx convert --to shell > out.sh
$ sh -n out.sh
out.sh: 13: Syntax error: Unterminated quoted string
$ . ./out.sh                 # the file this command tells you to source
/tmp/evnx-pwned              ← created
$ echo "$DOLLAR"             # the value was pa$sw0rd
                             ← empty
```

- **shell** escaped `"` and nothing else, inside double quotes — so `$(…)`,
  backticks and `$VAR` stayed live, and a value ending in `\` swallowed the
  closing quote and broke every line after it.
- **Kubernetes** and **Compose** quoted nothing, so YAML typed the values by
  shape: `PORT: 8080` an integer and `BOOL: true` a boolean, both of which
  kubectl rejects under `stringData:`; `key: value` became a mapping; `#`
  started a comment; and `\n---\n` started a second manifest. The output did not
  parse as YAML at all.
- **Terraform** escaped `\` and `"` but left `${` and `%{`, HCL's interpolation
  and directive markers.
- **Azure** and **GCP** wrapped values in `'…'` by hand, so a single quote in a
  value closed the quoting and the rest became shell. Verified with a stub `az`
  on `PATH`: a `.env` value **injected and ran a command**. GCP additionally used
  `echo` without `-n`, appending a newline to every secret it pushed.
- **`template`** passed values to `Regex::replace_all` as a replacement string,
  where `$` names a capture group: `DB_PASSWORD=pa$sw0rd` rendered as `pa`.
  Substituted values were also re-scanned, so a value containing `{{OTHER}}`
  expanded or not depending on key order.

⚠️ `cloud export --to shell` reaches the same converters, and there the values
come from **other vault members** — so a hostile value is reachable by someone
who is not the person running the command.

**What changed**

One module, `formats::quoting`, with one function per format:
`shell_single` (POSIX single quotes, `'\''` for an embedded quote),
`yaml_scalar` (always a quoted scalar, so a value is always a string), and
`hcl_string` (escapes `${` and `%{` as `$${` and `%%{`). Every emitter calls it.
`template` substitutes in a single pass with `NoExpand`, so `$` is literal and a
substituted value is never re-scanned.

ⓘ The tests feed each format to its real consumer — `sh -n` and `sh` for the
shell script, a YAML parser for Kubernetes and Compose, stub `az` and `gcloud`
binaries that record exactly what they were handed. An escape list reviewed by
eye passes review; output handed to `sh` does not. Reverting all six emitters
fails all five.

ⓘ `heroku.rs` already escaped correctly and was the model.

### ⛔ A `#` inside a value truncated it, and `--inspect` printed private keys

**`#` is a comment only when whitespace precedes it.** It used to end the value
wherever it appeared, so four shapes people actually have were silently
destroyed:

```text
COLOR=#ff0000           →  ""
PW=Tr0ub4dor#3          →  "Tr0ub4dor"
URL=https://x/#/route   →  "https://x/"
TAG=v1.0#rc1            →  "v1.0"
```

⚠️ **The ecosystem is split on this, and following Compose is a deliberate
choice.** Measured rather than assumed — Node dotenv 17 via `dotenv.parse`,
Compose via `docker compose config`:

| | evnx (before) | Node dotenv 17 | Docker Compose |
|---|---|---|---|
| `PW=Tr0ub4dor#3` | `Tr0ub4dor` | `Tr0ub4dor` | `Tr0ub4dor#3` |
| `COLOR=#ff0000` | `` | `` | `#ff0000` |
| `A=v # comment` | `v` | `v` | `v` |

They agree only on the case that really is a comment. evnx now follows Compose,
for two reasons: the other rule's failure mode is silent destruction of a
password or a URL, and `evnx convert --to docker` would otherwise emit a file
Compose reads differently from the `.env` it came from.

ⓘ A `#` at the start of a value is literal, so there is no way to write an empty
value followed by a comment. That is Compose's behaviour verbatim.

**`restore --inspect` printed private-key bodies.** It had its own line
splitter, which took everything before the first `=` and, failing that, "the
whole line". A multiline value has no `=` on its continuation lines:

```text
Variables in this backup (names only — values never shown):
  APP
  TLS_KEY
  MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggS…SUPERSECRET1   ← the key
  -----END PRIVATE KEY-----"
  PORT
✓ 6 variable(s) found                                     ← there are 3
```

It now uses `core::parser`, which is the thing that knows what a multiline value
is. The comment above it said it was "kept deliberately simple to avoid false
negatives on edge cases"; the edge case it could not see was the one that leaks.

### ⛔ `scan` missed secrets a parsed `.env` cannot show it

A parsed `.env` is a map, and a map is smaller than the file. Three kinds of
secret fell into the gap, and each reported **0 findings, exit 0**:

```text
# STRIPE_SECRET_KEY=sk_live_…      a comment to the parser, a leak to everyone else
K=sk_live_…                        shadowed by the line below, so never scanned
K=
STRIPE_SECRET_KEY: sk_live_…       in .env.yaml, scanned by neither path
```

- **A commented-out assignment** was skipped by both the parser and the raw
  fallback. A key pasted into a file and then commented out is still a key that
  was committed.
- **A shadowed duplicate** survives only as the last value, so `K=sk_live_…`
  followed by `K=` left the real value unseen. Blanking it on the line below does
  not unpublish it.
- **`.env.yaml` and `.env.json`** were handed to the dotenv parser, which failed,
  and the raw fallback only looked at lines containing `=` — so `KEY: value` was
  scanned by neither.

**And the same test produced false positives.** Whether a file was "dotenv" was
decided by `path.contains(".env")`, which is true of every file inside a
directory called `.env` — and a Python virtualenv is routinely named exactly
that. Library code in `site-packages` became findings: `self.password = password`
in somebody else's package was reported as a secret.

**What changed**

- Dotenv-ness is decided by **file name**, not path, and a known structured
  extension (`.yaml`, `.json`, `.toml`, …) means the content detectors read it
  as text instead.
- After a successful parse, the lines the parse did not account for — comments
  and shadowed duplicates — are scanned too. ⓘ Only those lines, so a secret is
  never reported twice.
- The raw fallback no longer skips `#` lines.

Measured against 0.9.0: each of the three went 0 → 1 finding, the virtualenv
case went 2 → 0, and an ordinary file with one real secret still reports exactly
one.

### ⛔ The pre-commit hook blocked every commit, for everyone

`evnx-scan` ran with `pass_filenames: false` and `always_run: true`, so it
scanned the **whole working tree** on every commit — including the real,
gitignored `.env` that any working setup necessarily has. The scan finds the
secrets in it, exits 1, and the commit is refused.

Every commit. For anyone with a functioning local environment. Over a file that
was never going to be committed.

```text
staged: .gitignore, app.conf        (nothing secret)
old hook  →  exit 1   commit BLOCKED
new hook  →  exit 0   commit allowed
```

Both scan hooks now take the staged paths, which is what a pre-commit hook is
for. A gitignored `.env` is never staged, so the obstruction disappears — and a
secret that *is* staged still blocks the commit, verified.

ⓘ No `files:` filter. `scan`'s detectors are content-based and already find keys
in `.py`, `.yml` and `.md`, so narrowing to `.env*` would lose the case where
one is pasted into source.

⚠️ **Not changed: `.env.example` is still excluded**, and the review asked for
that to be removed. The reasoning given was "placeholders are already
suppressed" — they are not. An ordinary template produces five findings
(`sk_test_xxxx`, `AKIAIOSFODNN7EXAMPLE`, `ghp_xxxx`, `<your-api-key>`, and a
`user:password@` connection string), and `is_placeholder` recognises two of
seven such values. Removing the exclusion today would turn every project's hook
red on a correct template, which is worse than the miss it fixes. The
prerequisite is placeholder detection that understands template values; the
decision and its evidence are recorded in the test that guards the exclusion.

### ⛔ A branch name could publish to npm, and run commands while doing it

`npm-publish.yml` is triggered by `workflow_run: workflows: ["Release"]`, and
that filter matches a workflow **name**. A name is not unique, not immutable
and not confined to the default branch, so any workflow file in the repository
called `Release` fired it — in a job that GitHub documents as able to "access
secrets and write tokens, even if the previous workflow was not". That job
holds `NPM_TOKEN` and publishes six packages with provenance.

- **The trigger is now identified by file path.** `workflow_run.path` must be
  `.github/workflows/release.yml`; the upstream run must belong to this
  repository rather than a fork, and must have been a `push`.

- **A branch was indistinguishable from a tag.** `head_branch` carries a ref's
  short name and nothing else — it reads `v0.9.0` both for the tag `v0.9.0`
  and for a *branch* called `v0.9.0`, and the old `^v[0-9]` test could not
  tell them apart. The tag is now resolved through the refs API, where a
  branch 404s, and must still dereference to the commit the release run built,
  so a tag moved afterwards cannot publish binaries from one commit under a
  tag that names another.

- **The ref name was interpolated into a shell script.** `HEAD_BRANCH="${{ … }}"`
  substitutes into the script *text*, and git permits `"`, `$`, `;`, `|`, `&`
  and backticks in a ref name — only whitespace is excluded. The branch
  `v1.0.0";id>/tmp/pwned;"` is a legal ref, and it executed the `id` and then
  reported `version: 1.0.0`, so nothing in the log looked wrong. Every
  untrusted value now reaches the script as an environment variable, and no
  `${{ }}` remains inside any `run:` block in the file.

- **`workflow_dispatch` validated nothing.** It took a `run_id` and a `version`
  by hand and published whatever that run had uploaded. The run must now be a
  successful `release.yml` run in this repository, and the version must be
  semver — it is written into six `package.json` files.

⚠️ Every release tag in this repository is **annotated**, so the dereference
is the path that runs on an ordinary release rather than an edge case. The new
check was replayed against v0.6.0, v0.7.0, v0.8.0 and v0.9.0 using the live
API: all four resolve to exactly the commit their release run built, and all
four pass.

### ⚠️ The published crate carried the CI workflows

`cargo package` shipped all five `.github/workflows/*.yml` files inside the
`evnx` crate. They are not part of the library, the binary, or anything that
builds — but crates.io versions are immutable, so a workflow-only fix changed
the crate's contents and therefore could not be released by moving a tag. That
cost two version numbers before anyone noticed.

`exclude = [".github/**"]` drops them: **185 files → 180**, 708.0 KiB → 687.9
KiB compressed. Verified with a full `cargo package`, which runs the same
verification build `cargo publish` does.

⚠️ `exclude` rather than `include`, deliberately. `include` is a whitelist, so a
file added to the crate later would be silently left out of the package until
someone thought to list it. `exclude` fails in the harmless direction.

ⓘ Nothing excluded is reachable from a build — the crate's only `include_str!`
targets are `src/docs.rs`, `src/cloud/device.rs` and `src/assets/schema.json`,
all under `src/`. `tests/`, `docs/`, `scripts/`, `benches/`, `Dockerfile`,
`pyproject.toml` and `pypi-readme.md` still ship; `tests/` alone is 440 KB, so
there is more to trim here if it turns out to be worth trimming.

### ⚠️ Every GitHub Action ran from a tag anyone could move

All 59 `uses:` entries across the five workflows referenced a mutable tag, and
three referenced a **branch** — `dtolnay/rust-toolchain@stable`, the same at
`@master`, and `pypa/gh-action-pypi-publish@release/v1`. A branch moves on
every push. The highest-leverage of them sits in `release.yml`'s build job,
which compiles every binary for every one of the nine install channels.

All 59 are now pinned to a full commit SHA with the version beside them, and
`.github/dependabot.yml` keeps them current — pinning without that trades a
moving tag for being frozen on October 2026, security fixes included.

⚠️ `dtolnay/rust-toolchain` needed checking rather than pinning blind: it
selects the toolchain **by ref name**. Pinning `@stable` is safe because the
`action.yml` at that commit carries `default: stable`, so rustup still resolves
the current stable at run time — only the action's code is frozen. `@master`
has `toolchain` as **required with no default**, and is safe here only because
that one call site already passes `toolchain:` explicitly.

`ci.yml` had no `permissions:` block, so the repository default applied to a
workflow that only builds and tests; it is now `contents: read`.

### ⚠️ `install.sh` could skip checksum verification three ways

The installer verified downloads only when it happened to be able to, and said
nothing when it could not.

- **A missing checksum file was silently fine.** The whole check sat inside
  `if curl …; then`, so a 404 skipped verification and continued.
- ⛔ **macOS never verified a download, ever.** The check required `sha256sum`,
  which macOS does not ship — the tool there is `shasum -a 256` — and there was
  no `else`. Every macOS install since the script was written was unverified.
- ⛔ **On mismatch it asked "Continue anyway?"** via `read -p`. The documented
  way to run this script is `curl -sSL … | bash`, which puts the *script* on
  stdin, so `read` consumes the script's own remaining text rather than waiting
  for anybody. The prompt could not work in the path the README publishes.

All three now stop the install. ⓘ The checksum is still only as good as the
release that published it — this closes the gap between "we fetched a checksum"
and "we checked it", not the one above it.

⚠️ `set -e` became `set -euo pipefail`, and **two pipelines had to change for
it**, which is why this is not the one-line fix it looks like. musl's `ldd`
prints its version to stderr and exits 1 — that is what the existing `2>&1` was
for — so under `pipefail` the musl check inherited that failure, musl went
undetected, and Alpine users were handed the glibc binary. Reproduced, and
fixed with an explicit `|| true` inside the pipeline. A network failure during
the release lookup likewise aborted the installer with curl's exit code and no
message; those two substitutions now fall through to the existing
"that doesn't look like a version" error.

### ⛔ Security — a URL that looked like localhost sent your token elsewhere

`--server http://localhost:80@evil.com` was accepted, and the request went to
**evil.com** carrying an access token and a refresh token valid for thirty
days, in clear.

`localhost:80` there is *userinfo*, not a host — RFC 3986 is
`authority = [ userinfo "@" ] host [ ":" port ]`, so an `@` has to be resolved
before a colon means anything. `canonical_server` split on the last `:` and
read `localhost`, which passed the loopback test that allows plain `http://`
for local development. The guard was not missing; it was reading the wrong
half of the string.

⚠️ **Userinfo is now refused, not stripped.** This value is written to
`config.toml` and used as the credential-store key, so quietly accepting it
would store a password on disk as a side effect — and leave a URL whose
visible text disagrees with where the request goes.

Three more defects in the same five lines, all found while reproducing the
first and none of them reported:

- ⛔ **`http://[::1]` was refused.** `"[::1]".rsplit_once(':')` is
  `("[:", "1]")`, which trims to `:` — not a loopback address. With a port it
  happened to work, so IPv6 localhost worked or not depending on whether you
  typed one.
- **`http://localhost:abc` was accepted**, with `abc` taken as a port.
- **`http://a:b:c` was accepted**, with `a:b` taken as a host.

The authority is now parsed properly: userinfo refused, bracketed IPv6
literals understood with and without a port, and a port required to be a
number in range.

ⓘ The guard still does its job and still allows what it should: `http://evil.com`
and `http://localhost.evil.com` are refused, `http://localhost`,
`http://127.0.0.1:8080`, `http://[::1]` and `https://api.evnx.dev` are not.
13 cases checked against the built binary, and the five new tests were run
against the old parser first — all five fail there.

### ⚠️ `scan --ignore-placeholders` did nothing

The flag was wired end to end and reached the right line — and could never
fire. It asked `is_placeholder`, which answers a different question.

`is_placeholder` decides whether `validate --fix` may **overwrite** a value,
and its patterns were anchored deliberately so it could not destroy a real
credential. That makes it recognise a value that *is* a placeholder and never
one that *contains* a placeholder — but a scanner only ever sees values a
detector has already matched, like `sk_live_xxxxxxxxxxxxxxxxxxxxxxxx`. The
strict answer always won, so findings were identical with and without the
flag.

Scanning now uses its own predicate. The two questions are not the same one:

- *"Is this safe to overwrite?"* — a false positive destroys a working
  credential. Must stay strict.
- *"Did you ask to hide findings like this?"* — a false positive hides one
  line the reader explicitly asked to hide.

⛔ The strict predicate is unchanged, and a test now asserts it still refuses
to call these values safe. Merging the two back together re-opens the data
loss this release already fixed twice.

ⓘ Matching is on whole tokens, so `latest` is not `test` and
`exampleshire_road_token_4418` is not a placeholder — the first version used a
prefix match and claimed it was, caught by its own test before it shipped. A
run of four or more identical characters counts, because that is how a value
gets redacted by hand.

### ⛔ Security — `--compromised` wrote a file the leaked password opens

`evnx auth rotate-master-password --compromised` says the old password is in
someone else's hands. It then wrote a recovery bundle to disk and printed the
path. The bundle's own note explains the problem: *"nothing here opens without
the OLD master password"*.

So in the one case the flag exists for, the previous vault wraps, the previous
argon2 salt and the previous sealed private key — until that moment held only
on a server an attacker would have to breach separately — were written to the
local filesystem, openable with the password just declared compromised.

It also contradicted the flag's own help, which promised **no undo**. The
server-side undo was skipped; a local one was written anyway.

`--compromised` now writes no recovery file and says so, including that there
is no way back if the new password is lost.

⚠️ **And the flag's name over-promised, which is now stated rather than
implied.** It rotates the *password*. The identity keypair and every vault key
are re-wrapped under the new password, not replaced — that invariant is
asserted on every rotation and is not a bug — so anyone who already extracted
a vault key still has it. The help and the command's output now say this and
point at `evnx vault rekey`, which is what actually leaves an old key with
nothing to open.

### ⛔ `scan` missed whole classes of credential, and invented one

Six credentials in a `.env`, before: **four** findings, every one of them the
generic *"High-entropy string · low"*, and two missed entirely. After: six
findings, each named, each at its own severity.

**Five formats had no rule at all.**

| | | |
|---|---|---|
| AWS temporary key (`ASIA…`) | high | not found at all — and it is what every CI role assumption hands out, so it is the form most likely to reach a `.env` by accident |
| GitHub fine-grained PAT (`github_pat_…`) | high | the existing rule covers `ghp_`/`gho_`/`ghu_`/`ghs_` only, and GitHub now steers everyone to this one |
| Slack (`xox[abprs]-`, `xapp-`) | high | |
| Google API key (`AIza…`) | medium | ⓘ medium deliberately: a browser key for Maps or Places is meant to ship in a page and is restricted by referrer, not secrecy |
| JSON Web Token | medium | ⓘ also medium: plenty of JWTs are public ID tokens |

**And the variable name was being judged by two different rules.**

`scan` had a name check of its own with five hardcoded words, while
`is_sensitive_key` sat next to it carrying `PASSWD`, `PWD`, `PRIVATE_KEY`,
`AUTH`, `CREDENTIAL` and a `*_KEY` suffix rule — maintained for `diff`'s
redaction and never consulted here. Two lists for one question drift, and
these had:

- ⛔ `DB_PASSWD=hunter2hunter2hunter2` was **missed**. No provider prefix, and
  a repeating value scores far below the entropy fallback's threshold.
- ⛔ `QUOTA_FREE_TOKENS=2` was **reported as a medium-severity secret**,
  because the name contains `TOKENS`. That one was live in evnx-server's own
  `.env.example`.

There is now one rule. It uses the list that was already being maintained, and
it has the guards the old check lacked: a value must be at least 8 characters
and must not be a variable reference (`${…}`, `%…%`), a filesystem path, or a
bare number — each of those a false positive this produced on a real file.

⚠️ **`PUBLIC_KEY` is excluded, `NEXT_PUBLIC_TOKEN` is not**, and the
distinction is adjacency rather than the word. A public key is the one piece of
key material meant to be published; a token behind a prefix that says
"published" is the clearest finding there is. The first version of this
exclusion got that wrong in both directions and the existing `g11` tests caught
it — they encode exactly this pair.

### ⚠️ Breaking

**`evnx scan` now exits 1 when it could not read a file**, where it exited 0.

If your `.env` is UTF-16 it is now *scanned*, so a secret in it fails the build
as it always should have. If a selected file cannot be decoded at all — a
Latin-1 `.env`, say — the scan reports it and exits 1, because "I could not read
it" must not share an exit code with "it is clean".

A build that starts failing here was already not being scanned. ⓘ Editor swap
files (`.env.swp` and friends) are excluded rather than reported, so a `.env`
open in vim does not fail anything. If you need the old behaviour while you
re-save files as UTF-8, `--exit-zero` still applies.

**`scan`'s JSON gained `summary.files_unreadable` and a top-level `unreadable`
array.** Additive. ⚠️ But `summary.files_scanned` now counts files actually
read, where it previously counted files *found* — so a pipeline asserting
`summary.total == 0` should assert `summary.files_unreadable == 0` beside it.
The first says no secrets were found; only both together say there are none.

**`diff --format json` changed shape.** `DiffItem` now carries `example_value`
and `env_value` as nullable, holding only what is safe to print, plus
`values_redacted: bool`. The `example_value_redacted` and `env_value_redacted`
fields are **gone** — holding the raw value beside the mask was the defect,
since every consumer had to know to prefer the second and the JSON formatter did
not. Read `values_redacted` to tell a mask from a literal, and `null` to tell a
withheld value from an absent key.

**`validate --fix` on a project with a short real credential now exits 1 where
it exited 0.** The finding is no longer silently resolved — it was exiting 0 by
destroying the thing it was reporting. Pass `--rotate-weak-secrets` for the old
behaviour, or `--exit-zero` if the exit code is what your pipeline depends on.

**`FixApplied` gained `old_value_withheld`** in `--format json`, and
`old_value` is now `null` for a withheld value. Additive; a reader that ignores
unknown fields is unaffected.

---

## [0.9.0] - 2026-10-05

**One pull request, and the thing it adds is money.** `evnx org` creates an
organisation, invites people into it, and assigns seats — and a seat is what makes
a paid plan's limits apply to somebody. With the server side deployed, a team can
now buy a plan and see their limits change.

### ⛔ The one thing to understand before using it

**An organisation does not give anyone access to a vault.** It owns a plan and a
set of seats; a seat decides which plan's *limits* apply to its holder. That is
the whole feature.

The server has never been able to wrap a vault key — the zero-knowledge guarantee
is that it holds only ciphertext — so there is no mechanism by which membership
could produce access, and no column in the schema that could express it. Sharing
stays a deliberate act by someone who already holds the key:

```bash
evnx vault share app/production --with colleague@example.com --role developer
```

`evnx org invite` says this in its own output, not only in the guide. "I added
them to the org, why can't they see the vault?" is the first question this feature
will produce, and a guide is read once while output is read at the moment the
wrong assumption forms.

### ⚠️ This needs a server that has the organisation endpoints

`api.evnx.dev` has had them since 2026-10-05, with migrations 010–012 applied. A
self-hosted deployment needs evnx-server at that commit or later; against an older
one, `evnx org` returns 404 from every subcommand.

Nothing else in this release touches the server.

### Why this is 0.9.0 and not 0.8.1

Fifteen new subcommands under a new top-level `org`, behind the existing `cloud`
feature. In `0.x` semver puts new functionality in the minor position. Nothing
that already shipped changes behaviour, and no output format moves — so unlike
0.8.0, there is no compatibility note to read.

### Added

- **`evnx org` — organisations, seats, and what the plan is.** Fifteen
  subcommands:

  ```bash
  evnx org create "Acme Corp" --slug acme
  evnx org list · members · invite · invites · uninvite · accept
  evnx org seats · billing · assign · release · role · remove · leave · delete
  ```

  Every one takes `--org <slug>`. You can omit it when you belong to exactly one
  organisation; with several, omitting it is an error that **lists them rather
  than guessing** — picking wrong here bills the wrong company.

  ⚠️ **Organisation commands need a real sign-in.** An `evnx_tok_` API token is
  refused with 403: inviting people and assigning seats changes what the account
  is billed, so it takes a login rather than a CI credential. Same reasoning as
  `evnx auth token`.

- **A seat is a plan change for somebody who is not at the keyboard.**
  `evnx org assign` and `evnx org release` move another person's limits, and both
  name whose and to what. Without that they watch their quota move with no
  explanation, and the person who caused it never knew they had.

  ⚠️ Releasing a seat can leave someone **over** their new limit. Nothing is
  deleted and nothing becomes unreadable — a vault over the limit stays readable
  and exportable, and the next *push* to it is what gets refused. Over-quota and
  readable is the only humane state, and it was chosen deliberately rather than
  discovered.

- **`evnx org billing` — what the organisation is on, and until when.**

  ```
    acme — team plan
    seats 7 / 10
    renews 2026-11-03
  ```

  Read-only. Buying a plan, changing the seat count and updating a card happen at
  [app.evnx.dev/billing](https://app.evnx.dev/billing/) — a card form does not
  belong in a terminal, and the payment provider is the merchant of record for the
  transaction either way. What a terminal *is* the right place for is the question
  this answers: why are my limits what they are, and is that about to change?

  ⚠️ **"ends" and "renews" are the same date and the opposite event.** A cancelled
  subscription keeps running to the end of the period already paid for, so the
  provider reports it as *active* with a pending change attached. Reading the
  status alone would print `renews 2026-11-03` for a plan that ends on 2026-11-03
  — and the natural response to seeing that is to cancel again through your bank.
  Both states are distinguished:

  ```
    renews 2026-11-03                  ← it will be charged again
    ! this plan ENDS on 2026-11-03     ← it will not
  ```

  A failed payment prints *"your limits have not changed yet"*. The "yet" is
  load-bearing: without it people assume they are already locked out and stop
  working.

- **One seat per person, by construction.** A seat can be held in exactly one
  organisation at a time, and the database makes a second one unstorable.
  Directory membership is unconstrained, so a contractor at two companies is
  representable — two entries, one seat. Without that rule, "which plan applies to
  this account?" has no well-defined answer, and anyone with an enterprise
  organisation could raise the limits of every account they invited.

- **`evnx org seats --set` asks before it tries.** Once a subscription exists the
  seat count is what the invoice is computed from, so the server refuses the local
  route. The CLI checks first and names the next step rather than surfacing a
  rejection.

- **Roles have no peers.** You may only act on a rank you outrank, so an admin
  cannot create another admin, and `owner` cannot be granted at all — an
  organisation has exactly one, set at creation, never handed out by a forwardable
  invitation link.

### Documentation

- [`evnx org`](https://docs.evnx.dev/cli/commands/org) and
  [Billing](https://docs.evnx.dev/cli/reference/billing-and-plans) are published.
  Both were written during development and held unlisted until the commands they
  describe shipped — a published guide for a command nobody has is worse than no
  guide.

---

## [0.8.0] - 2026-10-03

**Nine pull requests, and the answer to "what happens when we want to leave?" is
now a command.** `evnx cloud export` writes every version of a vault to disk,
decrypted — the escape hatch that was previously a script you had to write
yourself. Alongside it: a vault key can be rotated without removing anyone, an
account can list where it has been signed in from, and `evnx scan` now finds a
secret pasted inside a multiline value, which it has been missing since the
beginning.

### Why this is 0.8.0 and not 0.7.1

Two changes alter the output of commands that already shipped, and in `0.x` semver
puts a compatibility change in the minor position:

- **A secret inside a multiline value is now a finding.** A repository with a live
  key inside a PEM block scanned clean, exit 0; it now fails
  `evnx scan --severity high` where it passed. Same class as the
  connection-string rule in 0.7.0. See *Fixed*.
- **`evnx convert` writes different bytes than it used to — by one.** Every one of
  the 29 format spellings produced different output on stdout than with
  `--output`, and 22 of them printed a trailing blank line. Both are fixed, which
  means a CI job diffing `convert` output will see a one-byte trailing-whitespace
  change once. No converted value changes. See *Fixed*.

⚠️ **`evnx auth devices` needs a server that has `GET /auth/devices`.** `api.evnx.dev`
has had it since 2026-10-02; a self-hosted deployment needs evnx-server at the
commit that adds it. Nothing else here requires a server change — `vault rekey`
reuses the re-key endpoint `vault revoke` already called, and `auth status` treats
a 404 from `/auth/usage` as "this server is older" rather than as a failure.

### Added

- **`evnx cloud export` — the way out.** Writes every version of a vault to disk,
  decrypted, with a manifest naming which one was current. The question a team asks
  before adopting a secrets vault is what happens when they want to leave, and an
  escape hatch nobody can demonstrate is not believed.

  ⚠️ **This is the one evnx command whose purpose is to put plaintext secrets on a
  filesystem.** `pull` writes one file and asks first; `run` writes none at all.
  Files land `0600` inside a `0700` directory, which protects them from other users
  on the machine and from nothing else — and the command says so rather than
  leaving it to the docs.

  With no `--to` the files are the exact bytes that were pushed: comments, ordering,
  quoting and multiline values all survive, because `push` encrypts the file
  verbatim. `--to` converts through the same fourteen formats `evnx convert` offers
  and keeps only keys and values. Three refusals land **before** the master password
  is asked for and before a single blob is fetched — an unusable `--to`, a non-empty
  output directory, and a vault with no versions — because a refusal that arrives
  after minutes of decryption teaches people to pass `--force` by reflex.

  Verified against a live server: three versions pushed and exported byte-identical,
  including a multiline PEM private key, and again through the hybrid
  X25519 + ML-KEM-768 wrap from a second account — the path a solo vault never
  exercises. (#101)

- **`evnx vault rekey` — rotate a key without removing anyone.** Rotating a vault key
  and removing a member are separate acts that happened to ship together. Removal
  needs rotation, or a former member keeps a usable key; rotation does not need
  removal, and the cases that call for it most have nobody leaving — a lost laptop
  with a signed-in CLI, a CI runner that held `EVNX_PASSWORD`, an account breach
  where the person stays on the team. Until now the only way to rotate was
  `vault revoke` followed by `vault share`: a worse audit trail, and a window in
  which that person genuinely had no access.

  ⚠️ **A member with no post-quantum sharing key refuses the rotation and is named**,
  rather than being skipped. The server requires the payload to cover every member
  exactly once, so a member left out is a member *removed* — and silently revoking
  someone mid-rotation is the precise failure `vault revoke` exists to make loud.

  The output says what a rotation does **not** do: anyone who could already read a
  version may still hold a copy, and no rotation recalls that. It also says nobody
  is signed out, because a rotation that looked like it logged the team out would be
  reached for less often than it should be. (#95, #96)

- **`evnx auth devices list` and `evnx auth devices disavow`.** A device is a network
  and browser the account has signed in from. The server identifies one by a keyed
  BLAKE3 digest of the client address and user agent, so repeat sign-ins collapse
  into one row without anything being stored that could name a machine.

  ⚠️ **There is no location in any of this and there cannot be.** A hash cannot be
  geolocated — no city, no country, no impossible travel. Those need a raw IP and
  evnx deliberately never stores one. The listing says so in as many words, because
  a device that looks new is very often a phone that reconnected, and the
  alternative is people acting on a threat that is not there. A test scans the
  module's own printed strings for location words, so a later copy edit cannot
  quietly introduce a claim the architecture cannot support.

  ⚠️ **Not the same as `evnx auth sessions`,** and the help text for both now says so.
  A session is a live credential you can revoke; a device is somewhere you have
  signed in from, which may have no session left at all. `disavow` confirms by
  default, because it ends every session on the account including the one running
  the command — and it does not stop at "done": revoking sessions does not protect a
  vault, so it points at `evnx auth rotate-master-password` as the next step. An API
  token is refused with an explanation, because a leaked CI token must not be able
  to enumerate where its owner signs in from. (#103)

- **`evnx auth download-data` — take your data with you.** GDPR Article 20, and the
  other half of `evnx auth delete-account`: being able to take a copy before erasing
  the account. Writes which vaults exist, who can reach them, each version by
  variable **name**, API tokens by name and scope, and this account's own activity.

  ⚠️ **The secrets are not in it and cannot be,** and the command says so twice — in
  `--help` and after a successful download. The server has never held a master
  password, a master key, a vault key or a plaintext value, so there is nothing on
  its side to decrypt with. An export that *did* contain secrets would mean the
  server could read them, so the absence is the product working. The output names
  `evnx cloud pull` as the way to get values.

  The file is written `0600`, permissions set before the bytes so there is no instant
  where it exists with real content under the process umask. No secret value is in
  it, but it carries every vault name, every co-member's email and the variable names
  of every version — the shape of a system without its contents, which is plenty for
  someone deciding what to attack. The body is taken as untyped JSON on purpose: a
  struct would silently drop any field the server adds later, turning "everything we
  hold" into "everything this binary knew about". (#97)

- **`evnx auth status` shows your plan and usage.** `status` already answered "is this
  credential good?"; it now also answers "how much of my plan am I using?" — which
  was previously answerable only by being refused.

  ⚠️ **`used == limit` renders as full, not as one remaining.** The server refuses at
  `count >= limit`, so three of three means the next create is already rejected, and
  a neutral "3 / 3" reads as one left to anyone used to progress bars. One slot
  remaining is warned in yellow — the last moment a warning is still actionable.
  Versions are listed per vault and only for vaults at or near their cap, because
  printing every count would bury the two that matter. (#98)

### Changed

- **`evnx auth export` is `evnx auth download-data`.** Renamed before it ever shipped,
  so no published binary has the old name and nothing breaks.

  ⚠️ **The collision this avoids was a safety problem, not a tidiness one.**
  `evnx cloud export` writes every secret, decrypted, to disk. `evnx auth export`
  writes account metadata and explicitly no secrets. Two commands named `export`
  with opposite risk profiles: someone who learns here that "an export holds no
  secrets" carries that belief to the one that writes plaintext credentials.
  `cloud export` keeps the word because that is what it means everywhere else —
  Doppler, Infisical and 1Password all use "export" for getting secrets out — so the
  metadata command is the one to move. `download-data` also matches the dashboard
  button, which already said "Download your data". The default filename moves with
  it: `evnx-account-data-<date>.json`. (#99)

- **Every documentation URL the binary prints now points at `docs.evnx.dev`.** The
  guides moved to their own host and all 33 URLs in `src/docs.rs` kept pointing at
  `evnx.dev/guides/*`, as did the SARIF `helpUri` that `scan` writes into GitHub
  code scanning results, the README line that crates.io, npm and PyPI all render,
  and the release-notes text.

  ⚠️ **Nothing was broken, which is why nothing caught it.** Every one of those URLs
  301s to the right page, so a reader never noticed and no check failed — the stale
  host was simply compiled into every published binary. `docs.rs` now carries tests
  that pin the host, reject a trailing slash (`docs.evnx.dev` 308s those away, the
  opposite of `app.evnx.dev`), require each `after_help` to link to its own command's
  guide, and read the file's own source so a command added later cannot sit outside
  all of them by being left out of the list.

### Fixed

- **`evnx scan` missed a secret inside a multiline value.** A `.env` holding a live
  Stripe key inside a PEM block reported "No secrets detected", exit 0. The identical
  bytes saved as `.txt` were caught.

  ⚠️ **The `.env` path was the only one that missed it, and it is the path that
  matters.** The published guide sells this command as a pre-commit and CI gate and
  lists "private keys accidentally pasted as values" as something it catches — and a
  private key pasted as a value *is* a multiline PEM block. The guide named the
  failing case as a feature.

  The cause was a second implementation: `scan` was the one command that re-read
  `.env` itself, splitting every line on `=`, and a continuation line has no `=` so
  it was skipped entirely. `core::parser` has handled multiline since the beginning
  and eleven other modules use it. `scan` now parses through the shared parser, so
  the duplicate is gone rather than patched. ⚠️ A file that does not parse falls back
  to the old raw scan rather than being skipped — the old path *does* find a secret
  in a file with an unterminated quote, and a half-pasted value in a broken `.env` is
  exactly where a secret hides.

  Characterised across 15 `.env` shapes before and after: exactly two lines of that
  table changed, both of them the bug. (#100)

- **`evnx convert` wrote different bytes to stdout than to `--output`.** Not for some
  formats — for all 29 spellings, every time, with the file always exactly one byte
  shorter. And 22 of the 29 printed a trailing blank line.

  One bug seen from two sides: a converter decides for itself whether to end in a
  newline, and each write path then applied a different rule on top. Neither column
  was a decision anyone made; both fell out of which function happened to do the
  writing. Normalised in one place, beside the trait whose output it normalises, and
  applied on both paths — add a format and it inherits this.

  ⚠️ **The golden test had enshrined the bug.** `tests/golden/convert.yaml` was
  generated from the buggy output and then asserted as correct, so a test was holding
  it in place. Worth remembering whenever a golden file is created: it locks in
  whatever was true that day, including what was wrong. (#102)

- **A vault named `..` could write outside `--output`.** Found while building
  `cloud export`: a vault named `..` with an empty environment sanitised to exactly
  `..`, and joining that onto the output path writes to its parent. A vault name is
  user-supplied and the server does not constrain it. (#101)

### Internal

- `rotate_vault_key` is extracted from `vault revoke`, which was 305 lines with the
  rotation inlined in its tail, so `rekey` adds no duplicate of it. `remove_user_id`
  is the only thing that makes a rotation a revocation, and the server already
  declared it optional — so a standalone re-key needed no server change at all. (#95)
- `get_converter` moves from `commands/convert.rs` into `formats` and returns an error
  instead of calling `std::process::exit(2)`. The exit is why it could not be reused:
  a library function cannot end the process under a caller mid-way through a long
  job, and no test could ever reach the unknown-format arm, because exiting takes the
  harness with it. `convert` still exits 2, at its own call site, with byte-identical
  output. (#101)
- `pull` splits into `fetch_blob` + `decrypt_version`, kept as two functions so
  pull's existing order survives — it fetches before prompting, so a version that
  does not exist answers 404 rather than wasting the typing. (#101)
- `core::parser` gains `EnvFile::lines` and `parse_content_located`, exposing the
  key-to-line map it already tracked internally. Additive: `parse_content` keeps its
  signature for all 51 existing call sites. (#100)

## [0.7.0] - 2026-09-30

**Thirteen pull requests, and a cloud account is now fully self-service.** A master
password can be changed and the change undone, an account can be deleted, and a
version can be removed from a vault's history — three things the server could
already do and nothing could reach.

### Why this is 0.7.0 and not 0.6.1

Three changes alter behaviour rather than only adding to it, and in `0.x` semver
puts a compatibility change in the minor position:

- **Single-quoted values no longer expand.** `'${FOO}'` was substituted; it is now
  literal, matching shell, dotenv, python-dotenv and godotenv. A file relying on
  expansion inside single quotes **changes meaning with no error**, because both
  forms parse. See *Changed*.
- **A password inside a connection string is now a finding.** A repository whose
  `DATABASE_URL` carries credentials now fails `evnx scan --severity high` where it
  passed. See *Added*.
- **`allow_actual` now does something.** It was parsed and read by nothing; it is
  implemented, and refuses the whole sync with exit 2 when a listed value looks
  like a credential. See *Added*.

One build-level change worth knowing: a new `net` feature gates the HTTP stack, so
`default = []` now means **no network code is compiled in at all** — `scan`,
`validate`, `sync` and `diff` are provably offline rather than offline by
convention. `migrate` and `cloud` both imply `net`, so no existing feature
selection changes meaning.

### Added

- **`evnx auth rotate-master-password` — change your master password.** The master
  key is derived from the password, so changing it re-derives the key and re-wraps
  every vault key under it, on your machine, in the same command. The server
  receives a new verifier and a set of blobs it cannot read.

  ⚠️ **The server cannot tell a correct rotation from random bytes.** That is the
  guarantee, not a gap — it can check a payload is complete, never that it is
  correct. So verification is mandatory rather than a flag: the re-sealed keypair
  is re-opened and its public keys asserted unchanged, every new wrap is unwrapped
  with the new master key and compared byte-for-byte with the key it came from, and
  the wraps and keys are checked to be the same length and in the same order — they
  are zipped, and an order that drifted would wrap each vault with its neighbour's
  key and still verify pairwise. All of it happens before a byte is sent, so a
  failure can say the account is untouched and mean it.

  Before acting it says how many keys move, how many shared-to-you vaults are
  unaffected, that every other device will be signed out, and how many API tokens
  exist. Tokens keep working — a token authenticates, it does not decrypt — but any
  CI holding the master password as a secret fails until that secret is updated.
  It does **not** re-key a vault, so a former member who kept a key is unaffected. (#92)

- **`evnx auth undo-password-change` — and it takes no session, deliberately.**
  Whoever needs it is whoever the change locked out, and a session is exactly what
  they do not have. Zero knowledge means the server can never be the recovery path,
  so the old wraps are written to a `0600` file in the config directory before the
  request: ciphertext, useless without the old password, and a complete offline
  undo that does not depend on the server keeping anything. The server's own
  snapshot window is the second way back. A wrong password and an address with
  nothing to undo answer identically, so the command cannot be used to discover who
  has an account. (#92)

- **`evnx auth delete-account`.** Prompts with the account named, takes the typed
  email back, asks for a 2FA code only when 2FA is enabled, and clears the local
  credential file afterwards. There is deliberately no `--yes`: a boolean flag that
  deletes an account is one shell-history recall away from doing it.
  `--confirm-stdin` covers the scripted case and still has to carry the address. A
  409 is surfaced as the server's own prose, naming the vaults that block the
  deletion, because reducing that to "conflict" strands someone with no idea what
  to do next. (#81)

- **`evnx cloud delete-version`.** The client half of the quota remedy — the
  server's quota refusal has started telling people to remove old versions, and
  nothing could. Shows the version, its key count, size and push date before
  asking, because "delete version 3" is not enough information to consent to.
  `--yes` skips the prompt. The latest version is refused here as well as on the
  server: `pull` and `run` fetch the latest, so removing it would change what every
  consumer of the vault gets without anyone asking for that. (#93)

- **`evnx update` — how to upgrade, and whether to.** evnx ships through nine
  channels and none of them ever told anyone a release had happened. It detects how
  the running binary was installed and prints that channel's upgrade command;
  `--check` asks GitHub Releases whether a newer release exists.

  Two deliberate limitations. **Nothing runs unless asked** — no command makes a
  network request on its own, which is what keeps evnx usable air-gapped and in CI
  with egress rules, and that is worth more than an upgrade nag. And **nothing
  self-replaces**: nine package managers ship evnx, and a binary that overwrites
  itself fights whichever one owns the file. An unrecognised install path prints
  every command rather than guessing, because `brew upgrade` against a binary
  Homebrew never installed fails unhelpfully. `--check` reads GitHub Releases
  because the tag is the only source true by construction — crates.io is published
  by hand, npm publishes on `workflow_run`, winget merges on Microsoft's schedule —
  and the output says so every time it reports a newer version. (#88)

- **`scan` detects a password embedded in a connection string.**
  `DATABASE_URL=postgresql://admin:s3cr3t@db.prod.example.com:5432/main` scanned
  clean, exit 0. The miss was structural: the provider patterns are all prefix
  formats and a connection string has no prefix, the sensitive-key heuristic keys
  off names containing `secret`/`token`/`key` and `DATABASE_URL` has none of them,
  and the entropy fallback scores a whole URL below threshold. A live database
  password in `DATABASE_URL` is among the most common things in a `.env`.

  The character classes exclude `/`, `?` and `#` so a match cannot run past the
  authority into a path — `https://host/users/me@example.com` is an ordinary URL —
  and a colon is required before the `@`, so `postgresql://reader@host/db` reads as
  a bare username. No `action_url`: the place to rotate a database password is the
  database. (#87)

- **`sync`'s `allow_actual` is implemented, and guarded.** It was documented with a
  schema-table row and read by nothing. Refusing it outright would hard-fail every
  config copied from that page, and the documented example uses it only for
  non-secret keys — `APP_NAME`, `ENVIRONMENT`, `LOG_LEVEL` — where the real value
  is the better example and `sync --reverse` then hands a teammate working
  defaults. So it works, and `check_allow_actual` refuses the whole sync before the
  first write, naming every offending key at once with exit 2, when a listed value
  looks like a credential.

  ⚠️ The guard was built on `DetectorRegistry::new()`, which is **not** the set
  `scan` uses: `new()` registers the two heuristics only, and the built-in patterns
  arrive via `with_patterns`, which only the `scan` command called. So it was
  relying on entropy and on sensitive names — enough for `sk_live_…`, not enough
  for a connection string. Found by adding the rule above and watching the guard
  fail to pick it up. It now uses `with_patterns(builtin_rules())`, which is what
  its doc comment already claimed. (#86)

### Fixed

- **A rejected login said "your session has expired".** `evnx auth login` with an
  address that has no account reported "your session has expired. Run
  `evnx auth login` to sign in again" — nonsense twice over, since there was no
  session and it names the command already running. It cannot say "no such
  account": `/srp/init` answers an unknown address with 200 and a fabricated salt
  and verifier, so `/srp/verify` rejects the proof with the same 401 a wrong
  password gets, and the client genuinely does not know. The message now names both
  possibilities, points at the likelier one, and says there is no password reset.

  The test that should have caught this had never reached the code: it asserted
  only `is_err()`, and the mock pinned the status at 200 while switching the body
  to an error document, so the client read an unparseable success. The status now
  comes from the same deterministic function of the exchange as the body, so the
  two cannot disagree. (#83)

- **One credential in a source file counted as two secrets.** A Stripe key in a
  `.py` reported twice — "High-entropy string" low and "Stripe Secret Key (LIVE)"
  high, same value, same line — so `--severity` gates and CI totals saw one high
  *and* one low. The same key in a `.json` gave four. A non-`.env` line is scanned
  by two paths that see different strings, and nothing reconciled them with each
  other. Now reconciled per line, by value, using containment rather than equality:
  the two paths disagree about where a value ends, so equality collapses the neatly
  quoted case and leaves `prefix-sk_live_…-suffix` duplicated, which is the shape
  real code is full of. Two different credentials on one line still stay two
  findings, and order is first-seen so output is stable between runs. (#85)

- **`scan` told you to rotate a key that is meant to be public.** The footer added
  in 0.6.0 said "revoke and reissue those keys — they have been readable by every
  visitor to your site, so treat them as public, not merely leaked",
  unconditionally. A Supabase **anon key** behind `NEXT_PUBLIC_` is designed to ship
  in the browser and is protected by row-level security, not by secrecy: it **is**
  public, and reissuing it is pointless work. The per-finding line already hedged
  for exactly this case — "if this is not meant to be public, rename it to …" — and
  the footer asserted over the top of it one line later.

  The footer now branches on the same discriminator the per-finding hedge uses: a
  named provider format carries an `action_url`, shape alone does not. With no
  recognised provider among the public-prefixed findings it says evnx cannot tell a
  publishable analytics key from an unrecognised secret, and asks the reader to
  check before rotating. With one, the wording is unchanged — a Stripe key behind
  `VITE_` is not ambiguous. Both branches still lead with renaming, which is right
  either way, and the unprefixed path is untouched. Found by running `scan` on a
  real Next.js project rather than a fixture. (#82)

- **`sync` produced a git diff on a project whose `.env` had not changed.**
  `generate_placeholder` iterated a `HashMap` and returned the first match, and
  more than one pattern usually matches a key — `STRIPE_SECRET_KEY` matches
  `SECRET`, `_KEY$` and `^STRIPE_` at once. Rust randomises `HashMap` iteration per
  process, so the winner changed between runs and was written into `.env.example`, a
  committed file. Eight identical runs produced four different answers. Order is now
  exact key match, then longest pattern, then declaration order; every rung is
  total, so the answer depends on the config file and the key and nothing else. The
  test runs the binary eight times rather than looping in-process, because the
  hasher is seeded once per process and the bug was invisible within a single
  run. (#86)

- **An uncompilable `sync` pattern was silently skipped**, so the key fell through
  to the default and the template looked fine while ignoring the project's rules.
  Now refused at load time, naming the pattern. `$schema` and `description` were
  silently dropped by serde, so an operator could not tell accepted from
  misspelled. `naming_convention` is documented in the sync config but read from
  `--naming-policy`, and now warns rather than vanishing. And
  `is_placeholder_value` ignored `config.patterns`, so a project whose convention
  is `<set-me>` had all of its own placeholders reported as real values in the
  dry-run preview. (#86)

- **Every expansion error reported "line 0"** — not a line in any file, in exactly
  the case where a line number is what you need: a large `.env` that suddenly will
  not parse. Expansion is a separate pass over the assembled map, run after the
  whole file is parsed, which is what makes a forward reference work; by then the
  line numbers were gone. The parser now records where each key was written and
  hands that to the pass. It reports the line of the key being expanded rather than
  of the missing variable, which frequently does not exist anywhere. The
  circular-expansion error shared the same hardcoded zero and is fixed with it. (#91)

- **The published Scoop manifest was invalid JSON on every release since
  `e96bdb4`.** `"find": "^([a-f0-9]+)\s"` — `\s` is not a JSON escape. The heredoc
  that writes the manifest is unquoted, which it must be for `${VERSION}` to
  substitute, so the shell ate one level of backslash and two arrived as one. It
  needs four. Confirmed in the wild, not reasoned about: the published 0.6.0
  manifest is rejected by both `jq` and `python -m json.tool`. Scoop's `parse_json`
  uses `ConvertFrom-Json -ErrorAction Stop` and returns `$null` on a throw, so on a
  strict parser there was no manifest at all; a lenient parser leaves
  `^([a-f0-9]+)s`, which does not match the real `.sha256` because the hex run is
  followed by a space. Both outcomes are broken.

  The escape is one character; the gate is the fix. A new step asserts valid JSON,
  the decoded `find` value, a `sha256:<64 hex>` hash and the version before
  anything is pushed — decoded values, because over-escaping also parses, it just
  means something else. This survived five releases because nothing between the
  heredoc and `git push` ever looked at the result. (#84)

- **A 404 while fetching a checksum published `"hash": "sha256:"`.** The release
  workflow declares no `defaults.run.shell`, so steps run under `bash -e` without
  `pipefail`, and the exit status of `curl | awk` is `awk`'s. Reproduced against a
  real 404: exit 0 without `pipefail`, 22 with it. Fixed in the Scoop job and in
  the Homebrew job, which had the same pattern across four assignments. (#84)

- **Nothing validated the Homebrew formula before pushing it.** Same shape as the
  Scoop gap, and worse: a formula is Ruby, so an invalid one means `brew install
  evnx` fails outright for every macOS user until the next release. Now checks
  `ruby -c`, that no `sha256` is empty, that every `sha256` is 64 hex characters,
  and that the version matches the tag. Verified by parsing the step out of the YAML
  and running it against four sabotages — an empty `sha256`, a six-character one, a
  wrong version, and invalid Ruby — each of which it caught. (#89)

### Changed

- **A secret containing a dollar sign can now be written.** A token containing
  `${...}` made the whole file fail to parse; one containing `$NAME`, where `NAME`
  was also a key, was **silently replaced** — substituting one of your secrets into
  another, with no error. Neither `\$` nor `$$` nor single quotes prevented it.

  Two halves. **Single quotes and backticks no longer expand**: they are literal in
  every respect now, matching shell, dotenv, python-dotenv and godotenv, and
  turning "literal for backslashes but not for dollars" into one rule people can
  hold. Whatever is between single quotes is the value. And **`\$` is a literal
  dollar in a double-quoted value**, so expansion can be kept for the rest of the
  string.

  ⚠️ **Breaking, and silently so**: a file relying on expansion inside single
  quotes changes meaning with no error, because both forms parse. Nothing in the
  suite asserted the old behaviour — all 1039 tests passed before the new ones were
  added — which reassures about internal reliance and warns that no test would have
  caught it either way. (#90)

## [0.6.0] - 2026-09-27

**The first release since 0.5.0 that contains new code.** 0.5.1 and 0.5.2 were
release engineering; ten pull requests have landed since.

### Security — a notice carried forward

⚠️ **Anyone who ran `evnx validate --fix` on v0.4.x or earlier should rotate the
secret it generated.** The value was derived from roughly 25 bits of *time*
rather than randomness — 48 of its 64 hexadecimal characters were always `0` —
and the output announced it as "Generated secure secret", so there was nothing to
suggest it needed replacing. Where such a value ended up as a session-signing key
or a JWT secret, it is guessable by anyone who knows approximately when it was
generated.

⚠️ **Anyone who ran `evnx migrate --to github` on a version before 0.5.0 should
rotate everything it uploaded, at the source.** Values were base64-encoded rather
than encrypted: the function was named `encrypt_for_github` and the payload went
into a field called `encrypted_value`, so both the code and the wire format
described encryption that had not happened.

Both were fixed in 0.5.0. This notice is repeated here because it was written
into `docs/releases/v0.5.0.md` and nothing published that file — the release body
was generated from a template that read no file at all, so the notice went unread
across three releases. That is fixed in this release too; see *Fixed* below.

Affected packages, all `< 0.5.0`: `crates.io/evnx`, `PyPI/evnx`, `npm/@evnx/cli`.
See the repository's security advisories for ranges and remediation.

### Why this is 0.6.0 and not 0.5.3

Two changes alter behaviour rather than only adding to it, and in `0.x` semver
puts a compatibility change in the minor position:

- Escape sequences in a **multiline** double-quoted value are now interpreted,
  matching what a single-line value always did. A multiline value containing a
  backslash changes meaning. See *Changed* below.
- A value recognised only by its shape, behind a build-time public prefix, is
  raised from `low` to `medium`. A `--severity medium` gate that passed can now
  fail. See *Added* below.

Neither is large, and no correct program depended on either — but both are the
kind of change someone should read a version number and expect.

### Added

- **A secret behind a build-time public prefix is now called what it is.** `scan`
  reported a Stripe key in `VITE_STRIPE_SECRET_KEY` correctly as high confidence,
  then told you to `git filter-repo` and force push — work that contains nothing,
  because the value is compiled into every bundle already served. Someone
  following it literally would rewrite history and believe they were done.

  A finding whose variable carries `NEXT_PUBLIC_`, `VITE_`, `REACT_APP_`,
  `EXPO_PUBLIC_`, `NUXT_PUBLIC_`, `GATSBY_`, `VUE_APP_`, `STORYBOOK_` or
  `PUBLIC_` now says which tool inlines it, names the prefix-stripped variable to
  rename it to, and leads the next steps with renaming rather than history
  rewriting. The prefix is in the JSON as `public_prefix`, so CI can tell
  "leaked" from "published". (#78)

  Severity is raised where it was wrong: a known provider format behind a public
  prefix is **high**, and a value recognised only by shape is raised to
  **medium** — enough to be seen, not enough to fail a `--severity high` gate on
  an analytics key that is meant to ship. ⚠️ Escalation only ever raises a
  finding that already exists, so `PUBLIC_KEY=<a public key>` and
  `NEXT_PUBLIC_API_URL=<a url>` are still not findings at all.

- **`.ipynb` files are scanned.** Identical JSON was scanned as `.json` and
  ignored as `.ipynb` — a filter, not a parser. Notebooks are where ML work keeps
  keys, and a key often appears twice: once in a `source` cell and again in an
  `outputs` cell where it was echoed. (#78)

- **`vault share`, `vault revoke` and `vault role` accept both `--with` and
  `--user`.** `share` took `--with` while the other two took `--user` for the
  same thing, so whichever you learned first was wrong half the time. Neither is
  deprecated. (#78)

- **`scripts/verify-claims.sh`** — documented claims about evnx are now checked by
  running it. Each claim has a stable id and a verdict of `CONFIRMED`, `REFUTED`
  or `SKIP`, and the exit status mirrors evnx's own contract: `0` all confirmed,
  `1` something refuted, `2` could not run. "No claims ran" is `2`, because a
  verification script that exits 0 when it verified nothing is the bug it exists
  to catch. (#74)

### Fixed

- **The GitHub Release body now carries this changelog.** `release.yml` generated
  the body from an inline template — installation instructions for the seven
  channels, and nothing about the release itself — so anything written *about* a
  version never reached the page people land on. The rotation notice above lived
  in `docs/releases/v0.5.0.md`, which no workflow reads, and went unread across
  three releases as a result.

  The section between `## [VERSION]` and the next heading is now lifted from
  `CHANGELOG.md` and placed **above** the installation instructions, so a reader
  who needs to rotate a credential does not have to scroll past seven package
  managers to learn it. A missing heading warns rather than failing the release,
  and the body falls back to installation instructions alone.

- **`evnx scan` no longer reports a clean result for a scan that examined nothing.**
  `dist/`, `build/`, `node_modules/` and `target/` are skipped on a directory
  walk, and naming a file inside one was silently dropped — so a CI gate pointed
  at a build artifact printed `✓ No secrets detected`, `0 files scanned` and exit
  `0`, on a file holding a live Stripe key. The extension allowlist did the same
  to anything it did not recognise: `evnx scan key.pem` scanned nothing and called
  it clean.

  Two changes, the second being the general one: **a path you name is always
  scanned** — the default exclusions and the allowlist exist to stop a directory
  walk reading a million vendored files, and were never a veto over an argument —
  and **zero files scanned is never success**, now exit `2`, because nothing was
  found *and* nothing was looked at. (#71)

- **The private-key detector could not fire outside a `.env` file.**
  `-----BEGIN RSA PRIVATE KEY-----` and its four siblings went undetected in every
  source and `.pem` file. `extract_tokens` splits on whitespace and keeps only
  tokens longer than 20 characters, and the header splits into `-----BEGIN`,
  `RSA`, `PRIVATE`, `KEY-----` — every piece too short to survive. Undetectable in
  exactly the files private keys live in.

  Fixed by making the built-in detectors **rules on the same engine as custom
  ones**, matched against whole lines through `PatternSet`. Custom
  `[[scan.patterns]]` were never affected, so a rule a user wrote was strictly
  stronger than one evnx shipped — that was the real defect. A dead
  `get_patterns()` table of ~20 detectors, which nothing called while a
  hand-written `Regex::is_match` chain did the work, is gone with it. (#72)

- **`evnx migrate`'s missing-file hint named `--env`, a flag it does not have.**
  It is `--source-file`. (#70)

- **The crate no longer ships environment files.** `.env.backup` and
  `.envx/placeholders.json` were committed in March 2026 and shipped to crates.io
  in 0.5.0, 0.5.1 and 0.5.2, because this repository's own `.gitignore` used the
  narrow `.env`/`.env.local` convention that `evnx init` had already moved away
  from. The repo now uses the entries `evnx init` writes, and CI fails if
  `cargo package --list` contains either path. Published versions cannot be
  altered; this stops it recurring. (#73)

- **npm publishing downloaded every artifact in the release run, not just the
  binaries.** `docker/build-push-action` uploads a build record of its own — a
  `.dockerbuild` blob that is not a plain zip — and unzipping it killed the 0.5.2
  npm publish with `ADM-ZIP: Invalid or unsupported zip format`. Two earlier
  failed tags had hidden it, because the docker job only produced one once the
  release got that far. Filtered to `^evnx-`. (#69)

- **npm publishing now reads the registry back instead of trusting the publish
  step.** `npm publish` returning 0 means the tarball was accepted — not that the
  version resolves, and not that the `latest` dist-tag moved. The smoke test also
  gave up after 90 seconds, so 0.5.2 published correctly to all six packages and
  went red anyway.

  The registry is now polled with a 300-second budget and the install runs once,
  after it is known to be there. Three things are newly checked: that `latest`
  actually points at the new version (the test installed a pinned version, so a
  stale tag was invisible), that **all five platform packages** resolve — they are
  `optionalDependencies`, which npm skips without failing, so a missing one gave a
  clean install and a binary absent at runtime on that architecture — and that
  `evnx --version` prints what was published. A failed upstream release is also a
  failure here rather than a silent skip, which used to leave a green check beside
  a red release. (#75)

- **An escaped `\"` no longer ends a multiline value.** `Parser::is_closed_quote`
  tested `ends_with('"')`, so for `B="line1 \"q\"` the final character *was* a
  quote — the trailing one of an escaped `\"` — and the parser concluded the value
  had closed, reporting `Invalid format at line 2: missing '=' separator` on the
  continuation line. The check now requires the run of backslashes before the
  closing quote to be of even length. Single-quoted and backtick values are
  literal and were never affected.

  The same bug had a second site: the continuation branch used
  `strip_suffix(ml_quote)`, so a value could survive its opening line and then be
  cut short by a continuation line ending in `\"`. Both now go through one shared
  function, along with `evnx doctor` — see below. (#77)

- **`evnx doctor` no longer reports the continuation lines of a multiline value as
  `invalid syntax`.** It checked `.env` syntax line by line, with no notion of a
  value spanning lines, so a PEM key produced two or three complaints about a file
  that `validate`, `convert` and `scan` all accepted. It now tracks the open quote
  using the parser's own helpers, so the two cannot disagree about where a value
  ends.

  `doctor` also now reports a quoted value whose quote never closes. The
  line-based check could not represent that at all, so it called such a file clean
  while `validate` failed on it — the same disagreement in the opposite direction. (#77)

### Changed

- ⚠️ **Escape sequences in a multiline double-quoted value are now interpreted,
  matching the single-line behaviour.** The accumulated value was inserted raw, so
  `"x\ty"` produced a tab on one line but a literal backslash and `t` across two —
  the same quote character with different escape rules depending on the line count,
  which also made `\"` inexpressible in a multiline value at all.

  **This changes existing values.** A multiline double-quoted value containing a
  backslash now resolves it. PEM keys, certificates and base64 blobs contain no
  backslashes and are unaffected; a multiline JSON value with `\n` or `\"` inside
  it is not. Use single quotes for literal content. (#77)

### Documentation

- **The README said multiline and array values "will not parse correctly".** Two
  of its three examples parse fine, and multiline values have worked all along —
  the claim came from a verification step that read an exit code without reading
  the message: it wrote a two-line value, ran `evnx validate --env .env.ml`, got
  exit `2` and recorded a parse error. The `2` was `.env.example does not exist`;
  validate never parsed the file.

  The claim had spread into the planning material, where it became a roadmap item
  proposing "parser support for quoted multi-line values" — work to build a
  feature that already existed. It also meant the README contradicted the docs
  site, where `concepts-migrate-intro.mdx` correctly said multi-line values are
  handled. Rewritten from what the binary actually does. (#76)

## [0.5.2] - 2026-09-25

**Still release engineering. No source has changed since 0.5.0.**

### Why this exists

0.5.1's fix for the aarch64-musl build introduced a second one. The build step
branched with a shell conditional:

```sh
if [ "$TARGET" = "aarch64-unknown-linux-musl" ]; then cross build ...; else cargo build ...; fi
```

The Windows runner defaults to PowerShell, which parsed it as a syntax error:

```
ParserError: Missing '(' after 'if' in if statement.
```

The `Package` step immediately below has carried `shell: bash` for exactly this
reason, so the precedent was already in the file.

### Fixed

- The build is now **two steps with `if:` expressions** rather than one step with
  a shell conditional. A GitHub `if:` needs no shell, so it cannot break this way
  on any runner.
- **`fail-fast: false`** on the target matrix. The Windows failure cancelled the
  other six builds, so a tag that broke on one platform said nothing about the
  rest — and `release.yml` can only be exercised by tagging. Information per
  attempt is worth more here than runner minutes.

### Version history, since three patches look alarming

| Version | crates.io / PyPI | npm, Homebrew, Scoop, winget, GHCR |
|---|---|---|
| 0.5.0 | published | blocked — aarch64-musl had no C toolchain |
| 0.5.1 | published | blocked — the fix for that broke Windows |
| 0.5.2 | published | **the one to use** |

⚠️ **0.5.0, 0.5.1 and 0.5.2 are the same code.** If you already have 0.5.0 or
0.5.1 from crates.io or PyPI, nothing is wrong with it and there is nothing to
do. The other five channels go straight from 0.4.0 to 0.5.2.

Each version exists because crates.io and PyPI publish from workflows separate
from the binary build, so they succeeded while the binary build failed — and a
published version number can never be reused.

## [0.5.1] - 2026-09-25

**A release-engineering fix. No code changed between 0.5.0 and 0.5.1.**

### Why this exists

v0.5.0's tag build failed on `aarch64-unknown-linux-musl`:

```
error occurred in cc-rs: failed to find tool "aarch64-linux-musl-gcc"
```

`musl-tools` provides `musl-gcc` for x86_64 only. It does not provide the
aarch64 musl cross compiler, and `ring` — pulled in by rustls via reqwest, so
present in every `--all-features` build — runs a build script that needs a C
compiler for the target. The target was new in v0.5.0 and had never built.

Every other job in `release.yml` declares `needs: build`, so one broken target
took the GitHub Release, the container image, Homebrew, Scoop, winget and npm
down with it. **crates.io and PyPI publish from separate workflows and were
unaffected** — which is why 0.5.0 exists on those two and nowhere else.

⚠️ **If you installed 0.5.0 from crates.io or PyPI, nothing is wrong with it.**
0.5.1 is the same code. Every other channel goes straight from 0.4.0 to 0.5.1.

### Fixed

- `aarch64-unknown-linux-musl` now builds through `cross`, which runs in a
  container that already carries the toolchain — less brittle than fetching one
  from a third-party host.
- **CI now compiles the release targets.** It previously built none of the
  seven, so a target that could not compile was discoverable only by pushing a
  tag — at which point it blocks five channels. The two musl targets are built
  on every PR, since they are the ones that cross-compile with a C toolchain.

## [0.5.0] - 2026-09-25

The command-review release. Every command was run against a real build and
compared with its published guide; where the two disagreed, one of them was
wrong and got fixed. 31 pull requests (#29–#59).

**Full write-up: [docs/releases/v0.5.0.md](docs/releases/v0.5.0.md).** Entries
below are one line each; the detail, including how each was found, is there.

### Security

⚠️ **`evnx validate --fix` generated predictable secrets and called them
secure.** `generate_secure_secret` returned `SystemTime::now().as_nanos()`
XORed with a constant, under a comment reading *"replace with crypto RNG in
production"*. 48 of the 64 hex characters were always `0`, and three runs
seconds apart differed only in their last few — roughly 25 bits, of *time*
rather than randomness, searchable by anyone who knew the day. Now 32 bytes
from the OS CSPRNG via `getrandom`.

**If `evnx validate --fix` ever generated a `SECRET_KEY` for you, rotate it.**

⚠️ **Five commands reported success while doing nothing, or the wrong thing.**
These are the reason to upgrade rather than wait.

- **`evnx migrate --to github` never encrypted anything.** It base64-encoded the
  plaintext and posted it as `encrypted_value`. Now a real libsodium sealed box.
  **Rotate any secret pushed to GitHub by an earlier version.**
- **`evnx sync` wrote real values into `.env.example`** when creating one, then
  advised committing it. Placeholders are now the default.
- **`evnx scan` never read `.env.production`** — or any dotted variant. A
  directory with `.env` and `.env.production` scanned only the first and reported
  a completed scan.
- **`evnx scan <unwalkable path>` printed "✓ No secrets detected"** and exited 0.
- **`evnx migrate` with no `--to` guessed.** With no terminal it silently picked
  the **first** destination in the list and exited 0, printing a plan for
  somewhere the user had never chosen.

### Fixed — from the DevRel review of 2026-09-24

Every command re-checked against every guide, each claim verified independently
before acting. Write-up and verification in `evnx-devrel-review/`.

- **`evnx init` wrote a `.env.example` that could not be appended to.** No
  trailing newline, so the next line fused onto the final comment and the
  variable silently disappeared. `evnx add` was immune, which is why it
  survived — evnx's own documented next step hid it.
- **`evnx validate --fix` exited 1 after fixing everything.** It counted the
  issues found on entry and never recounted, so `validate --fix && deploy`
  never reached `deploy`, while the next plain `validate` exited 0.
- **`--validate-formats` rejected every non-HTTP URL.** `postgresql://`,
  `redis://` and `amqp://` were all "not a valid URL" — including the
  `DATABASE_URL` that `evnx init --with postgresql` had just written. There
  were two URL definitions in one binary; there is now one.
- **`doctor` called `export FOO=bar` invalid** while the parser accepted it,
  and reported only the first bad line. Both fixed — plus a third disagreement
  the new cross-check found on its first run: the parser refused a leading
  underscore, which POSIX allows.
- **Findings came out in a different order every run** — `HashSet::difference`
  with Rust's randomised hasher. `sync` had the same bug, and there it *writes*
  that order into `.env.example`, so two developers syncing one file produced
  two different files.
- **A key written twice vanished in silence.** Last-wins is kept; the silence
  is not. `validate` now names the lines and says which one takes effect.
- **SARIF put the variable name inside the `ruleId`**, so every new variable was
  a new rule to GitHub and no dismissal ever stuck. Adds `rules[]` with help
  links and `partialFingerprints`, so an alert survives a line moving above it.
- **`completions` answered an unusable argument with 1**, bypassing the
  centralised exit-code mapping. Now 2, like everything else.
- **`convert --help` was backwards about kubernetes** — it respects `--base64`,
  emitting `stringData:` without it.
- **`cloud status` promised a token renewal it had no way to verify**,
  contradicting `evnx auth status` on the same machine.
- **`init --detect` conflicted with `--yes`**, which it already implies.
- **Fourteen flags had no help text at all**, including `--format` on `validate`
  and `scan` — the two flags that make evnx usable in CI, neither naming `json`,
  `sarif` or `github`. The prose already existed, accurately, in the guides.
- **`backup` and `restore` disagreed about how a passphrase arrives.** `restore`
  honoured `EVNX_PASSWORD`; `backup` ignored it, so a scheduled backup had no way
  to supply one except writing it to disk — while the restore it fed needed no
  file at all. `backup` now accepts it, and each command accepts the other's flag
  spelling (`--key-file` / `--password-file`).
- **One key file could produce two different passwords.** `backup --key-file`
  Base64-encodes a binary key file before Argon2id; `restore --password-file`
  read the same file as UTF-8 and stripped a trailing newline. A binary key file
  therefore wrote a backup that could not be opened with the file that wrote it,
  and the only symptom was a failed decryption. Both sides now use one reader.
- **`evnx scan` claimed a value matched a live key format when nothing had read
  the value.** Every high-confidence finding carried "matches a live key format,
  not a placeholder", including ones reached purely by the variable's *name* —
  so `NEXTAUTH_SECRET=dev-not-a-real-secret` was reported as a live key. That
  line is what tells someone to drop everything and rotate; attaching it to a
  name match teaches people to ignore it. Name-based findings now say so.
- **`migrate --dry-run` reported a migration that had not happened.** The summary
  said `✓ 0 command(s) generated` while printing the commands, then followed it
  with "verify secrets were set" and "redeploy your project". It now reports what
  it previewed and points at the run that would apply it.
- **`convert --help` printed its examples as unusable Markdown** — a fenced block
  in a doc comment, which clap renders verbatim, so the fence markers and the
  shell line-continuations landed inline on one collapsed line. The one place in
  the CLI where copying an example could not work.

### Fixed — validate's blind spots

⚠️ **`evnx validate` said nothing about the credentials `evnx init` had just
generated.** Two independent gaps, and together they meant a fresh
`evnx init --with nextjs,postgresql` followed by the documented
`cp .env.example .env` produced a `DB_PASSWORD` and a `NEXTAUTH_SECRET` still
holding placeholders — and `validate` passed it without a word. A forgotten
password reaching production is the single thing this command exists to prevent.

- **The placeholder list did not know evnx's own placeholders.** `init` writes
  `your_<name>_value`; the list held `your_key_here`, `your_secret_here` and
  `your_token_here` — the suffix is `_here`, not `_value`. Now any `your_*`.
- **The weak-secret check only ever looked at one variable.** It was
  `env_vars.get("SECRET_KEY")` — a single hardcoded lookup — so `JWT_SECRET=123`,
  `SESSION_SECRET=weak` and `DB_PASSWORD=dev` all validated clean. Now every
  credential-shaped name. The length floor is split by role: 32 characters for a
  framework signing key, 16 for everything else, because an AWS access key **ID**
  is 20 characters by specification and is not weak.
- **A generated secret could be called weak by the command that generated it.**
  `1234` and `abcd` are ordinary hex, so roughly one run in 500 produced a
  64-character secret containing one. A uniformly hex or base64 value is now
  exempt from the word list.
- **`validate --fix` reported a placeholder as a completed repair.** Adding a
  missing key can only insert `your_value_here`; the key exists, the value does
  not. It now says so rather than printing the fix directly above the finding
  that contradicts it.
- **`--fix` swapped one placeholder for a vaguer one and called it a fix.**
  Recognising `your_*` meant `--fix` began "repairing"
  `DB_NAME=your_db_name_value` into `DB_NAME=your_value_here` — discarding the
  only hint the line carried, and reporting it directly above the finding it had
  not resolved. evnx can invent a secret, a URL, an email and a port; it cannot
  invent a database name, and no longer offers to.
- **`--fix` repaired at most one weak secret per run, and only if it was called
  `SECRET_KEY`.** The fixer carried the same hardcoded lookup as the check.
  `DB_PASSWORD` and `API_TOKEN` are now treated as credentials too, so `--fix`
  generates real values for them instead of declining.

### Fixed — the generated `.env` is now readable by evnx

⚠️ **`evnx init` told you to run `evnx validate`, and doing so reported every
variable missing.** `init` wrote `.env` with every assignment commented out as
`# TODO: DB_HOST=localhost`, while `.env.example` held the same variables
active — so the parser saw nothing in the file `init` had just created:

```
3. Run 'evnx validate' to check configuration     <-- init's own next step

✗  Missing required variable: DATABASE_URL
✗  Missing required variable: DB_HOST
... all six                                        exit 1
```

It also made `init`'s first instruction — *"Edit .env and replace placeholder
values"* — untrue, since there were no values in `.env` to replace. `.env` and
`.env.example` now carry the same assignments, and `validate` reports what
actually needs attention: `DB_NAME looks like a placeholder`.

- **`evnx add` reported variables the parser could not see.** Same cause:
  `add service postgresql` printed "Added 6 variables", wrote six `# TODO:`
  comments, and `validate` — run immediately after — called all six missing. Two
  commands contradicting each other in consecutive steps.
- **`evnx sync` no longer just says "up to date" when the source is empty.** A
  blank `.env` beside a populated `.env.example` is more likely a truncated file
  or the wrong directory than a steady state, so it now says so and points at
  `--direction reverse`. Still exit `0` — a notice, not a failure.
- `evnx add` writing into an empty `.env` no longer opens the file with three
  blank lines.
- **A build missing features now says which, and how to get them.** `backup`,
  `restore`, `migrate`, `auth`, `vault` and `cloud` are compiled out of the
  command list when their feature is off, so `evnx backup` answered with clap's
  bare *"unrecognized subcommand"*. Each module contained a "feature not enabled"
  hint written for exactly this case, and all of them were unreachable — there
  was no command left to dispatch to. `evnx --help` now names what is missing.
  Only `cargo install evnx` is affected: every prebuilt binary ships
  `--all-features`.
- **A real provider key is no longer called weak.** The weak-word list was a
  plain substring match, so `abcd` occurring inside a 62-character SendGrid key
  reported *"too weak or predictable"* — with the advice *"Run: openssl rand
  -hex 32"*, which would replace a working credential with a random string. A
  weak word now has to make up at least a fifth of the value to count. This
  replaced a charset heuristic added in the same release, which was fragile in
  two ways found within a day of each other: it knew the separators `+/=-_` but
  not `.`, and it required a digit, so dotted tokens and digit-free keys both
  fell through.

### Fixed — reported issues

- **A file that is absent is no longer reported as a file that failed to parse**
  ([#12](https://github.com/urwithajit9/evnx/issues/12)). `evnx diff` with no
  `.env.example` said *"Failed to parse .env.example"*, sending you after a
  syntax error in a file that does not exist; `validate` printed the OS error
  twice on top of that. Both now name the file and say how to create it. A file
  that really is malformed still reports the line — which `diff` had been
  dropping, because it printed its error without the cause chain.
- **`evnx migrate` no longer reports a migration that did not happen**
  ([#13](https://github.com/urwithajit9/evnx/issues/13)). An empty source exited
  `0` with no docs link, and named the source *kind* (`env-file`) rather than the
  file — so it could not distinguish an empty file from the wrong directory.
  Both it and a filter that matches nothing are now errors, as they already were
  in `evnx cloud run`.
- **`--skip-existing` and `--overwrite` are refused where they cannot work.**
  Eight of nine destinations only print commands, so they cannot know what
  already exists at the destination; they accepted both flags in silence.
  `--to github-actions` is the one that uploads, and honours them — its dry run
  now also counts what it previewed instead of reporting zero.
- **`evnx add custom` can no longer write a file evnx cannot read**
  ([#10](https://github.com/urwithajit9/evnx/issues/10), item 4). The variable
  name came straight from the prompt unvalidated, so entering `NODE_VERSION=22`
  wrote `# TODO: NODE_VERSION=22=22`. The parser had always refused such a key;
  it was never asked. Entering a name with `=` now suggests the name you meant.
- **`scan`'s machine formats made the claim its terminal output had stopped
  making.** `--format json` returned identical fields for a name match and a
  value match, and `--format github` still said *"matches"* and *"Rotate this
  credential"* for a finding reached purely by the variable's name. JSON gains
  `matched_by: "value" | "name"` (additive — no existing consumer breaks) and the
  annotation now says the value went unchecked.
- Generated `.env` files no longer carry two leading spaces on their
  `# (required)` comments — the one ragged edge in otherwise column-aligned
  output.

⚠️ **Behaviour changes worth knowing before you upgrade CI:**

- `evnx validate` now flags unfilled `your_*` placeholders and weak secrets in
  any credential-shaped variable. A `.env` that passed before may now fail —
  which is the point, but it is a change.
- `evnx migrate` exits `2` instead of `0` when there is nothing to migrate.

### Added

- **`evnx spec`** — a `[vars]` contract saying what each variable *is*: required,
  secret, its format, which environments need it. Read by `validate`, `scan` and
  `sync`. `evnx spec init` infers it from the files you already have.
- **`evnx cloud run -- <cmd>`** — decrypt a vault into a subprocess. Nothing on
  disk, nothing in shell history, nothing in `ps`. `--include`/`--exclude` narrow
  what the child sees; the child's exit code comes back unchanged.
- **`evnx vault share`, `members`, `role`, `revoke`** — team access, wrapped with
  hybrid X25519 + ML-KEM-768. Revocation re-keys the vault.
- **`evnx scan --pattern` and `[[scan.patterns]]`** — your own secret formats,
  matched in one `RegexSet` pass so declaring rules stays close to free.
- **`.evnx.toml` is now read.** The loader existed and nothing called it.
  Precedence is flag > config > default; lists combine; settings that weaken
  scanning are announced on every run.
- **`--env-name production`** across `validate`, `scan`, `diff`, `sync`,
  `convert`, `backup` and `template`. `diff --env-name production --against
  staging` compares two real environments.
- **`evnx sync --check`** — a CI gate with 0/1/2 exit codes, and `--format json`.
- **`evnx doctor --fix`, `--path`, `--strict`** — the auto-fix had worked since
  doctor shipped, reachable only via `EVNX_AUTO_FIX=1`.
- **`evnx init --detect`, `--from-source`, `--with`, `--list-components`** —
  `--from-source` builds the template from what the code actually reads.
- `evnx scan --severity`, a `summary` object in `scan --format json`, and golden
  files pinning every machine-readable output.

### Fixed

- `evnx migrate` no longer claims `✓ N uploaded` for the eight destinations that
  only print commands. `--dry-run` runs headless.
- `evnx add` warns when the `.env` it wrote to is not covered by `.gitignore`.
- `evnx template` refuses unresolved placeholders under `--strict`; `{{ VAR }}`
  with spaces and `|default:` both work.
- `evnx init` and `doctor` cover every env file, not just `.env`.
- `evnx add blueprint <unknown>` lists the blueprints instead of saying "run
  `evnx init`" — an interactive prompt, and so unusable in the scripts where
  `--yes` is passed. `evnx init --blueprint <unknown>` already listed them.
- `evnx add` no longer writes an orphaned `  # (required)` line detached from
  the variable it describes, and the files it writes end with a newline.
- Benchmarks compile again; `install.sh` no longer depends on JSON formatting.
- CI lints `--all-targets`, so test code is checked too. It was not before, and
  an `Assert` whose result was dropped — asserting nothing — sat unnoticed.

### Changed

- **`evnx validate --pattern` was removed** — its implementation was a discarded
  argument. Use `--env-name`.
- **`evnx scan` exit codes are now 0 / 1 / 2.** `2` means the scan could not be
  completed, and is not a louder `1`. `--exit-zero` suppresses `1` only.
- ⚠️ **An error is now exit `2` in every command, not `1`.** `scan`, `diff`,
  `doctor` and `sync --check` already used `2` for "could not run, so there is
  no verdict". Everything else inherited Rust's default, which numbers any error
  `1` — the code `validate` uses for *invalid*, `diff` for *differences found*
  and `sync --check` for *drifted*. So `evnx validate --env ./missing.env`
  reported **validation failed** for a file it never opened, and a typo'd
  `--env-name` did the same in `validate`, `diff`, `sync`, `convert`, `template`
  and `backup`. A malformed `.evnx.toml` did it in every command at once.
  **Findings are unchanged:** a real validation error is still `1`, differences
  still `1`, a secret still `1`, success still `0`.
- `evnx doctor` gained `--format`; `EVNX_OUTPUT_JSON=1` still works and the flag
  wins when both are given.

---

## [0.4.0] - 2026-09-15

> ⚠️ **Corrected 2026-10-08.** "Mathematically unable to read it" below is
> overstated, and the sentence is left as published rather than rewritten.
> A server that can write its own database can choose the key your *next* push
> is encrypted under — the client decides how to unwrap from fields the server
> sends. What is already stored still stays closed. See `SECURITY.md`.

Zero-knowledge encrypted cloud sync. Push a `.env` to a server that is
**mathematically unable** to read it, and pull it on any machine or in any
pipeline.

Everything here is behind `--features cloud`, which is **off by default** and not
enabled in the prebuilt npm / PyPI / Homebrew / Scoop binaries. `cargo install evnx`
produces a byte-identical binary to 0.3.8 in behaviour — no existing command
changed.

### Added

- **`evnx auth`** — `register`, `login`, `logout`, `status`. Authentication is
  SRP-6a: the password never leaves the machine, and the server must prove it
  holds your verifier before any session is stored.
- **`evnx auth totp`** — `enable` (with a scannable QR), `disable`,
  `recovery-codes`. `disable` and `recovery-codes` require a current second
  factor rather than a live session, so a stolen session cannot strip 2FA from an
  account.
- **`evnx auth sessions`** — `list`, `revoke`, `revoke-others`. Revocation kills
  the refresh tokens and blocklists the session, so an outstanding access token
  stops working immediately rather than lingering for its remaining lifetime.
- **`evnx auth token`** — `create`, `list`, `revoke`. API tokens for CI, scopable
  to one vault and to read-only. Supplied to the CLI via `EVNX_TOKEN`.
- **`evnx vault`** — `create`, `list`, `delete`. A vault holds one `.env`,
  versioned. Its key is generated locally and wrapped under your master key
  before it leaves the machine.
- **`evnx cloud`** — `push`, `pull`, `history`, `link`, `unlink`, `status`.
  `push` encrypts the file's **raw bytes**, so comments, ordering, quoting and
  whitespace survive a round trip unchanged.
- **`evnx cloud link`** binds a directory to a vault via `[cloud] vault` in
  `.evnx.toml`, so `push` and `pull` need no `--vault`. Written with a
  format-preserving TOML editor: your comments and unrelated settings survive.
  Safe to commit — a vault name is not a secret, and sharing it means a
  teammate's pull lands in the same place.
- **`evnx cloud status --ping`** exits non-zero when the server is unreachable,
  so it works as a health check. Without `--ping` it reads local files only and
  works offline.
- `rust-version = "1.85"` is now declared. Verified by building on it.

### Security

- **Credentials are stored at mode 0600** in `~/.config/evnx/credentials.json`,
  and the permissions are re-checked on every read — a file found readable by
  anyone else is tightened, with a warning that the tokens should be treated as
  exposed.
- **Plain `http://` is refused** for anything but a loopback address. Access and
  refresh tokens travel in request headers, and a refresh token lives 30 days.
- **Nothing that can decrypt a vault is ever written to disk.** The master key,
  vault keys and the private key are derived in memory, used, and dropped. A
  stolen `credentials.json` buys an authenticated session, and the API answers it
  with ciphertext.
- **No `--password` flag exists**, so a master password cannot reach shell
  history. Commands prompt, or read `--password-stdin`.
- Clears five advisories that were live in the dependency tree, four of them in
  the TLS stack the cloud feature uses: `RUSTSEC-2026-0104`, `-0099`, `-0098`,
  `-0049` (rustls-webpki) and `RUSTSEC-2026-0285` (rustls). Removes `atty`, which
  is unmaintained and carried `RUSTSEC-2021-0145`, in favour of
  `std::io::IsTerminal`.
- A `cargo audit` job was added to CI. Its absence is why those advisories went
  unnoticed.

### Changed

- `evnx --features cloud` roughly doubles the binary, 3.6 MiB → 7.2 MiB, and adds
  ~118 crates. This is why `cloud` is not in `full` and not in the prebuilt
  binaries.

### Known limitations

- **Vault sharing is not included.** Shared vault keys are wrapped with X25519,
  which is not post-quantum safe; a hybrid ML-KEM wrap lands before sharing
  ships. Solo vaults are unaffected — they are wrapped with Argon2id and
  XChaCha20, which are symmetric throughout.
- **A previously installed evnx can shadow the cargo one.** A package-manager
  install often sits earlier in `PATH` than `~/.cargo/bin`, so
  `cargo install evnx --features cloud` appears to succeed while the old binary
  still answers. Diagnose with `which -a evnx`.
- **One `.env` file at a time**, unchanged from 0.3.x: `evnx scan` does not
  discover `.env.prod`, `.env.production`, `.env.local` or `.env.staging` when
  scanning a directory. `validate` and `diff` accept them via `--env`.

---

## [0.3.8] - 2026-03-30

### Added

- `evnx backup --key-file <PATH>` — reads encryption password from a file
  for fully non-interactive CI/CD pipelines. UTF-8 content is trimmed of
  surrounding whitespace; binary content is Base64-encoded before Argon2id.
- `evnx backup --keep <N>` (default: 3) — rotates existing backup files before
  each write, preserving the last N backups. Set `--keep 0` to disable rotation.
- `evnx backup --verify` — re-decrypts the backup immediately after writing and
  compares byte-for-byte against the source. Exits with code 6 on mismatch.
- `BackupError::VerifyFailed` — new typed error variant, exit code 6.
- Exit codes table in `evnx backup --help` covering codes 0–6.
- `evnx restore --inspect` — decrypt a backup and list variable key names
  without writing any files. Values are never displayed.
- `evnx restore --password-file <path>` and `EVNX_PASSWORD` environment
  variable for non-interactive restore in CI/CD environments.
- Argon2id progress spinner during the key-derivation step of `evnx restore`.
- Structured exit codes for `evnx restore` covering codes 0–6.

### Changed

- `backup.rs` refactored into `backup/` module — split into `mod.rs`,
  `core.rs`, and `error.rs` following the same structure as `restore/`.
- Password memory safety — password string now wrapped in a `ZeroizeOnDrop`
  RAII guard inside `backup_inner`, guaranteeing zeroization on all exit paths
  including `?`-propagated errors and panics.
- Argon2id spinner replaces static `println!("Encrypting…")` in backup,
  matching the restore command. Suppressed when `--verbose` is active.
- `evnx restore` internal architecture split into `core`, `source`, and
  `error` modules — pure logic is independently testable without a terminal.
- `evnx restore --verbose` now emits a diagnostic line at every pipeline stage
  instead of a single line at startup.
- Password, decrypted content, and ciphertext blob are all zeroized via RAII
  guard on every exit path including panics.
- Consistent header and success summary formatting across backup and restore
  using shared `ui::` helpers.

### Fixed

- Off-by-one in `rotate_backups` — loop range was `(1..keep)`, stopping one
  position short and silently destroying the oldest backup. Corrected to
  `(1..=keep)`.
- `evnx restore <directory>` now reports a clear "not a regular file" error
  instead of a confusing IO message.
- `encrypt_content` re-export visibility corrected to eliminate unused-import
  warning in production builds.

### Security

- Password zeroization is now unconditional on all exit paths via `ZeroizeOnDrop`.
  The previous implementation had a narrow panic window between password
  acceptance and manual `zeroize()` after encryption.

**Full Changelog**: https://github.com/urwithajit9/evnx/compare/v0.3.7...v0.3.8

---

## [0.3.7] - 2026-03-20

### Fixed

- Scoop and Winget publish jobs moved from standalone workflow files into
  `release.yml` as inline jobs. Standalone `release: published` workflows
  never triggered because GitHub suppresses that event when a release is
  created by `GITHUB_TOKEN` inside a workflow.
- Scoop manifest `architecture.url` was writing a literal `$version` string
  instead of the real version number due to incorrect heredoc escaping.
  Corrected to use `${VERSION}` in the architecture block and `\$version`
  only in the autoupdate block where Scoop expects its own template variable.

**Full Changelog**: https://github.com/urwithajit9/evnx/compare/v0.3.6...v0.3.7

---

## [0.3.6] - 2026-03-19

### Added

- Windows package manager support via two new publish channels:
  - Scoop (user-local, no admin required): `scoop bucket add evnx https://github.com/urwithajit9/scoop-evnx && scoop install evnx`
  - Winget (system-wide): `winget install urwithajit9.evnx`
  - Both channels auto-update on every `v*` tag release via GitHub Actions.
- `evnx pre-commit` subcommand for Git pre-commit hook integration. Supports
  validation, secret scanning, and format checks before commit. An example
  hook script is provided in `scripts/`.
- All CLI `--help` outputs now include a link to the corresponding docs page
  at `https://www.evnx.dev/guides/<command>`. Error messages also link to
  relevant docs pages for faster resolution.
- Windows installation guide: https://www.evnx.dev/guides/install/windows
- Pre-commit integration guide: https://www.evnx.dev/guides/pre-commit

### Fixed

- Scan command panic: resolved `thread 'main' panicked at 'index out of bounds'`
  when scanning empty or malformed `.env` files (#142).
- Secret detection false positives: common placeholder values such as
  `your_key_here`, `CHANGEME`, and `***` are no longer flagged.
- Windows path resolution: `.evnx.toml` config lookup now resolves correctly
  on Windows systems.
- SHA256 validation: fixed checksum verification for cross-platform tarball
  downloads.
- Release workflow: `.zip` and `.zip.sha256` artifacts were produced during the
  build but never copied into the GitHub Release assets. Both Scoop and Winget
  installer URLs would 404 on every run. The asset preparation step now copies
  all `*.zip*` files alongside `*.tar.gz*` files.
- Scoop manifest: `bin` field referenced `evnx.exe`, which does not exist
  inside the archive. Corrected to `evnx-x86_64-pc-windows-msvc.exe` with an
  alias mapping it to the `evnx` command.
- Scoop workflow commit step: bare `$VERSION` shell variable was undefined in
  the commit step context. Replaced with `${{ steps.version.outputs.VERSION }}`.
- Scoop workflow hash source: manifest was fetching the `.tar.gz.sha256` file
  for the Windows ZIP installer. Corrected to fetch `.zip.sha256`.

### Changed

- Release workflow now produces `.zip` and `.zip.sha256` alongside `.tar.gz`
  for the Windows target, required for Scoop and Winget compatibility.
- Binary size reduced by approximately 12% using `cargo build --release --strip`.
- Error messages improved with actionable suggestions and direct links to docs.
- Secret scanning patterns updated to detect current AWS, Azure, and GitHub
  token formats.
- Pre-commit hooks run in an isolated subprocess to prevent environment leakage.

### Packaging

| Channel  | Install command                                      | Auto-update |
|----------|------------------------------------------------------|-------------|
| Scoop    | `scoop install evnx`                                 | Yes         |
| Winget   | `winget install urwithajit9.evnx`                    | Yes         |
| Homebrew | `brew install urwithajit9/evnx/evnx`                 | Yes         |
| Cargo    | `cargo install evnx`                                 | Yes         |
| PyPI     | `pipx install evnx`                                  | Yes         |
| npm      | `npm install -g @evnx/cli`                           | Yes         |

**Full Changelog**: https://github.com/urwithajit9/evnx/compare/v0.3.5...v0.3.6

---

## [0.3.5] - 2026-03-16

### Fixed

- PyPI Linux wheel build matrix reduced to x86_64 only. aarch64 and armv7
  targets were removed because cross-compilation inside the manylinux Docker
  container fails when the migrate feature is enabled — reqwest pulls rustls
  which pulls ring, and ring's ARM assembly fails to compile in the
  cross-compilation environment. x86_64 builds natively and is unaffected.
  ARM Linux users can install via the curl script or cargo instead:
  `curl -sSL https://raw.githubusercontent.com/urwithajit9/evnx/main/scripts/install.sh | bash`
  or `cargo install evnx --features full`.

## [0.3.4] - 2026-03-16

- fix: switch reqwest to native-tls, ring removed from dependency tree


## [0.3.3] - 2026-03-16

### Fixed

- PyPI aarch64 wheel build failure caused by ring crate assembly
  cross-compilation error. Added RING_PREGENERATE_ASM=1 env var to
  maturin linux build job and switched reqwest to rustls-tls-native-roots
  to avoid ring dependency during cross-compilation.
- npm smoke test timing increased to handle registry replication delay.

## [0.3.2] - 2026-03-16

- fix: add features=["full"] to pyproject.toml [tool.maturin]
  so PyPI wheel includes migrate, backup, restore commands

## [0.3.1] - 2026-03-16

Patch release fixing PyPI distribution and Homebrew automation. No changes to
the CLI itself — only release infrastructure and documentation.

### Fixed

- PyPI wheels were published without optional features (`migrate`, `backup`,
  `restore`). All maturin build jobs now include `--features full`, so
  `pipx install evnx` installs the full command set.
- `update-homebrew-tap` job in `release.yml` was incorrectly indented as a
  nested key inside the `release` job. It was never executing. Moved to the
  correct top-level position under `jobs:`.
- Homebrew Formula `install` block updated from `Dir["evnx-*"].first` glob to
  explicit per-platform binary names for reliable installs.

### Added

- Homebrew tap support: `brew install urwithajit9/evnx/evnx`.
  The `update-homebrew-tap` job in `release.yml` now automatically updates
  `urwithajit9/homebrew-evnx` with the correct version and SHA256 checksums
  on every release.
- Homebrew install instructions added to README and release notes template.

### Changed

- README installation section restructured with per-OS pipx setup instructions
  covering macOS, Ubuntu/Debian (including the PEP 668 explanation for 22.04+),
  older Ubuntu (20.04), and Windows.
- Release notes template updated to include the Homebrew install command.

---

## [0.3.0] - 2026-03-14

This release is a comprehensive refactor. The focus is on command consistency,
improved test coverage, and breaking changes to several commands that had
accumulated technical debt from the initial prototype. Users upgrading from
0.2.x should review the breaking changes below before updating.

### Breaking changes

- `evnx init` no longer accepts `--stack` or `--services` flags. The command
  is now fully interactive, using a TUI with three modes: Blank, Blueprint,
  and Architect. Run `evnx init` with no arguments to start.
- `evnx add` interactive flow has been revised. Previous flag-based usage is
  not guaranteed to be compatible.
- Several internal argument names and output formats were normalised for
  consistency across commands. Run `evnx <command> --help` after upgrading.

### Changed

- `evnx init` refactored to interactive TUI with Blank / Blueprint / Architect
  modes replacing the previous `--stack` and `--services` argument approach.
- All commands reviewed and refactored for argument consistency and improved
  error output.
- Test suite significantly expanded across all command paths.

### Fixed

- Shell syntax error in Windows binary extraction during npm publish workflow.
- Dead CHANGELOG link removed from GitHub release notes template.
- npm platform packages now include a stub README to reduce search noise on
  npmjs.com.
- npm install instructions corrected to use `@evnx/cli` package name
  (previously showed unscoped `evnx` which does not exist on npm).
- All documentation and install scripts updated from `dotenv.space` to
  `evnx.dev` domain.

### Added

- `CHANGELOG.md` added to repository.
- Auto-generated "What's Changed" section appended to GitHub releases via
  `generate_release_notes: true`.
- npm badge and PyPI badge added to README.
- `workflow_dispatch` added to `npm-publish.yml` for manual recovery without
  cutting a new release tag.

---

## [0.2.1] - 2026-03-07

### Changed

- Several commands refactored with improved internal structure.
- Test coverage improved across validation and scan paths.

### Fixed

- Various known bugs addressed.

### Added

- npm publish workflow (`npm-publish.yml`) — publishes `@evnx/cli` to npmjs.com
  on each tagged release.
- PyPI publish workflow (`python-publish.yml`) — publishes `evnx` to PyPI via
  maturin on each tagged release. Install with `pipx install evnx`.

---

## [0.2.0] - 2026-03-04

### Breaking changes

- Multiple initial commands revised with updated arguments and behaviour.
  Users upgrading from 0.1.0 should review `evnx --help` for each command.

### Added

- `evnx add` command for adding variables to `.env` interactively from custom
  input, service blueprints, or templates.
- 14+ format targets for `evnx convert`: JSON, YAML, Shell, Docker Compose,
  Kubernetes, Terraform, GitHub Actions, AWS Secrets Manager, GCP Secret
  Manager, Azure Key Vault, Heroku, Vercel, Railway, Doppler.

### Changed

- Secret pattern detection enhanced with improved entropy analysis.
- Error messages for validation failures made more actionable.
- CLI documentation expanded.

### Fixed

- Windows path handling corrected.
- False positives in GitHub token detection reduced.

### Performance

- Validation on large `.env` files approximately 3x faster.

---

## [0.1.0] - 2026-03-01

Initial public release.

### Added

- `evnx init` — stack and service based interactive project setup.
- `evnx validate` — basic validation engine (placeholders, weak secrets,
  misconfigurations).
- `evnx scan` — core secret scanning with pattern matching.
- `evnx diff` — comparison between `.env` and `.env.example`.
- `evnx convert` — basic format conversion.
- `evnx sync` — bidirectional sync between `.env` and `.env.example`.