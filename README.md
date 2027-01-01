# evnx

[![CI](https://github.com/urwithajit9/evnx/workflows/CI/badge.svg)](https://github.com/urwithajit9/evnx/actions)
[![Release](https://img.shields.io/github/v/release/urwithajit9/evnx)](https://github.com/urwithajit9/evnx/releases)
[![SLSA Build L2](https://img.shields.io/badge/SLSA-Build%20L2-4c1)](https://www.evnx.dev/blog/how-to-verify-an-evnx-download)
[![crates.io](https://img.shields.io/crates/v/evnx.svg)](https://crates.io/crates/evnx)
[![PyPI](https://img.shields.io/pypi/v/evnx.svg)](https://pypi.org/project/evnx/)
[![npm](https://img.shields.io/npm/v/@evnx/cli.svg)](https://www.npmjs.com/package/@evnx/cli)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)
[![GitHub Marketplace](https://img.shields.io/badge/Marketplace-evnx--action-blue?logo=github)](https://github.com/marketplace/actions/evnx-env-security-validation)

A CLI tool for managing `.env` files — validation, secret scanning, format conversion, and
migration to cloud secret managers. It also syncs them end-to-end encrypted, so the server
stores only ciphertext it cannot read — with a limit worth knowing before you rely
on it, in [Cloud sync](#cloud-sync).

[Website](https://www.evnx.dev) | [Getting Started](./docs/GETTING_STARTED.md) | [Changelog](./CHANGELOG.md) | [Stability](./docs/STABILITY.md)

---

## One-minute start

```bash
curl -fsSL https://evnx.dev/install.sh | bash   # other ways: Installation, below
evnx init        # a .env.example, a .env and the .evnx.toml contract
evnx validate    # check .env against the template
evnx scan        # look for secrets in the project
```

If `evnx: command not found` follows the install, the installer printed a "Use it now"
line: paste it, and see [Installation](#linux--macos) for keeping it.

---

## Why evnx?

Accidentally committing secrets to version control is one of the most common and costly developer mistakes. evnx is a local-first tool that catches misconfigurations, detects credential leaks, and converts environment files to the format each deployment target expects — before anything reaches CI or production.

---
## Testing & playground

→ [urwithajit9/evnx-test](https://github.com/urwithajit9/evnx-test) —
try evnx in your browser via GitHub Actions, no installation required.

**Test your knowledge:** take the [.env and evnx quizzes](https://docs.evnx.dev/cli/getting-started/test-your-env-skills) and earn a badge (quizzes by [Kenly](https://kenly.dev)).

---

## Installation

### Linux / macOS

```bash
curl -fsSL https://evnx.dev/install.sh | bash
```

It checks the archive's SHA-256 and, from v0.11.0 with a signed-in `gh`, its build
provenance. It installs into `/usr/local/bin` when you can write there, else
`~/.local/bin` (created if missing).

| Variable | Effect |
|---|---|
| `EVNX_VERSION=0.17.1` | install this release instead of the latest (CI should pin) |
| `EVNX_INSTALL_DIR=/opt/bin` | install into this folder |
| `EVNX_MODIFY_PATH=1` | when the folder is not on `PATH`, append the `PATH` line to your shell's startup file |

When the folder is not on your `PATH`, the installer prints two labelled lines:
**Use it now**, which makes `evnx` work in the terminal you are in, and **Keep it**,
the line for your startup file (`~/.zshrc`, `~/.bashrc` or `~/.bash_profile` on
macOS, `~/.config/fish/config.fish` with fish syntax). It does not edit that file
on its own. At a terminal it asks first (default no); with no terminal it only
prints; `EVNX_MODIFY_PATH=1` is the non-interactive yes. It adds the line once
and says what it wrote.

```bash
curl -fsSL https://evnx.dev/install.sh | EVNX_MODIFY_PATH=1 bash
```

**Completions.** From v0.15.0 the Linux and macOS archives carry
`completions/`, and the installer copies each script into the shell's folder
**only if that folder already exists** (`~/.local/share/bash-completion/completions`,
`~/.local/share/zsh/site-functions`, `~/.config/fish/completions`; it creates no
folder and edits no profile for them). Otherwise `evnx completions <shell>`
prints the script; see [`evnx completions`](#evnx-completions).

### Docker

```bash
docker run --rm -v "$PWD:/work" ghcr.io/urwithajit9/evnx:0.17.1 scan
```

Commands that write files need `--user "$(id -u):$(id -g)"`.

### Homebrew (macOS and Linux)

```bash
brew install urwithajit9/evnx/evnx
```

### npm

```bash
npm install -g @evnx/cli
pnpm add -g @evnx/cli      # from 0.14.0: nothing runs at install time
bun add -g @evnx/cli
```

Without a global install:

```bash
npx @evnx/cli --version       # or: pnpm dlx @evnx/cli / bunx @evnx/cli
```

#### In a JavaScript project (project-local)

Add it as a development dependency so everyone who runs `npm install` gets the
same version, and nothing is installed system-wide:

```bash
npm install --save-dev @evnx/cli      # pnpm add -D @evnx/cli / bun add -d @evnx/cli
npx evnx validate                     # runs the copy in node_modules/.bin
```

```json
{
  "scripts": {
    "env:check": "evnx validate --strict && evnx scan"
  }
}
```

`npm run env:check` finds the project's `evnx` without `npx`, and CI needs only
`npm ci && npm run env:check`. The package name is `@evnx/cli`; the command it
installs is `evnx`. `npm update @evnx/cli` upgrades it.

### pipx (recommended for Python environments)

```bash
pipx install evnx
```

pipx installs CLI tools into isolated environments and wires them to your
system PATH automatically. It is the correct tool for installing Python-
distributed CLI binaries like evnx.

**Don't have pipx?**

**macOS**
```bash
brew install pipx
pipx ensurepath
```

**Ubuntu / Debian (Python 3.11+)**
```bash
sudo apt install pipx
pipx ensurepath
```
On older Ubuntu (20.04 and below) where `pipx` is not in apt:
```bash
pip install --user pipx
python -m pipx ensurepath
```
Note: `pip install evnx` will fail on Ubuntu 22.04+ with an "externally managed
environment" error (PEP 668). This is intentional — Ubuntu protects the system
Python. Use pipx instead.

**Windows**
```powershell
python -m pip install --user pipx
python -m pipx ensurepath
```
After running `ensurepath`, close and reopen your terminal (a full logout/login
may be required for PATH changes to take effect), then:
```powershell
pipx install evnx
```

After installing pipx on any platform, restart your terminal and run:
```bash
pipx install evnx
evnx --version
```

### Cargo

```bash
cargo install evnx
# with all optional features
cargo install evnx --all-features
```

### Windows

#### Scoop (user-local, no admin required)

```powershell
scoop bucket add evnx https://github.com/urwithajit9/scoop-evnx
scoop install evnx
```

#### Winget (system-wide)

```powershell
winget install urwithajit9.evnx
```

#### Cargo (Windows)

Install [Rust](https://rustup.rs/) first, then:

```powershell
cargo install evnx
evnx --version
```

### Verify

```bash
evnx --version
evnx commands      # the features this build has, and every command
```

To verify a downloaded archive (v0.11.0+): `sha256sum -c` against its `.sha256`, then
`gh attestation verify <archive> -R urwithajit9/evnx` for its build provenance. Full
steps: [Installation](https://docs.evnx.dev/guides/getting-started/installation#verify-your-download).

Each release also carries a CycloneDX software bill of materials,
`evnx-<version>.cdx.json` (every crate in `Cargo.lock`, all features on), with
its own `.sha256` and the same kind of attestation:

```bash
sha256sum -c evnx-<version>.cdx.json.sha256
gh attestation verify evnx-<version>.cdx.json -R urwithajit9/evnx \
  --signer-workflow urwithajit9/evnx/.github/workflows/release.yml
# without a GitHub login: cosign verify-blob-attestation (see the post below)
grype sbom:evnx-<version>.cdx.json      # or: trivy sbom …, osv-scanner scan source -L …
```

The SBOM is also attached to each archive as a signed CycloneDX attestation, so one
archive is enough to see what is inside it:

```bash
gh attestation verify <archive> -R urwithajit9/evnx \
  --predicate-type https://cyclonedx.org/bom
```

How it is built and every check, with the 0.15.0 results:
[SBOM: what it is and how evnx ships one](https://www.evnx.dev/blog/sbom-what-it-is-and-how-evnx-ships-one).

`--version` is the same whether or not a feature is compiled in; `evnx commands`
says `built with: net, migrate, backup, cloud` for a full build.

---

## Commands

Commands exit **0** when they ran and found nothing, **1** when they ran and the
answer is no (secrets found, drift, a failed upload), and **2** when they could
not run — "No verdict: evnx did not finish". `backup` and `restore` never
exit 1: `restore` adds **4** (declined) and **5** (written aside, to
`<output>.restored`); see their section. `-q` prints nothing on
success, in every command including the cloud ones (v0.10.18+); findings, warnings,
errors and data you asked for still print.

### `evnx init`

Interactive project setup. Creates `.env`, the project's template (`.env.example`) and the `.evnx.toml` contract through a guided TUI.

```
evnx init
```

Running `evnx init` launches an interactive menu with three modes:

```
How do you want to start?
  Blank      — create empty .env files
  Blueprint  — use a pre-configured stack (Python, Node.js, Rust, Go, PHP, and more)
  Architect  — build a custom stack by selecting services interactively
```

No flags are required: the interactive flow handles stack and service selection. For scripts and CI, every choice also has a flag:

| Flag | Does |
|---|---|
| `--yes`, `-y` | no prompts; blank files unless `--blueprint` or `--with` is given; in a fresh clone, keeps the template and creates `.env` from it |
| `--blueprint <id>` | a named stack (an unknown id lists the ten valid ones) |
| `--with <a,b,c>` | name the components directly |
| `--list-components` | print every name `--with` accepts |
| `--detect` | accept what `package.json`, compose files and other manifests declare |
| `--from-source` | add the variables the code reads; never removes |
| `--force` | replace an existing template (`.env` is never overwritten); not with `--from-source` |
| `-C`, `--dir <dir>` | write somewhere other than `.` |
| `--dry-run` | say what would be written (template, `.env`, `.gitignore`, `.evnx.toml`); write nothing |
| `--json` | the result as one JSON document, the fields `evnx add --json` prints (with `--yes` or `--dry-run`) |

Short names work too (`postgres`, `pg`, `mongo`, `next`, `k8s` and others; see `--list-components`), and browser frameworks get prefixed copies of public values (`VITE_SUPABASE_URL` next to `SUPABASE_URL`); a `NEXT_PUBLIC_` name is written only on Next.js.

What init writes, in a project that already has files:

- **The template the project uses**: `[defaults] example` in `.evnx.toml`, else `.env.example`, `.env.sample` or `.env.template`, else a new `.env.example`. It is replaced only with `--force`.
- **`.env`**, created `0600`, or, when it exists, given the names the new template has and it lacks; a value already there is never touched.
- **`.evnx.toml`**: created with one `[vars]` entry per variable (in the folder `--dir` names, also below the repository root), or the new names recorded into the one in force, as `evnx add` records them. Commit it with the template.
- Other env files (`.env.production`, `.env.local` …) are left alone and listed, with the command that checks one; `[defaults] env_name` is named when `.env` is not the file it points at.

With `CI` set, init asks nothing: a run that would show the menu stops with exit 2 and names the flags. Full reference: [docs.evnx.dev/cli/commands/init](https://docs.evnx.dev/cli/commands/init).

---

### `evnx add`

Add the variables a service, framework or whole stack needs to `.env.example` and `.env`, without retyping them. Same catalogue and section headings as `init`. Names already there are skipped, and a value you have set is never replaced. Each subcommand shows a preview and asks first; `--yes` skips the question (scripts and CI need it).

```bash
evnx add service postgresql       # any catalogue id: a service, an infra target or a framework (`add infra` is an alias)
evnx add framework nextjs         # --language is optional
evnx add blueprint t3_modern      # a whole stack
evnx add custom API_URL=https://api.example.com DEBUG=false --yes   # your own: values go to .env only, .env.example gets placeholders
evnx add custom                   # ... or one prompt at a time
evnx add custom GOOGLE_CREDENTIALS --from-file service-account.json --yes   # one value from a file (or `-` for stdin)
evnx add import secrets.json --dry-run   # many variables from one file: the mapping, no values
evnx add import k8s-secret.yaml --yes    # .env, .properties, INI, JSON, YAML, CSV
evnx add --list                   # every id
evnx add service redis --dry-run  # what would be written; --json for scripts
```

`--from-file` is for values that are several lines long: a certificate, a private
key, a service-account JSON. It takes exactly one `NAME` and no `=value`; the file
may be up to 64 KiB of text (a binary file needs `--base64`), and one final line
break is dropped (`--keep-trailing-newline` keeps it). The value is written in
double quotes with `\n` escapes, so it reads back exactly, and it is never printed:
a dry run says `NAME: 1,842 bytes, 31 lines`. A name `.env` already has is kept.
The same flag works on `evnx set`.

`add import <FILE|->` reads many variables from one file into `.env` (`.env.example` gets
placeholders). Formats follow the extension, or `--from env|properties|ini|json|yaml|csv`
(always needed for stdin). Names become UPPER_SNAKE (`db.host` and `db-host` are both
`DB_HOST`); nested JSON/YAML keys join with `__`; a Kubernetes Secret's base64 `data` is
decoded, a docker-compose `environment:` and a GitHub Actions `env:` are known shapes;
INI `[db] host` becomes `DB_HOST`. `--section` picks one INI section, top-level key,
compose service or workflow job (its name is left off the variable names), and
`--only` / `--exclude` take globs. Two sources that make one name, an array, `null`, a
binary value or an invalid name are refused with exit 2 and nothing is written. A name
`.env` already has is kept and reported. `--dry-run` prints `source key -> NAME -> new |
kept | refused` and never a value; `--json` carries it as `mapping[]`. A source file that
git tracks and that holds secret-looking values gets a warning to untrack it and rotate
them. `web.config` (`<appSettings>`) is not supported yet: this build has no XML reader.

`--dir` names the folder that holds `.env.example` and `.env`. When the project keeps a
contract, the new names are recorded in the nearest `.evnx.toml` at or above that folder,
which may be the repository root rather than the folder itself.

---

### `evnx set` / `evnx get`

Change or read one variable without opening the file.

```bash
evnx set PORT=8080                         # one line changes: position, comments, `export` and quotes stay
evnx set API_TOKEN                         # a secret-looking name is typed with no echo, or read from stdin
printf %s "$TOKEN" | evnx set API_TOKEN    # nothing in your shell history
evnx set LOG_LEVEL=info --if-missing       # only when the name is not there yet
evnx set PORT=8080 --dry-run               # the change, nothing written
evnx set TLS_KEY --from-file key.pem       # a value from a file (several lines are fine); never printed
evnx set SESSION_SECRET --generate         # a new random value for a secret your project makes; never printed
evnx set --fill                            # ask for each empty or placeholder value (secrets with no echo, Enter skips)
evnx set --fill --only 'DB_*' --dry-run    # which names it would ask for; needs no terminal

PORT=$(evnx get PORT)                      # the value alone, no sourcing
evnx get --exists DATABASE_URL             # prints nothing; exit 0 when set, 1 when not
evnx get API_TOKEN --reveal                # a secret is printed only on request
```

`set` writes atomically, keeps the file's mode and leaves one `.bak` copy. It
touches no template, contract or `.gitignore` entry of its own. A value that is
replaced is confirmed first (`--yes` skips it); without a terminal and without
`--yes` that is exit **4**, as is a missing value with nothing on stdin. The
result line is `old → new`, and `changed (value hidden)` for a secret; `--json`
carries names and statuses, never a value. A value given on the command line
works for a secret-looking name and warns that your shell history has it.

`set --fill` is the step after `evnx init --yes`, in place of opening the file in an
editor. It asks, in file order, for every name whose value is empty or a placeholder
(`YOUR_KEY_HERE`, `changeme`: the rule `validate` uses); a secret-looking name is typed
with no echo and Enter skips one. Nothing is written until the last answer, in one atomic
write with one `.bak`, and Ctrl-C before that writes nothing. Afterwards it prints
`validate`'s summary when a template exists. It needs a terminal: with none, or under
`--yes` or `--json`, it exits **4** and names `--dry-run` and `evnx set NAME`. A name that is
only in the template is not added here (`evnx sync --direction reverse` adds it); the run
lists those. `--json` carries `filled`, `skipped`, `remaining` and `missing`: names only.

`get` refuses a secret-looking name (or a value that looks like a credential)
without `--reveal`, also when piped: exit **4**. A name that is not in the file
is exit **1**; no such file, exit **2**. `--env FILE`, `--env-name NAME` and
`-C/--dir` choose the file.

---

### `evnx spec`

Declares what each variable **is** — something `.env.example` cannot express. Written
into `[vars]` in the project's `.evnx.toml`, and read by `validate`, `scan` and `sync`;
`evnx init` writes a first one, and `evnx init` and `evnx add` record the variables they
introduce there, never rewriting an entry.

```bash
evnx spec init                            # infer the contract from .env.example and .env
evnx spec init --env-name staging         # sample values from .env.staging
evnx spec init --with django,postgresql   # or start from the component catalogue
evnx spec init --stdout                   # print it instead (only TOML goes to stdout)
evnx spec init --merge                    # later: add only the names [vars] does not declare yet
evnx spec check                           # v0.11.0+: the contract against .env.example (and .env); a pre-commit hook
evnx spec set API_URL required=true format=url   # change fields of one variable, keep the rest of .evnx.toml
```

Every field is a guess from your files — read it before you commit it. A `format` is
written only when the sample value passes it, so the first `validate` afterwards passes;
any it left out are named. Names only in `.env` follow the template's, marked
`# only in .env` with `required = false`. `--env`, `--env-name`, `--example` and
`[defaults]` work as they do for `validate`; a file named by a flag must exist.

It writes the project's one `.evnx.toml` — the one in force at or above this folder, else
a new one at the git root — and refuses a second `[vars]` unless `--merge`, which keeps
every existing entry as written. Nothing is ever written that TOML would refuse to read.
Exit 0 when the contract was written or printed, 2 when nothing was written.

```toml
[vars.PORT]
format      = "port"              # url, int, port, bool, email; anything else is a regex
description = "HTTP listen port"

[vars.TENANT_A]
secret       = true               # scan reports it; no heuristic could
environments = ["production"]     # required in production only — not in a plain .env either
```

One `[vars.NAME]` table per variable is the documented form. The inline
`PORT = { format = "port" }` form under `[vars]` is read too, but `spec init --merge` and
`evnx add` cannot extend it. A key evnx does not know (`requird = false`) is a warning on
every command and an error in `validate`. `bool` accepts `true yes on 1 y` and
`false no off 0 n`, in any case; a regex is anchored only if you anchor it.

`secret = true` reports a credential whose name gives nothing away. `secret = false`
retracts a guess made from a variable's **name** — but never a match on its **value**,
so a variable holding `sk_live_…` is still reported however it is declared.

---

### `evnx validate`

Validates your `.env` file for common misconfigurations before deployment.

```bash
evnx validate                            # pretty output; exit 1 on errors
evnx validate --strict                   # also report variables nothing declares
evnx validate --fail-on warning          # warnings exit 1 too
evnx validate --fix --dry-run            # what --fix would change; writes nothing
evnx validate --format json              # machine-readable output
evnx validate --format github            # inline GitHub annotations
cat staged.env | evnx validate --env -    # v0.12.0+: stdin, nothing written to disk
evnx parse --format json --values | evnx validate --env - --input-format json   # v0.12.0+
```

Detects: missing required variables, placeholder values (`YOUR_KEY_HERE`, `CHANGE_ME`), the boolean string trap (`DEBUG="False"` is truthy in most runtimes), weak secret keys, duplicate keys, `localhost` in a project with Docker files, an env file `.gitignore` does not cover (a warning) or git already tracks (an error), a secret value under a browser prefix such as `NEXT_PUBLIC_` or `VITE_` (`public_secret`, an error) or a secret-like name there (`public_secret_name`, a warning; `--ignore public_secret_name` turns off only the warning); publishable keys such as `sb_publishable_…` and `pk_…` pass, and the contract's `secret` decides first, and malformed URLs, ports and emails (warnings; `--no-formats` turns them off). Warnings alone exit 0 unless `--fail-on warning`.

A file that does not parse lists every problem in it at once (v0.12.0+). `--fix` is
refused for stdin and JSON input: there is no file to rewrite.

---

### `evnx parse`

**v0.12.0+.** What evnx reads from a `.env`, line by line: each key, its line, and
whether the value is empty, a placeholder or a secret, exported, multiline, overridden by a
later line (`duplicate`) or built from a `${NAME}` reference (`expands`); the JSON adds how it
is quoted and its length (`run.schema_version` 2). **Names only** — values appear
only with `--values`, which a terminal refuses without `--show-values`. Every problem in the
file is listed, and the exit code is 1 when there is one.

```bash
evnx parse                                # line, key, flags; never a value
evnx parse --format json                  # the same, for jq or an AI agent
evnx parse --env-name production          # .env.production
printf 'A=1\n' | evnx parse --env -       # stdin
```

---

### `evnx scan`

Scans files for accidentally committed credentials using pattern matching and entropy analysis.

```bash
evnx scan                              # scan current directory, recursively
evnx scan src/ config/                 # specific paths (positional, repeatable)
evnx scan --severity high              # only what evnx is confident about
evnx scan --pattern 'ACME-[A-Z0-9]{32}'  # your own secret format
evnx scan --format sarif               # SARIF for the GitHub Security tab
evnx scan --exit-zero                  # warn but do not fail CI
evnx scan --extensions env,yml,json    # opt-in: read only these files in folders (the run says so)
```

Jupyter notebooks (`.ipynb`) are read cell by cell, outputs included, after JSON
unescaping; a finding says `nb.ipynb:LINE (cells[N].source)`, LINE being within the cell.

Files are scanned in parallel and reported in path order; `RAYON_NUM_THREADS=2` caps
the threads. The output is the same at any count.

A folder scan reads **every** file. Binary files and files over 1 MiB
(`--max-file-size`) are skipped, and the scan says how many (`-v` lists them). A
file you name is always read.

**In a git repository a folder scan counts what git would commit.** A filled-in
`.env` that `.gitignore` covers is where secrets belong: its findings are summarised
in one line and do not fail the run. A tracked file, or one the next `git add .`
would take, is reported. Name the file (`evnx scan .env`) or add `--include-ignored`
to see every finding.

Detects: AWS access keys (long-term and STS), GitHub tokens (classic and
fine-grained), Slack tokens, Google API keys, JSON Web Tokens, Stripe keys (live and
test), OpenAI and Anthropic API keys, private keys (RSA, EC, OpenSSH, PKCS#8),
passwords in connection strings, values in variables named like secrets, and
high-entropy strings — plus any format you declare with `--pattern` or
`[[scan.patterns]]`. `evnx scan --help` lists the rule names `[scan] disable` takes.

**Exit codes are `0` clean, `1` secrets found, `2` the scan could not be completed.** `2` is not a louder `1`: "I found nothing" and "I could not look" are different answers. `--exit-zero` suppresses `1` only.

---

### `evnx diff`

Compares two env files. Against the template (`.env.example`) it compares **key names
only** — which keys `.env` lacks and which ones the template does not declare — because
every filled-in value differs from its placeholder. Between two environments
(`--against`) it compares values too.

```bash
evnx diff                     # keys missing from .env, or not in .env.example
evnx diff --fail-on missing   # exit 1 only when .env lacks a key the template has
evnx diff --env-name production --against staging   # two environments: keys and values
evnx diff .env.staging .env.production   # two files by name: keys and values, left file first
evnx diff --values            # compare values against the template too
evnx diff --show-values       # print values (secrets stay masked, e.g. postgres://admin:***@db)
evnx diff --reverse           # swap comparison direction
evnx diff --ignore-keys BUILD_ID   # leave keys out (exact case; adds to [diff] ignore_keys)
evnx diff --format json       # JSON output (schema_version 1)
evnx diff --format patch --show-values   # values are <withheld> without --show-values
```

Exit codes: `0` nothing `--fail-on` counts (default: missing, extra, different), `1`
differences found, `2` could not run. ⚠️ `--format patch --show-values` and
`--interactive --show-values` print real secrets; without `--show-values` they print
`<withheld>`. `--interactive` writes nothing yet.

---

### `evnx convert`

Converts your `.env` file to the format one of 14 deployment targets expects.
`--help` lists them; `k8s`, `tf`, `yml` and `compose` are aliases.

```bash
evnx convert --to json
evnx convert --to yaml
evnx convert --to shell
evnx convert --to docker-compose
evnx convert --to kubernetes --name myapp-env [--namespace prod]
evnx convert --to terraform             # .tfvars values (keep the file out of git)
evnx convert --to terraform --terraform-declarations   # variable blocks, no secret values
evnx convert --to github                # text to paste into the GitHub web form
evnx convert --to aws-secrets           # JSON for create-secret --secret-string
evnx convert --to gcp-secrets --project my-gcp-project
evnx convert --to azure-keyvault --vault-name my-vault
evnx convert --to heroku --heroku-app my-app
evnx convert --to vercel                # JSON body for Vercel's env API
evnx convert --to railway               # experimental
evnx convert --to doppler               # flat JSON for doppler secrets upload
evnx convert --to dotenv                # a .env again, quoted so evnx reads it back exactly
```

Reading JSON back in, and one more Kubernetes shape:

```bash
cat vars.json | evnx convert --from json --to dotenv --env - -o .env   # a flat {"KEY": "value"} object
evnx parse --format json --values | evnx convert --from json --to dotenv --env -   # a .env round trip
evnx convert --to kubernetes --name myapp --kind split -o k8s.yaml
```

`--from` takes `dotenv` (the default) or `json`; other inputs wait for `add import`.
`--env FILE` names the input file (`--env vars.json`), and `-` reads standard input.
`--kind` is `secret` (default), `configmap` (every variable as plain text) or `split`
(a `Secret` for the variables that look secret and a `ConfigMap` named `<name>-config`
for the rest). `convert --to json` and then `--from json --to dotenv` returns the same
names, values and order. `--kind` with another `--to` is refused, like the other
format flags.

The formats that write a place into their output need it named: `--project`,
`--vault-name`, `--heroku-app`, `--name`. There is no placeholder to edit by
hand. The `gcp-secrets` script creates each secret, or adds a new version when
it already exists. `heroku` sets every variable in one `heroku config:set` call,
so the app restarts once. `terraform` writes `.tfvars` assignments; names keep
their case and `--transform` changes it. `--terraform-declarations` instead
writes a `.tf` of `variable` blocks: a secret-looking one is `sensitive = true`
with no default (give its value from the `.tfvars` output or `TF_VAR_<name>`),
the rest keep their value as the default. `vercel` writes the array
of `{key, value, type, target}` that Vercel's "create environment variables"
API takes, with `type` `sensitive` for a secret-looking name or value. `doppler`
writes the flat JSON object that `doppler secrets upload` reads. `railway` is
still experimental: Railway's docs say the Raw Editor takes JSON but give no
schema, and evnx says so on stderr.

Choose and rename variables:

```bash
# Only the database settings, for a per-service Kubernetes Secret
evnx convert --to kubernetes --name db-env --include "DB_*,DATABASE_URL" -o db-secret.yaml

# Namespace every name for a shared platform
evnx convert --to json --prefix "MYAPP_" --transform uppercase
```

`--include` and `--exclude` take globs (`*` for any run, `?` for one
character), matched case-sensitively; repeat the flag or separate patterns
with commas, and exclude wins. A filter that leaves nothing, or an empty
`.env`, is an error (exit 2) unless `--allow-empty`. So is a pair of names that
become one name in the output — `Api` and `API` under `--transform uppercase`,
or `A_B` and `a_b` for gcp-secrets, Azure Key Vault or GitHub —
unless `--allow-collisions` keeps the last value.

`--output` creates the file readable by you only (0600) and refuses to replace
an existing one unless `--force` is given. It never writes over the `.env` it
reads. In a git repository it checks `.gitignore` for the file, as
`evnx template` does: it asks with a terminal, warns without one, and
`--gitignore` / `--no-gitignore` decide without asking.

Pipe directly to AWS Secrets Manager:

```bash
evnx convert --to aws-secrets | \
  aws secretsmanager create-secret \
    --name prod/myapp/config \
    --secret-string file:///dev/stdin
```

stdout carries the JSON and nothing else (notices go to stderr), so the
secret goes straight down the pipe. `file:///dev/stdin` works on Linux and
macOS, not on Windows. evnx does not run `aws` itself.

---

### `evnx sync`

Keeps `.env` and `.env.example` aligned by variable **name**. It only ever adds: it never
removes a variable or changes a value (comparing values between two environments is
`evnx diff`).

```bash
# Forward (the default): add .env's new names to .env.example, as placeholder values
evnx sync

# Reverse: add the template's names to .env — its values, placeholders where it has none
evnx sync --direction reverse

# Preview: write nothing, ask nothing, exit 0
evnx sync --dry-run

# Your own check, both ways: names the template lacks, and names only the template has
evnx sync --check

# CI and pre-commit: one way — exit 1 only when .env has a name the template lacks.
# With no .env, the template is checked against the required [vars] in .evnx.toml.
evnx sync --check --direction forward
```

| Flag | What it does |
|---|---|
| `--direction forward\|reverse` | Which file to fill (default `forward`). With `--check`, naming one makes the check one-way |
| `--to example\|env` | Another spelling of `--direction`: `example` is `forward`, `env` is `reverse`. Not with `--direction` |
| `-n`, `--dry-run` | Preview; writes nothing, never prompts, exits 0 |
| `--check` | Exit 0 in sync, 1 out of sync (the message names the command that fixes each side), 2 no verdict. Implies `--dry-run` |
| `--format json`, `--json` | In every mode: the `--check` report (`missing`, plus `template_only` when no `--direction` is given). A run that writes, or with `--dry-run` would write, adds `added`: the names added, sorted. A run that would ask needs `--yes` or `--dry-run` |
| `-y`, `--yes` | Skip the prompts and add placeholder values. With no terminal, or `CI` set, sync does this anyway and says so. With `--prune`: remove without asking (no terminal and no `--yes` is exit 4) |
| `--env`, `--env-name`, `--example` | The pair to compare (default `.env` and `.env.example`) |
| `--template-config FILE` | JSON placeholder rules: `patterns`, `default`, `allow_actual` (real values for configuration such as `LOG_LEVEL`; a credential is refused). An unknown key is an error |
| `--naming-policy warn\|error\|ignore` | Names that are not `UPPER_SNAKE_CASE`; `error` stops with exit 2 |
| `--skip-without-env` | For a pre-commit hook: with no `.env` and no spec, skip (exit 0) and say so |
| `--prune` | Remove from the template the names that no environment file (`.env`, `.env.<name>`) has. Asks first (exit 4 on no); `-n`/`--dry-run` previews; a name declared in `[vars]` is kept. A mode of its own: not with `--check`, `--direction`, `--to`, `--env`, `--env-name` or `--format` |

---

### `evnx align`

Gives `.env` files the **layout** of the template: its section headings, comments,
blank lines and key order. Each file keeps its own assignments, moved byte for byte, so
values, quoting, escapes, `${VAR}` references, inline comments and multiline values
are never rewritten. Where `sync` adds missing *names*, `align` arranges what is already
there.

```bash
# Several environments at once: every file is checked before any is written
evnx align --env .env.development --env .env.test

# Preview what would move, what is missing and what is extra; write nothing, exit 0
evnx align --env .env --dry-run

# CI: exit 1 when a file is out of alignment
evnx align --env-name production --check
```

- **Which template** is the one every evnx command pairs with the file: `--example`,
  else the environment's own `.env.<name>.example` when it exists, else
  `[defaults] example`, else `.env.example`. Files named together can follow
  different templates; with more than one, each file's line names its own.
- A key the file lacks gets a `# KEY=` placeholder, which is dropped once the key has a
  value. It is never the template's value, and never a blank `KEY=`, which programs read
  differently from an absent key. `evnx sync --check` still reports the key, and
  `evnx sync --direction reverse` still fills it.
- **Order comes from the template**, so list variables there in an order that works if
  one refers to another: Docker Compose resolves `${VAR}` from the top down. A key only
  the file has moves to the end, below any template key that refers to it.
- Keys the template lacks are kept, in their order, at the end under
  `# Environment-specific settings`.
- **Comments.** A comment the template also has belongs to the template, which
  writes it in its own place. Any other comment is kept. One directly above an
  assignment moves with it. One followed by a blank line stays after the
  assignment above it, and one above every assignment stays at the top.
- **Refusals (nothing is written).** Duplicate keys, a line that does not parse,
  mixed CRLF/LF line endings, and more copies of a template comment than the
  template has all stop the run, because guessing could lose content. So does the
  template given again as a file to align, under any name (symlink or hard link).
- **Writes.** Line endings, the final newline and the file's mode are kept. A file
  that changes is first kept as `.bak`, replacing the previous one, as `evnx remove`
  does, unless `--no-backup`. A `.bak` that `.gitignore` does not cover is refused
  before anything is written, because it would be an untracked copy of the
  secrets: add `*.bak` to `.gitignore`. Each file is locked against another evnx
  run, and replaced atomically only if it still holds what was read; if a later
  file fails, the ones already replaced are put back. A file that is already aligned is not touched and gets
  no backup, and running `align` again changes nothing.
- **Output** names files, keys and line numbers only, never a value or a source
  line, errors included.

| Flag | What it does |
|---|---|
| `--example FILE` | The template every file follows (default: each file's own, as above) |
| `--env FILE`, `--env-name NAME` | Files to align; both repeatable (default `[defaults] env_name`, else `.env`) |
| `-n`, `--dry-run` | Report; write nothing; exit 0 |
| `--check` | Exit 0 aligned, 1 out of alignment, 2 no verdict; writes nothing |
| `--format json` | Per file: its `template`, `moved`, `missing` and `extra` with line numbers, and `backup` |
| `--no-backup` | Keep no `.bak` copy of a file before replacing it |

---

### `evnx migrate` _(requires `--features migrate`)_

Moves a `.env` into a secret manager. For **eight** destinations evnx **prints the
commands** for you to read and run, and contacts nothing; only **`github`
uploads**, over the GitHub API.

| Destination | What evnx prints or does | Needs |
|---|---|---|
| `aws-secrets-manager` | `create-secret` and `update-secret`, all keys as one JSON secret | `--secret-name` |
| `gcp-secret-manager` | a script that creates each secret or adds a version | `--project` |
| `azure-keyvault` | `az keyvault secret set` per key (`_` becomes `-`) | `--vault-name` |
| `heroku` | one `heroku config:set` (one restart) | `--heroku-app` |
| `vercel` | `vercel env add` per key, value on stdin; `--force` added only with `--overwrite` | `--vercel-project` or a linked directory |
| `doppler`, `infisical` | `secrets set` per key | `--project`, optional config / env |
| `railway` | one `railway variable set` | `--railway-project` with `--railway-environment`, or a linked directory |
| `github` | uploads each secret, encrypted for the repository | `--repo`, `GITHUB_TOKEN` |
| `modal` | creates one Modal Secret through the `modal` command; `--print-only` prints a script | `[targets.modal]` or `--modal-secret`, `modal setup` |

```bash
# Print the commands, read them, run them
evnx migrate --to aws-secrets-manager --secret-name prod/myapp/config

# Only the commands on stdout: a script to review, then run
evnx migrate --to gcp-secret-manager --project my-gcp-project -o upload.sh

# Another environment: reads .env.production ([defaults] env_name works too)
evnx migrate --env-name production --to heroku --heroku-app my-app

# From the process environment: --include is required, and evnx lists what it sends
evnx migrate --from environment --include 'APP_*,DATABASE_URL' --to heroku --heroku-app my-app

# Preview what would happen: nothing printed to run, nothing uploaded
evnx migrate --to doppler --project myapp --dry-run

# GitHub Actions from CI. The token comes from GITHUB_TOKEN; --github-token works
# but puts it in shell history. --yes skips the question; existing secrets still
# need --overwrite or --skip-existing. Exit 1 if any upload failed.
evnx migrate --to github --repo owner/repo --yes --skip-existing
```

`--include` / `--exclude` take comma-separated globs; `--strip-prefix` and `--add-prefix`
rename. Two names that end up as one — by renaming, or because Azure Key Vault and GitHub
ignore case — are refused (exit 2) unless `--allow-collisions` keeps the last value.
`--skip-existing` and `--overwrite` apply to `github` and `modal`. For `vercel`, `--overwrite`
is also accepted: the printed `vercel env add` commands then carry `--force`, so a
re-run replaces a variable that exists, and without it Vercel stops on one
(`--skip-existing` is still refused there). The other destinations evnx only prints
commands for are refused both, since evnx cannot see what is already there. The
output for `vercel` also points to `evnx platform push`, which talks to Vercel
itself and keeps the two in step. `convert --to`'s short names (`aws`, `gcp`, `azure`)
work for `--to` here too.

`--dry-run` needs no target flag: `evnx migrate --to heroku --dry-run` shows
`<--heroku-app not set>` in its place and says which flag a real run needs. Exit codes:
0 done, 1 some uploads failed (or, for Modal, the variables did not pass the check),
2 could not run, 4 a Modal Secret exists and nobody said what to do, 10 not signed in to Modal.

**Modal.** `.evnx.toml` says what each Secret holds:

```toml
[targets.modal]
secret = "my-app"
include = ["LLM_KEY", "API_TOKEN"]   # names or globs
app_file = "modal_app.py"
```

```bash
evnx migrate --to modal --dry-run     # which names go where
evnx migrate --to modal               # check, then create the Secret
evnx migrate --to modal --overwrite   # replace it: Modal replaces the whole Secret
evnx spec export --modal-required-keys  # ["API_TOKEN", "LLM_KEY"], for Secret.from_name
evnx platform status --modal          # did the .env change since the last push? exit 1 if so
evnx doctor --modal                   # check the app file: secrets in logs, missing required_keys, …
```

Modal never returns a value, so `status` compares with evnx's own record of the last
push from **this machine** (`.evnx/targets.json`, git-ignored: names and keyed digests,
never a value). It does not see a push from another machine or a change made in Modal.

---

### `evnx platform` _(requires `--features net`)_

Compares a local `.env` with the variables of a hosting platform, pulls the readable
ones into it, and pushes the local ones to it. Vercel is the first platform; `--to`
takes only `vercel` for now. `diff` and `pull` change nothing on Vercel; `push` creates
and updates variables, and never deletes one.

Vercel has two kinds of variable. A **Config** value can be read back. A **Secret**
never can, so `diff` shows only that it exists and `pull` cannot fetch it. **Values
are never printed.**

```bash
export VERCEL_TOKEN=…                   # or --token-file <path>; there is no --token flag
evnx platform diff --to vercel          # .env.development (or .env) vs Vercel's development
evnx platform diff --to vercel --target production --format json
evnx platform pull --to vercel --dry-run   # what would change, nothing written
evnx platform pull --to vercel --yes       # write Vercel's readable values (asks without --yes)
evnx platform diff --to vercel --strict    # a Secret on both sides counts as a difference (exit 1)
evnx platform push --to vercel --dry-run   # the plan; nothing is sent
evnx platform push --to vercel             # create and update on Vercel, after asking
evnx platform push --to vercel --target production --only-new --yes   # CI: new keys only
evnx platform push --to vercel --yes --on-conflict skip    # CI: leave what changed on Vercel since the last pull
evnx platform push --to vercel --prune     # also delete what only Vercel has (listed first, asks first)
evnx platform push --to vercel --target staging            # a custom environment, by slug
evnx platform push --to vercel --target preview --git-branch feature   # one preview branch
```

```text
Vercel  acme/web  production        local  .env.production
  = DATABASE_URL  secret  present  (write-only, not compared)
  ~ API_URL       config  update  (value differs)
  = SENTRY_DSN    config  unchanged
  + NEW_FLAG      config  add
  ! REDIS_URL     secret  remote only  (not in the local file)
1 add · 1 update · 1 unchanged · 1 present (not compared) · 1 remote only · values never shown
```

- **Project:** `--project` / `--team`, else `VERCEL_PROJECT_ID` / `VERCEL_ORG_ID`, else
  `.vercel/project.json` from `vercel link`.
- **File:** `.env.<target>` when it exists, else `.env` (`--env` overrides); the run
  prints which. `--target` is `production`, `preview` or `development` (the default), or
  the slug of a **custom environment** of the project (`.env.<slug>`, else `.env`): its
  variables are the entries whose `customEnvironmentIds` include it, and a new one is
  created with `customEnvironmentIds` and no `target`. An unknown slug exits 2 and names the
  project's custom environments.
- **`--git-branch <branch>`** (with `--target preview` only; any other environment exits
  2): a key's entry for that branch is used; a key with none falls back to its
  all-branches preview entry, which the plan labels, is never changed by this run, and
  gets a branch entry of its own beside it when its value must differ. New variables are
  created with `gitBranch` set. Without the flag, branch-scoped preview variables are
  skipped with a warning.
- **`pull`:** Config values are written in place, keeping comments, order and formatting;
  new keys go at the end. A Secret whose key has a local value keeps it; one the file
  lacks is written as `KEY=` and listed. Keys only the local file has are kept. It shows
  the plan and asks first (`--yes` without a terminal; declining exits 4), keeps the old
  file as `.bak` (one per file, replaced each time), and records `.evnx/platform/vercel.json` (ids and timestamps, never
  values). On a terminal it offers to add `.evnx/platform/` to `.gitignore`; `--gitignore`
  does it without asking, `--no-gitignore` skips it.
- **`diff`:** a Secret on both sides shows as `= present` and is not a difference, so the
  exit code works as a CI gate; `--strict` counts it as one (exit 1). With no
  `.env.<env>` and no `.env`, the local side is empty and every Vercel variable is
  "remote only".
- **`push`:** shows the plan and asks first (`--yes` without a terminal; declining exits
  4; `--dry-run` sends no request that carries a value). New keys are created in one bulk
  call, never an upsert (it would replace a variable's other environments). A Config whose
  value differs is updated by id. A Secret on both sides cannot be compared, so it counts
  as an update; `--only-new` skips those. A variable shared with other environments leaves
  this one and gets its own entry: the plan row says so (`split: Preview, Production keep
  their own entry`) and the summary counts splits. A new key's type is `migrate`'s rule (a Secret when the
  key or value looks like a credential); a public prefix (`NEXT_PUBLIC_`, `VITE_`, …) is
  always Config; `--type config|secret` overrides it for new keys. Existing variables keep
  their type; keys only Vercel has are kept unless `--prune`; a key with an empty
  value is not pushed. If Vercel refuses some variables the rest stays applied and the exit
  code is 1, naming them.
- **`--prune`:** keys only Vercel has, **in this environment**, are listed in the plan as
  deletions (`x KEY … delete`) and deleted by id after the confirmation; the delete
  answer is never printed. Without a terminal it needs `--yes` (exit 2 before anything is
  sent), `--dry-run` sends nothing. A remote-only variable that other environments share
  is not deleted: only this environment is taken out of its targets (`detach`). A key
  that is in the local file with an empty value (`KEY=`) is not remote-only and is never
  pruned. With `--git-branch`, only the branch's own entries are candidates.
- **Lost updates:** `push` compares each variable it will change (or delete) with this
  environment's record in `.evnx/platform/vercel.json`, which holds one record per
  project, team and environment. The record is the `updatedAt` Vercel gives each
  variable, never a value. evnx asks whether that time is still the one it recorded, not
  which side is newer: a `.env` has one time for the whole file, and a checkout moves it.
  If Vercel changed a variable since your last `pull` or `push`:
  - **On a terminal** evnx names the variable and when it changed, and asks: stop (the
    default), leave it and send the rest, or replace it with the file's value.
  - **In CI** (`--yes`, no terminal, `--dry-run` or JSON output) nothing is written and the
    exit code is 14, unless `--on-conflict` answers: `skip` leaves those variables and sends
    the rest, `overwrite` replaces them, `stop` is the default. `--yes` alone never
    replaces a change.
  - **To take Vercel's value** of a Config, run `evnx platform pull --to vercel`. A
    Secret's value is never returned by Vercel: ask whoever changed it, put it in the
    file, and push with `overwrite`. A skipped variable is asked about again next time.
- **Exit codes:** `diff` 0 no differences, 1 differences; `push` 0 done, 1 Vercel refused
  some variables, 4 declined, 14 changed on Vercel since the last pull; all: 2 could not
  run, 10 token refused (including a 403 that says the token is invalid), 11 forbidden, 13
  unreachable, 15 Vercel error or rate limit that did not clear. The same 10–15 as
  `evnx cloud`.

---

### `evnx doctor`

Runs a health check on your environment configuration setup.

```bash
evnx doctor                          # check current directory
evnx doctor path/to/project          # or -C path/to/project
evnx doctor --fix                    # repair .gitignore and file modes, then check again
evnx doctor --strict --format json   # a CI gate: warnings fail too
evnx doctor --modal                  # also check the Modal app file (M001 to M009)
evnx doctor --skip-without-env       # a pre-commit hook: a fresh clone with no .env passes
```

Checks, for every env file (`.env` and `.env.<name>`, and plaintext copies such as
`.env.bak`; not `.envrc`): git ignores it and does not track it, it is valid dotenv, and
no other user can read it (mode 600). Also: the template exists and is tracked, the
project type, and Docker files. The template is `[defaults] example` in `.evnx.toml` if
set, else the first of `.env.example`, `.env.sample`, `.env.template`. A tracked env
file, an unignored one and a syntax error are errors; a readable file and a missing
template are warnings. Env files in subfolders (`apps/web/.env`) are listed as info
with `evnx doctor apps/web` as the hint, and not checked; dependency, build and hidden
folders are skipped.

`--fix` adds the `.env*` entries `evnx init` writes to `.gitignore` and sets each
readable env file to 600 (a symlinked one only when its target is inside the project).
It checks again afterwards and says "not fixed" when the problem remains. It never runs
git: a tracked file needs `git rm --cached`, which doctor prints.

`EVNX_OUTPUT_JSON=1` does what `--format json` does. `EVNX_AUTO_FIX` is no longer read:
it prints one warning and repairs nothing, so pass `--fix`. `doctor --all` also runs
`validate`, `sync --check` and `scan` and reports them in one document (`sections`,
`run.schema_version` 2). The JSON report has `checks[]` (`name`, `description`,
`severity`, `details`, `fixable`, `fixed`, `ran`) and `summary`.

Exit codes: 0 healthy (warnings pass unless `--strict`), 1 problems found, 2 could not
run — a bad path or flag, a folder with nothing to diagnose, or a check that could not
finish (`ran: false`).

---

### `evnx template`

Renders a config file from a template, filling in values from `.env`.

```bash
evnx template config.template.yml config.yml --env .env
```

The output usually holds real values, so a new file is created readable by you
only (0600; `--mode 0640` to choose another). An existing output is replaced and
keeps its mode. `--output -` prints to stdout instead of writing a file. The
template and the env file are never overwritten.

| Option | What it does |
|---|---|
| `INPUT OUTPUT` | the template, and where to write (`-` for stdout); `--input FILE --output FILE` still work, but not mixed with the two arguments |
| `--env FILE`, `--env-name NAME` | the values: `.env` by default, `.env.NAME` with `--env-name` |
| `--strict` | refuse to write when a placeholder has no value (the default warns, writes it through and exits 0) |
| `--dry-run` | render and say what would be written; writes nothing, prints no value, leaves `.gitignore` alone |
| `--mkdir` | create the output's missing directories (0700) |
| `--mode MODE` | the output's file mode, new or existing |
| `--gitignore` / `--no-gitignore` | add the output to `.gitignore` without asking / skip the check. Neither: ask in a terminal, warn in CI |

References are `{{VAR}}`, `${VAR}` and `$VAR`. Filters, one per placeholder:

```yaml
database:
  host: {{DB_HOST}}
  port: {{DB_PORT|int}}
  ssl:  {{DB_SSL|bool}}
  name: {{DB_NAME|upper}}
```

| Filter | Result |
|---|---|
| `upper`, `lower` | the value in upper or lower case |
| `title` | Title Case: `hello wORLD` → `Hello World` |
| `capitalize` | first character only: `hello wORLD` → `Hello wORLD` |
| `bool` | `true`/`yes`/`on`/`1`/`y` → `true`, `false`/`no`/`off`/`0`/`n` → `false` (any case); anything else is an error |
| `int` | a whole number; anything else is an error |
| `json` | a quoted, escaped JSON string |
| `yaml`, `toml` | v0.12.0+: a quoted string, safe in that format whatever the value holds |
| `sh` | v0.12.0+: a single-quoted shell word |
| `default:VALUE` | `VALUE` when the variable is empty or not defined |

Filters chain left to right (v0.12.0+): `{{PORT|default:8080|int}}`,
`{{APP_ENV|upper|json}}`. A template is read once, so a value is never expanded
again, and a backslash makes a reference literal: `\${HOST}` prints `${HOST}`. An
unknown filter is an error naming its line, and nothing is written. Exit codes: 0
rendered, 2 nothing written.

---

### `evnx backup` / `evnx restore` _(requires `--features backup`)_

`backup` encrypts a `.env` into one file (AES-256-GCM, key from Argon2id over a
passphrase you choose, mode 0600); `restore` decrypts it. No account, no network.

```bash
evnx backup                                  # .env → .env.backup, asks for a passphrase twice
evnx backup --env-name production --verify   # .env.production → .env.production.backup, then re-read it
evnx restore .env.backup --inspect           # variable names only, never values
evnx restore .env.backup --dry-run           # decrypt and check, write nothing
evnx restore .env.backup --output .env       # asks before replacing an existing .env
evnx restore .env.backup --output - | diff - .env   # decrypted text to stdout, nothing on disk: is it what .env holds now?
```

**The passphrase** comes from `--key-file`, then
`EVNX_PASSWORD`, then a prompt. A new backup needs at least 8 characters from any
of them; `restore` takes any length, so an older backup made with a shorter one
still opens. A key file is trimmed of surrounding whitespace, or Base64-encoded
when it is binary. When both a key file and `EVNX_PASSWORD` are set, the file
wins and a warning says so.

**Rotation:** each `backup` shifts the previous ones to `.1`, `.2` … up to
`--keep` (default 3, or `[backup] keep` in `.evnx.toml`); the one at the last
place is replaced, and older files are left alone. `--keep 0` overwrites. The
output may not be the source file, or a directory.

**Replacing a file:** `restore` never replaces an existing output silently. With
a terminal it asks; in a script pass `--yes`. Either way the
replaced file is kept as `<output>.bak`. An output that already holds exactly the
backup's content is left alone. Content that is not a `.env` evnx can read goes
to `<output>.restored`, exit 5: that file is private (mode 600) and holds plaintext
secrets, and its full path is printed. `--output -` writes the decrypted text to
stdout with every status line on stderr; a terminal refuses it unless
`--show-values`, as `parse --values` does. In a git repository the restored file gets the
same `.gitignore` check as `template` (`--gitignore`, `--no-gitignore`).

In CI:

```bash
EVNX_PASSWORD="$BACKUP_PASSPHRASE" evnx backup --output "backups/env-$(date +%F).backup" --keep 0 --verify
evnx restore backups/env-2026-10-20.backup --key-file /run/secrets/backup-key --yes
```

| Exit | `backup` | `restore` |
|---|---|---|
| 0 | written (and verified) | restored, inspected, checked, or already up to date |
| 2 | could not run: source, key file or passphrase (a confirmation that did not match), encryption or write failed, `--verify` failed | could not run, could not decrypt (wrong passphrase, truncated, a newer format), or the backup file is not found |
| 4 | — | cancelled at the overwrite question, or no terminal and no `--yes` |
| 5 | — | content written to `<output>.restored` |

The messages still say which of these it was; the code is 2 for all of them
(`docs/exit-codes.md`).

**A backup is not a vault.** They solve different problems and do not read each
other's files:

| | `backup` / `restore` | `cloud push` / `cloud pull` |
|---|---|---|
| Where the ciphertext lives | a file you keep | the evnx server, as versions |
| Secret | a passphrase or key file you choose | your account's master password |
| History | `--keep N` numbered files | server versions: `--version N`, `history`, `diff` |
| Non-interactive | `--key-file`, `EVNX_PASSWORD` | `--password-stdin` |
| Replacing a file | `--yes`, keeps `.bak` | `--yes`, keeps `.bak` |
| Declining the question | exit 4, nothing changed | exit 4, nothing changed (v0.12.0+) |
| Works with no account or network | yes | no |
| Everything back at once | the file is the backup | `cloud export` |

For a vault, use `evnx cloud pull`; `restore cloud://…` is not supported.

---

### `evnx run`

**v0.11.0+.** Run a command with a `.env`'s variables in its environment, without the
command reading the file. Secret values in its output print as `***` when the output
is not a terminal (a CI log, an AI agent); `--mask` / `--no-mask` decide otherwise.

```bash
evnx run -- npm test
evnx run --env-name staging -- python manage.py migrate
evnx run --include 'NEXT_PUBLIC_*' -- npm run build
DB_URL=postgres://localhost evnx run --prefer env -- npm test   # your value wins over the file's
```

It exits with the command's own code. Names that make a program load other code
(`LD_PRELOAD`, `NODE_OPTIONS`, `EDITOR`, `PAGER`, `npm_config_*`, …) are refused
unless `--allow-unsafe-names`. The command runs directly, not through a shell:
for a pipeline use `-- sh -c 'a | b'`.

**Which value wins.** When a name is set both in your environment and in the file,
the file wins by default (`--prefer vault`). `--prefer env` reverses that: a variable
your environment already holds, even an empty one, is kept, and the file only fills
the names you left unset. A line on stderr names what was kept, never a value; a kept
value is not masked, since evnx did not inject it.

**Signals and exit (Unix).** Without masking the command replaces evnx (`exec`):
signals, the terminal and the exit status are the command's own. With masking evnx
stays to filter the output and passes `SIGTERM`, `SIGHUP`, `SIGQUIT` and `SIGINT` on
to the command (not to what it starts); a terminal Ctrl-C then reaches the command
twice, so a program that counts interrupts wants `--no-mask`. A command killed by
signal `n` makes evnx exit `128+n`. On Windows there is no signal forwarding and no
job object: the command can outlive evnx when the console closes.

**What masking does not cover.** It replaces values the classifier calls secret with
`***` when the output is not a terminal. It prevents accidents, not exfiltration: it
misses a value the command transforms (encoded, split, hashed), files it writes, core
dumps, `/proc/<pid>/environ` (readable by the same user) and programs that log their
own environment. Masking pipes stdout and stderr, so the command sees no terminal:
colour and progress output turn off, and Python holds its output in a buffer, so set
`PYTHONUNBUFFERED=1`. `--no-mask` leaves the streams as they are.

---

### `evnx commands` _(alias `surface`)_

Which build you have: the version, the features it was compiled with, and every
command, grouped. The answer to "why is `evnx vault` not found?". `--json` emits
the whole command tree (schema 1) for tooling.

```bash
evnx commands
evnx commands --json | jq -e '.features | index("cloud")'   # exit 1 without cloud
```

---

### `evnx completions`

Prints a completion script for `bash`, `zsh`, `fish`, `powershell` or `elvish`.
`evnx completions --help` shows where each shell reads it.

```bash
evnx completions bash > ~/.local/share/bash-completion/completions/evnx
evnx completions fish > ~/.config/fish/completions/evnx.fish
```

The install script and the Linux and macOS release archives (v0.15.0+) already
carry the bash, zsh and fish scripts (`completions/evnx.bash`, `_evnx`,
`evnx.fish`). The script copies them where that shell's folder exists. Homebrew's
formula installs them too. npm, pip and Scoop installs do not: run the commands
above once.

---

### `evnx update`

How to upgrade, for the channel that installed this binary (cargo, Homebrew,
Scoop, winget, npm, pip or the install script). It contacts nothing unless you
pass `--check`, and never replaces its own binary.

```bash
evnx update                    # the upgrade command for this install
evnx update --check            # exit 1 when a newer release exists
evnx update --check --json     # the same answer for CI
evnx update --list             # v0.12.0+: every evnx copy on this machine, which one runs
```

`--list` finds every copy on `PATH` and in the usual install folders, reads each
version from what its installer left (or runs it with `--version`, for at most two
seconds), and says which to keep and how to remove the rest. An older copy earlier
on `PATH` is the usual reason a new install "did not work". No network.

---

## Working with multiple environments

`--env-name` resolves `.env.<name>` across `validate`, `diff`, `sync`, `align`, `convert`,
`migrate`, `backup` and `template`. `scan` has no `--env-name`: it reads every `.env`
variant a folder walk finds, or the file you name.

```bash
evnx validate --env-name production            # operates on .env.production
evnx diff --env-name production --against staging
```

A name whose file does not exist is an error listing the ones that do — it never quietly
falls back to `.env`. Set a project default with `[defaults] env_name` in `.evnx.toml`.

`--env-name` takes a name (`staging`; `.env.staging` means the same), not a path; a path is
`--env`. With `--env-name staging`, a template named for it (`.env.staging.example`) is used
when it exists, instead of the shared `.env.example`; `--example` always wins.

```bash
evnx validate --env-name staging              # .env.staging against .env.staging.example
evnx sync --env-name staging --dry-run        # what would be added to .env.staging.example
evnx add service redis --env-name staging     # writes .env.staging and its template
evnx remove OLD_TOKEN --env-name staging --dry-run   # only .env.staging; lists where the name still is
```

The same with a default, so the flag can be left out. `.evnx.toml`:

```toml
[defaults]
env_name = "staging"            # .env.staging for validate, sync, add, remove, diff, convert, run …
example  = ".env.staging.example"   # optional: the template, if not the environment's own
```

```bash
evnx validate                   # operates on .env.staging
evnx sync --dry-run
evnx add service redis
evnx remove OLD_TOKEN --dry-run
evnx rename OLD_KEY NEW_KEY --all --dry-run          # in place: every env file, the template and the contract
evnx validate --env-name production   # the flag wins over the default for this run
```

`add` and `remove` change one environment per run (loop over names for several);
`sync` and `validate` read the same file and template as the example above.

Between two real environments `diff` compares values too; against the template it compares
key names only, because every filled-in value differs from its placeholder.

---

## Cloud sync

_In every prebuilt binary; `cargo install` needs `--all-features`._

Push your `.env` to the cloud and pull it on any machine or in any pipeline.
Encryption and decryption happen on your machine; the server stores ciphertext and
holds no key that can open it.

**What that guarantees:** what is already stored stays closed. A database dump, a
court order against stored data, a passive observer — none of them yield
plaintext, because the key never leaves your machine.

⛔ **What it does not guarantee: safety from a server that has been taken over.**
The client decides how to unwrap a vault key from fields the *server* sends, so an
attacker with database write access can present a key they chose and read what you
push **next** — including for a vault you never shared. Fixing it needs signed
wraps and locally pinned identities, which are not built.

⚠️ **Cloud sync is therefore beta.** Do not put secrets there that you could not
rotate. The rest of evnx — validate, scan, diff, sync, convert, and the commands
`migrate` prints — runs entirely offline and is not affected. (`migrate --to
github` is the exception: it calls the GitHub API, and talks to nothing else.)

ⓘ This README previously said "not after a breach". That was wrong, and the
correction is tracked in [`SECURITY.md`](./SECURITY.md#what-the-threat-model-actually-claims).

```bash
evnx auth register                       # create an account
evnx auth login                          # sign in on this machine
evnx vault create app --environment production   # a vault holds one .env, versioned
evnx cloud link app/production           # bind this folder (and every folder below it) to it
evnx cloud link app/production --env deploy/.env   # v0.11.0+: the binding names the file too
evnx cloud push                          # encrypt locally, upload ciphertext
evnx cloud pull                          # download, decrypt, write .env
evnx cloud status                        # server, sign-in, this directory's binding
evnx cloud unlink                        # forget the binding
```

A vault name is lower-case letters, digits and hyphens. `-q` silences what a
cloud command says it did; errors, warnings and anything you asked for — a
table, a new token, `pull --env -` — still print.

### Installing with cloud support

**Most prebuilt binaries already include the cloud commands.** npm, Homebrew,
Scoop, winget and the GitHub Release are all built with `--all-features`, so if you
installed evnx any of those ways, `evnx cloud --help` already works.

> ⓘ **PyPI carries the cloud commands from 0.10.0 onward.** Every wheel from
> 0.4.0 **up to and including 0.9.0** was built with `--features full`, and
> `cloud` is deliberately not in `full` — so `pip install evnx` gave a binary
> with no `auth`, `vault`, `cloud` or `org` at all, for five releases.
>
> Fixed in 0.10.0 and verified by installing the published wheel and running it
> rather than by reading the workflow: `evnx commands` reports
> `built with: net, migrate, backup, cloud`.
>
> ⚠️ **If you are on 0.9.0 or earlier, `pip install --upgrade evnx`.** The
> version string was identical whether or not the feature was compiled in, which
> is exactly why this went unnoticed for five releases.

`cargo install` is the other exception, by design, because it compiles from source
with `default = []`. Build every feature, as the prebuilt binaries are (this is
also the command `evnx update` prints for a cargo install):

```bash
cargo install evnx --all-features
```

> ⚠️ **If you already installed evnx another way, check which binary you are running.**
> A package-manager install often sits earlier in `PATH` than `~/.cargo/bin`, so
> `cargo install` appears to succeed while the old binary still answers — and
> `evnx vault list` reports *"unrecognized subcommand"*.
>
> ```bash
> which -a evnx     # if ~/.cargo/bin/evnx is not first, that is why
> ```

### What the server can and cannot see

| Sent to the server | Never sent |
|---|---|
| Ciphertext — AES-256-GCM, encrypted before upload | Your `.env` values |
| Your **key names** (`DATABASE_URL`, `STRIPE_KEY`) so a listing can show what a vault holds | Your master password |
| An SRP-6a verifier, which proves knowledge of the password without revealing it | Your master key, or any vault key in usable form |

Key names travelling in the clear is a deliberate trade for a usable listing. If a
name is itself sensitive, do not make it a name.

**There is no password reset.** The server holds only ciphertext, so nobody —
including us — can recover an account whose master password is lost. Enable a
second factor and keep your recovery codes:

```bash
evnx auth totp enable
```

### Versioning and rollback

Every push is a new version. Nothing is overwritten.

```bash
evnx cloud history                                  # what changed, when, and who pushed it
evnx cloud pull --version 3                         # restore an earlier version
evnx cloud diff                                     # what differs between two versions
evnx cloud diff --local                             # v0.11.0+: your file against the latest version, nothing written
evnx cloud export --output ../backup --all-versions # every version to disk, decrypted
evnx cloud delete-version 2 --vault app/production  # remove one version for good
evnx cloud delete-version --latest                  # admin: remove the latest; the one before takes over
```

`cloud export` writes the latest version unless `--all-versions` is given, into
`./evnx-export/` unless `--output` (`-o`) names a directory. Inside a git work
tree it refuses the default directory unless `--force`, and writes a
`.gitignore` there either way: these are plaintext secrets. `cloud
delete-version` removes the latest version only with `--latest`, which names the
version that takes over and asks for the vault's full name; a vault with one
version cannot be emptied this way. It needs a sign-in rather than an API token.

### Which file push and pull use

`push` and `pull` use `.env.<environment>` when that file exists —
`.env.production` for an `app/production` vault — and `.env` otherwise;
`--env` or `--env-name` names one outright. Each says which file it used.

Pushing the **default** `.env` into a **production** vault asks first; with no
terminal to ask on (CI), it is refused unless `--yes`. A file named with `--env`
or `--env-name` is not asked about. Addressed by id, a vault's environment is
not known for choosing the file (the file is `.env`); a signed-in session still
looks it up to ask, a vault-scoped token cannot and is not asked.

`pull` writing a file inside a git repository checks that git ignores it: it asks
on a terminal, warns without one, adds it with `--gitignore`, and skips the check
with `--no-gitignore`. Over a file that differs it asks first, the same question
`restore` asks; `--yes` skips it, and declining exits 4 (v0.12.0+).

⚠️ `cloud diff` compares **key names**, not values. The server holds ciphertext
and a list of names, so it can tell you a variable appeared, disappeared or
changed — never what it changed to. It says "same keys, different contents"
rather than claiming nothing changed.

If someone else pushed since you last pulled, your push is refused with a conflict
rather than silently overwriting them. Pull, re-apply, push again — the version
number is authenticated into the ciphertext, so the same bytes cannot simply be
re-sent.

### Running a command without writing a file

```bash
evnx cloud run --vault app/production -- ./deploy.sh
evnx cloud run --include 'NEXT_PUBLIC_*' -- npm run build
evnx cloud run --vault app/production --no-mask -- ./debug.sh   # output is masked off a terminal (v0.11.0+)
```

Decrypts in memory and hands the variables to the child process. Nothing on disk,
nothing in shell history, and **nothing in `ps`** — values travel in the environment
block, never the argument vector. The child's exit code comes back unchanged, so a
pipeline can branch on it.

### Who changed what, and being told when

```bash
evnx cloud audit --vault app/production   # who pushed, pulled, shared, revoked
evnx cloud watch --vault app/production   # notify when someone else pushes
```

`cloud watch` skips your own pushes; `--include-mine` shows them too. A failed
poll is a blip; from the third in a row it says so on stderr, and after ten in a
row it stops with exit 2 and what to check.

`--on-change -- <COMMAND>...` runs a command once for each reported change, for
example `evnx cloud watch --on-change -- ./notify.sh`. It is run directly, not
through a shell (for a pipeline: `-- sh -c 'a | b'`), and it gets
`EVNX_WATCH_VAULT` and `EVNX_WATCH_VERSION` and no other `EVNX_*` variable. A
non-zero exit prints one warning and watching goes on. With `--once` it runs
when the vault is past the latest version this machine has seen.

⛔ `cloud watch` **notifies and never pulls.** Pulling automatically would
overwrite local edits without being asked, and it would mean holding the vault
key in memory for as long as the watch runs. It tells you; you decide.

`--include` / `--exclude` narrow what the child sees; a filter that matches nothing is
an error rather than a silent run with zero secrets.

⚠️ This removes the plaintext *file*, not the master password. The vault key is wrapped
under your master key, so decryption needs it wherever the command runs. In CI, feed it
with `--password-stdin`, and give the job `EVNX_KEY_BUNDLE` ([CI/CD](#cicd)).

### Sharing with a team

```bash
evnx vault share app/production --with teammate@example.com   # viewer by default; --role developer or admin to widen
evnx vault members app/production
evnx vault role app/production --user teammate@example.com --role viewer
evnx vault revoke app/production --user teammate@example.com
evnx vault rekey app/production      # rotate the key, nobody removed
evnx vault leave app/production      # leave a vault shared with you
evnx vault list --verbose            # every vault you can reach, with ids
evnx vault delete app/production     # the owner only; asks you to type the full name; no undelete
```

| | viewer | developer | admin | owner |
|---|---|---|---|---|
| pull, run, export, history, diff, watch, audit, members | ✓ | ✓ | ✓ | ✓ |
| push | — | ✓ | ✓ | ✓ |
| share | — | — | as viewer or developer | ✓ |
| change a role | — | — | below their own, for someone they outrank | ✓ (not their own) |
| revoke | — | — | someone they outrank | ✓ (not themselves) |
| rekey, delete a version | — | — | ✓ | ✓ |
| delete the vault | — | — | — | ✓ |
| leave | ✓ | ✓ | ✓ | — (delete it instead) |

Sharing with someone who is already a member is refused before the password:
another role is a role change (`vault role`), the same role changes nothing.
Sharing with yourself, or with the owner, is refused.

`revoke` re-keys by default: every version is re-encrypted and re-wrapped for
whoever stays. `--no-rekey` only removes them, and they keep the key they had —
use it only when you re-key separately. Leaving does not re-key either; someone
who stays can run `vault rekey`.

The vault key is wrapped for the recipient with a **hybrid X25519 + ML-KEM-768** scheme,
so a share is not opened by a future quantum computer harvesting today's traffic. There is
no X25519-only path; sharing with an account that has no ML-KEM key on file is refused
rather than downgraded.

Revocation re-keys the vault, so a removed member cannot open versions pushed after they
left.

⚠️ The recipient's public keys come from the server, and out-of-band fingerprint
verification is not built — so a hostile server can substitute its own and read
what you share.

⛔ This is **not** limited to sharing. Nothing local records which vaults you own,
so the client cannot tell a genuine share from a fabricated one; the same
substitution works on a vault you created and never shared. See
[`SECURITY.md`](./SECURITY.md#what-the-threat-model-actually-claims).

### Organisations and plans

An organisation owns a **plan** and a set of **seats**. Whoever holds a seat gets
that plan's limits — more vaults, more versions, more API tokens.

```bash
evnx org create "Acme Corp" --slug acme
evnx org invite colleague@example.com --role member
evnx org assign colleague@example.com      # their limits become the org's
evnx org billing                           # what the plan is, and until when
```

The rest of `evnx org`:

```bash
evnx org list                               # the organisations you are in
evnx org members                            # who is in it, and who holds a seat
evnx org invites                            # open invitations
evnx org uninvite <invite-id>               # withdraw one
evnx org accept <token>                     # join, from an invitation
evnx org seats                              # seat count (--set N / --unlimited before billing)
evnx org release colleague@example.com      # give a seat back
evnx org role colleague@example.com --set admin
evnx org remove colleague@example.com
evnx org delete                             # the owner only
evnx org leave                              # anyone but the owner
```

`--org <slug>` picks the organisation when you belong to more than one.

> ⛔ **An organisation does not give anyone access to a vault.** It is a plan and a
> directory, and that is the whole feature. The server cannot wrap a vault key —
> that is the guarantee, not a gap in it — so no membership, role or seat can
> produce access. Sharing is `evnx vault share`, by someone who holds the key.

A seat can be held in exactly one organisation at a time; directory membership is
unconstrained, so a contractor at two companies is two entries and one seat.

Releasing a seat drops that person back to their own plan, which can leave them
**over** the new limit. Nothing is deleted and nothing becomes unreadable — a
vault over the limit stays readable and exportable, and the next *push* to it is
what gets refused.

`evnx org billing` is read-only. Plans, seat counts and payment methods are
changed at [app.evnx.dev/billing](https://app.evnx.dev/billing/), because a card
form does not belong in a terminal.

⚠️ Organisation commands need a real sign-in — an `evnx_tok_` API token is
refused, because inviting people and assigning seats changes what the account is
billed.

### Your account (`evnx auth`)

Nineteen commands in five groups. Each one's `--help` says more, and the full
guide is at [docs.evnx.dev/cli/commands/auth](https://docs.evnx.dev/cli/commands/auth).

| Command | What it does |
|---|---|
| **Account** | |
| `evnx auth register` | Create an evnx cloud account |
| `evnx auth login` | Sign in on this machine. CI uses an API token instead ([below](#cicd)) |
| `evnx auth logout` | Sign out. The stored login is removed even if the server cannot be reached |
| `evnx auth resend-verification` | Send the email-verification link again (signed in, email not yet verified; 3 per hour) |
| `evnx auth status` | Your account as the server sees it: verified, 2FA, plan and usage |
| **API tokens**, for CI/CD | |
| `evnx auth token create <name>` | Mint a token. Shown once, then only revocable |
| `evnx auth token list` | List the account's live tokens |
| `evnx auth token revoke <name-or-id>` | Revoke a token |
| `evnx auth key-bundle` | Print the CI key bundle (sealed key material, no plaintext secret) for `EVNX_KEY_BUNDLE` |
| **Two-factor** | |
| `evnx auth totp enable` | Turn on two-factor authentication, and get ten recovery codes |
| `evnx auth totp disable` | Turn it off. Needs a current code, not just a session |
| `evnx auth totp recovery-codes` | Issue fresh recovery codes, invalidating the old ones |
| **Sessions and devices** | |
| `evnx auth sessions list` | List active sessions |
| `evnx auth sessions revoke <id>` | Revoke one session |
| `evnx auth sessions revoke-others` | Revoke every session except this one |
| `evnx auth devices list` | Networks and browsers this account has signed in from |
| `evnx auth devices disavow <device-id>` | Report that a device was not you |
| **Master password and data** | |
| `evnx auth rotate-master-password` | Change your master password |
| `evnx auth undo-password-change` | Undo a change, by proving the previous password |
| `evnx auth download-data` | Everything the server holds about your account, as JSON |
| `evnx auth delete-account` | Delete your account and everything only you can reach |

#### Where the CLI keeps your login

One folder, which depends on the platform:

| Platform | Folder |
|---|---|
| Linux | `~/.config/evnx` (or `$XDG_CONFIG_HOME/evnx`) |
| macOS | `~/Library/Application Support/evnx` |
| Windows | `%APPDATA%\evnx` |

`EVNX_CONFIG_DIR` replaces the folder entirely, which is also how to keep a work
and a personal account apart on one machine.

| File | Holds | Written by |
|---|---|---|
| `config.toml` | `server = "..."` and other preferences | you, by hand |
| `credentials.json` | your email and the session's access and refresh tokens | only the CLI, at mode `0600` in a folder kept at `0700` (Linux and macOS) |

Neither file holds your master password or any key that opens a vault: those
are never written to disk, so every command that decrypts asks for the password.

| Variable | Effect |
|---|---|
| `EVNX_SERVER` | The server for this run. `--server` beats it; it beats `config.toml`; the default is `https://api.evnx.dev` |
| `EVNX_TOKEN` | An API token, used instead of the stored login ([CI/CD](#cicd)) |
| `EVNX_KEY_BUNDLE` | The CI key bundle from `evnx auth key-bundle`; with a token, unlocks without asking the server for key material. `EVNX_KEY_BUNDLE_FILE` names a file whose first line is the bundle |
| `EVNX_CONFIG_DIR` | The folder above |

### CI/CD

Mint a token scoped to one vault, read-only. On a signed-in machine:

```bash
evnx auth token create ci --scope read --vault app/production --expires-in-days 90
```

It prints the token and, alongside it, a **key bundle** (`evnxkb1_…`). Store both
as CI secrets, with the master password: `EVNX_TOKEN`, `EVNX_KEY_BUNDLE` and
`EVNX_MASTER_PASSWORD`. Both are shown once. To print the bundle again, after a
master-password change or to rotate CI, run `evnx auth key-bundle`; to skip it
when creating a token, pass `--no-key-bundle`.

Then in the pipeline:

```bash
export EVNX_TOKEN=evnx_tok_...
export EVNX_KEY_BUNDLE=evnxkb1_...      # or EVNX_KEY_BUNDLE_FILE=/path (first line)
printf '%s\n' "$EVNX_MASTER_PASSWORD" | evnx cloud pull --vault <VAULT_ID> --password-stdin
```

Two things to understand:

- **The token authenticates; it does not decrypt.** The master password is still
  required, and it is the more sensitive of the two. What the token buys is blast
  radius: scoped to one vault and `read`, it reaches that vault and nothing else.
- **The key bundle replaces fetching key material with an API token.** CI no
  longer fetches key material with an API token: the bundle carries your sealed
  keypair and Argon2 salt, which the master password opens. It holds no plaintext
  secret, but treat it like the token: store it as a CI secret and keep it out of
  logs. After you change the master password the old bundle no longer unlocks;
  run `evnx auth key-bundle` again. Without a bundle, evnx asks an older server
  for the key material once; a server that has stopped giving it to tokens fails
  with exit 11 and says so.
- **Use the vault id, not `name/environment`.** A vault-scoped token is refused
  permission to list vaults — by design — so it cannot resolve a name. Get the id
  from `evnx vault list --verbose`. By id, a vault-scoped token works with
  `cloud pull`, `run`, `export`, `history`, `diff`, `watch`, `audit` and `vault
  members`, and with `cloud push` when it is `read_write`. Sharing, roles,
  revoking, re-keying, leaving, deleting a vault or a version need a signed-in
  person: a token is refused before anything is sent.

Pipe the password rather than exporting it where you can: an environment variable
is visible in process listings and tends to end up in logs. Where piping is not
possible, `EVNX_MASTER_PASSWORD` (v0.12.0+) unlocks without a prompt and warns each
time it is used. It is separate from `EVNX_PASSWORD`, which only `backup` and
`restore` read, so one leaked variable cannot open both. `EVNX_MASTER_PASSWORD_FILE`
(v0.14.0+) names a file whose first line is the password, for a mounted secret; it
is read before `EVNX_MASTER_PASSWORD`, and a file that is missing or empty is an
error rather than a fall-through.

### Self-hosting

`evnx cloud` talks to `https://api.evnx.dev` by default. Point it anywhere:

```bash
evnx cloud status --server https://evnx.internal.example
```

or set `EVNX_SERVER`, or `server = "..."` in `config.toml` in the CLI's folder
([where that is](#where-the-cli-keeps-your-login)). The
server is [open source](https://github.com/urwithajit9/evnx-server) and ships a
Docker stack. Plain `http://` is refused for anything but a loopback address,
because tokens travel in request headers.

---

## CI/CD Integration

Pin the version in CI so a run is repeatable: `EVNX_VERSION` installs that release
(checksum verified; with a signed-in `gh`, provenance too) instead of whatever is latest.
Use the version you tested, and move it on purpose.

### GitHub Actions

```yaml
name: Validate environment

on: [push, pull_request]

permissions:
  contents: read
  security-events: write   # for the SARIF upload

jobs:
  validate:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4

      - name: Install evnx
        env:
          EVNX_VERSION: "0.17.1"
          EVNX_INSTALL_DIR: ${{ github.workspace }}/.evnx-bin
          GH_TOKEN: ${{ github.token }}   # lets the installer check build provenance with the runner's gh
        run: |
          curl -fsSL https://evnx.dev/install.sh | bash
          echo "$EVNX_INSTALL_DIR" >> "$GITHUB_PATH"

      - name: Check the contract
        # A checkout has no .env. To check real values too, write .env from
        # your CI secrets first, then run: evnx validate --strict --format github
        run: evnx spec check

      - name: Scan for secrets
        run: evnx scan --format sarif > scan-results.sarif

      - name: Upload SARIF
        uses: github/codeql-action/upload-sarif@v3
        if: always()
        with:
          sarif_file: scan-results.sarif
```

### GitLab CI

```yaml
validate-env:
  stage: validate
  image: alpine:3.21
  variables:
    EVNX_VERSION: "0.17.1"
  before_script:
    - apk add --no-cache curl bash
    - curl -fsSL https://evnx.dev/install.sh | bash
  script:
    - evnx spec check       # a checkout has no .env; `evnx validate --strict` needs one
    - evnx scan --format json > scan.json
  artifacts:
    when: always          # keep the report when the scan fails the job
    paths:
      - scan.json
```

The job fails when `scan` finds something (exit 1), which is the gate. The report is
kept as a plain artifact. GitLab's `reports: sast:` expects GitLab's own SAST JSON
schema, not SARIF and not evnx's JSON, and evnx does not write that schema; so the
example does not claim the findings appear in the merge request's security widget.

## pre-commit / prek Integration

Use evnx as automatic git hooks via [pre-commit](https://pre-commit.com)
or [prek](https://prek.j178.dev) — no manual evnx install needed.
The binary is compiled and cached automatically on first run.

Add to `.pre-commit-config.yaml`:

```yaml
default_install_hook_types: [pre-commit, pre-push]

repos:
  - repo: https://github.com/urwithajit9/evnx
    # ⚠️ Pin 0.10.15 or newer: the comments below describe the hooks as they
    # are from then on. Before 0.10.13 evnx-diff blocked on any difference, and
    # before 0.10.15 evnx-doctor had no --skip-without-env. Before 0.10.0 the
    # scan hook scanned the whole working tree on every commit, including the
    # real, gitignored `.env`, and blocked every commit.
    rev: v0.17.1
    hooks:
      - id: evnx-scan        # blocks commit if secrets found in the staged files
      - id: evnx-validate    # blocks commit if .env misconfigured
      - id: evnx-diff        # blocks commit if .env lacks a key .env.example declares (skips with no .env)
      - id: evnx-sync        # blocks commit if .env.example lacks a variable from .env (skips with no .env)
      - id: evnx-doctor      # blocks commit on doctor errors; warnings pass (skips with no .env)
      - id: evnx-scan-push   # blocks push if secrets are in the commits being pushed
```

Then install:
```bash
pre-commit install   # or: prek install
```

That's it. On your next commit, hooks will auto-compile and run.

---

## Configuration

Store defaults in `.evnx.toml` at the project root:

```toml
[defaults]
env_name = "production"        # which .env.<name> commands operate on
example  = ".env.template"     # the template path, if not .env.example

[scan]
severity            = "high"        # "high" | "medium" | "low"
exclude             = ["fixtures"]  # paths this project never scans (from this file's folder)
ignore_placeholders = true

# Your own secret formats, beyond the built-in ones. Repeat per rule.
[[scan.patterns]]
name  = "Acme API key"
regex = "ACME-[A-Z0-9]{32}"

[validate]
strict           = true
validate_formats = true
ignore           = ["boolean_trap"]
fail_on          = "error"           # "error" | "warning": the lowest severity that exits 1

[sync]
naming_policy = "warn"         # "warn" | "error" | "ignore"; any other value is an error
                               # placeholder rules are a JSON file: --template-config

[diff]
ignore_keys = ["BUILD_ID"]

[backup]
keep = 3                       # backups kept by `evnx backup` rotation; --keep wins

[spec]
hints = true                   # commented-out field suggestions under each [vars.NAME]
                               # written by init, spec init and add; false: none

[cloud]
vault = "my-app/production"    # written by `evnx cloud link`

# What each variable *is* — read by validate, scan and sync. `evnx spec init` writes it.
[vars.PORT]
format      = "port"
description = "HTTP listen port"

[vars.STRIPE_KEY]
secret       = true
environments = ["production"]
```

A setting belongs here if it is true of the **project** and would otherwise be repeated
on every invocation. It does not if it expresses what *this* invocation should do — which
is why `[scan] severity` is configurable and `--exit-zero` is not.

Precedence is **flag > config > default**. Lists combine rather than replace, so
`--exclude dist` scans with `dist` *and* the project's excludes. Settings that can weaken
scanning are announced on every run. Unknown keys warn and never fail, so a file written
for a later evnx keeps working on an earlier one — except under `[vars.NAME]`, where
`validate` counts one as an error: a typo there changes the contract.

A relative path in `.evnx.toml` is read from the folder that holds it, wherever you run
evnx below it: `[defaults] example`, `[cloud] file`, and the `[scan] exclude` patterns that
contain a `/`. A flag is relative to where you run.

Only `.evnx.toml`, with the leading dot, is read. A bare `evnx.toml` stops every command
with the rename to make; beside a `.evnx.toml` it is a warning.

Full reference: <https://docs.evnx.dev/cli/reference/configuration-file>

`evnx config show` prints every setting in force and where it came from: the
default, a line of `.evnx.toml`, the user's `config.toml`, an environment
variable, a flag or a policy file. `--json` has the usual `run` header.
Credentials are shown only as `set (hidden)` or `not set`.

⚠️ **On v0.4.x and earlier this file did nothing.** The loader existed and nothing called
it, so a project with `[validate] strict = true` validated non-strictly and said nothing.
Keys named in older copies of this README — `env_file`, `auto_fix`, `exclude_patterns`,
`[convert]`, `[aliases]` — were never read by anything and do not exist.

---

## Known Limitations

What evnx does not do today. How these behaviours changed over the releases (the
corrections, the parser changes by version) is in [docs/HISTORY.md](docs/HISTORY.md)
and the [CHANGELOG](CHANGELOG.md).

**Values stay strings.** evnx follows the strict `.env` spec, so JSON and arrays are
preserved exactly but never interpreted:

```bash
CORS_ALLOWED=["https://example.com", "https://admin.example.com"]   # parses — as a string
CONFIG={"key": "value"}                                             # parses — as a string
```

Parse them in your application code, as you would with any other `.env` loader.

**Multiline values work**, with either quote style: a value whose opening quote is not
closed on the same line continues onto the next. In a double-quoted value `\n`, `\t`,
`\\`, `\"` and `\'` are interpreted, whether or not it spans lines; single-quoted and
backtick values are literal.

```bash
PRIVATE_KEY="-----BEGIN PRIVATE KEY-----
MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSjAgEAAoIBAQDGxYz1
-----END PRIVATE KEY-----"
ONE_LINE="he said \"hello\""
```

**Not supported:** triple-quoted / heredoc style, which is not `.env` syntax in any
dialect evnx targets:

```bash
# not supported
DATABASE_HOSTS="""
host1.example.com
"""
```

A `--lenient` flag for extended syntax is under consideration — see
[open issues](https://github.com/urwithajit9/evnx/issues).

**Keys may contain `.`, `-`, `[`, `]` or a leading digit**, as Docker Compose reads
them (`spring.datasource.url`, `my-key`). `validate` warns that a shell cannot
`export` them, and each `convert` format or `migrate` destination that cannot hold
one (a shell script, GitHub Actions, Vercel, …) refuses it by name.

**`${VAR}` expands top to bottom**, as Docker Compose and python-dotenv do: with
`B=1`, `A=${B}`, `B=2`, evnx gives `A=1`, and a reference to a variable assigned only
below it is an error that names the line to move.

**An unset `$name` stays as written.** `PASS=ab$cd` with no `cd` set: evnx reads
`ab$cd`, Docker Compose reads `ab`. evnx keeps the text because a password that
contains `$` should never be cut short without a word. For a file both tools read,
say which you mean:

- `PASS=ab${cd:-}`: the value of `cd`, or nothing. Both read `ab`.
- `PASS='ab$cd'`: single quotes, no expansion. Both read `ab$cd`.

With braces and no default, `${cd}` with `cd` unset is an error in evnx, naming the
line.

**`convert --from` reads `dotenv` and `json` only.** YAML, Kubernetes Secrets and
`.properties` input wait for `add import`.

**`run` masking is a guard against accidents**, not a sandbox: it misses values the
command transforms, files it writes, core dumps and `/proc/<pid>/environ`. See
[`evnx run`](#evnx-run).

**Windows.** `.env`, backups and `credentials.json` are made owner-only with
`icacls` (a failure warns, and `credentials.json` is not written). There is no Unix
mode check, `run` has no signal forwarding or job object, and terminal colour on older
systems needs PowerShell or Windows Terminal. The shell install script is Unix-only;
use Scoop, winget, npm, pip or a release archive.

---

## Development

```bash
git clone https://github.com/urwithajit9/evnx.git
cd evnx

cargo build                          # core features only
cargo build --all-features
cargo test
cargo clippy --all-features -- -D warnings
cargo fmt
```

Feature flags:

```toml
[features]
default = []
net     = ["dep:reqwest"]                    # update --check
migrate = ["net", "dep:crypto_box"]          # migrate (GitHub upload uses both)
backup  = ["dep:aes-gcm", "dep:argon2"]
cloud   = ["net", "dep:evnx-crypto", …]      # auth, vault, cloud, org
full    = ["migrate", "backup"]
```

The prebuilt binaries are built with `--all-features`.

---

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Contributions are welcome in: additional format converters, secret pattern improvements, Windows enhancements, extended `.env` format support, and integration examples.

---

## License

MIT — see [LICENSE](LICENSE).

---

## Credits

Built by [Ajit Kumar](https://github.com/urwithajit9).

Related projects: [python-dotenv](https://github.com/theskumar/python-dotenv), [dotenvy](https://github.com/allan2/dotenvy), [direnv](https://direnv.net/), [git-secrets](https://github.com/awslabs/git-secrets).

---

[Website](https://www.evnx.dev) | [Issues](https://github.com/urwithajit9/evnx/issues) | [Discussions](https://github.com/urwithajit9/evnx/discussions) | [Support](mailto:support@evnx.dev) | [Security](SECURITY.md)