# Releasing evnx

Nine channels fire from one tag. This is the order, and the traps.

> ⚠️ **Written 2026-10-05**, after four releases that each hit something nobody
> had written down. Every warning here is something that actually happened.

---

## What a tag sets off

Pushing `vX.Y.Z` to **`main`** starts three workflows, and a fourth chains off
one of them:

| Workflow | Fires on | Publishes |
|---|---|---|
| `release.yml` | `v*` tag | build provenance per archive; `sbom` (CycloneDX, attested) and `attest-sbom` (the SBOM attached to every archive) → GitHub Release (18 assets, the SBOM and its `.sha256` among them) → ghcr.io image, Homebrew tap, Scoop bucket, **winget**, **crates.io** (`publish-crate`, RM-27); `verify-provenance` checks the published assets |
| `python-publish.yml` | `v*` tag | PyPI, by trusted publishing (RM-27) |
| `npm-publish.yml` | **`release.yml` completing** | npm — 5 platform packages, then `@evnx/cli` |

**crates.io, PyPI and npm publish by trusted publishing** (RM-27, v0.11.0; npm since
v0.17.1): each trades GitHub's OIDC token for a short-lived one, and no registry token is stored.
That needs, once, a trusted publisher on each registry:

- **PyPI**: the evnx project → Settings → Publishing → GitHub: owner `urwithajit9`,
  repository `evnx`, workflow `python-publish.yml`, environment `pypi`.
- **crates.io**: the evnx crate → Settings → Trusted Publishing: repository
  `urwithajit9/evnx`, workflow `release.yml`.
- **npm**: each of the six packages (`@evnx/cli` and the five `@evnx/evnx-<os>-<cpu>`) →
  Settings → Trusted Publisher → GitHub Actions: `urwithajit9`, `evnx`, workflow
  `npm-publish.yml`, no environment, and `npm publish` allowed (a new one allows only
  staging). npm checks none of this until a publish. ⚠️ A new one **expires after 2 days**
  without a successful publish, so add all six on the day of the tag. If they expired, or the
  run fails, fix them and run `npm-publish.yml` by hand, with the id of the `release.yml` run and the version.

Without them the publish step fails and nothing is sent. `publish-crate` checks
that the tag equals `Cargo.toml`'s version, and skips a version already on
crates.io, so a re-run is safe. Delete the old `PYPI_API_TOKEN` secret (and any
crates.io token) after the first release that publishes this way.

⛔ **Never tag from a feature branch.** Three of those fire on `v*` regardless of
which branch the tag points at, so a stray tag publishes a feature branch to five
registries. Tag only from `main`, after the PR is merged.

---

## Before the tag

### 1 · The server, if the release needs one

⚠️ **Deploy `api.evnx.dev` first.** A CLI command that 404s against production is
worse than one that does not exist. 0.8.0 needed `GET /auth/devices`; 0.9.0 needed
the organisation endpoints and migrations 010–012.

```bash
curl -s https://api.evnx.dev/health     # the build sha must be the one you expect
```

### 2 · Documentation, if a command is new

⚠️ **The binary prints documentation URLs, and they are compiled in.**
`src/docs.rs` holds one `CommandDoc` per subcommand, and five tests hold them to
the host and path shape — but **no test can tell whether the page exists.**

So the order is: publish the guide, verify the URL, *then* add the `docs.rs`
entry.

```bash
curl -s -o /dev/null -w '%{http_code}\n' https://docs.evnx.dev/cli/commands/<name>
```

ⓘ `draft: true` in a guide's frontmatter means **unlisted, not unreachable** —
`getGuide()` does not filter drafts, only `getAllGuides()` does. So a draft guide
answers 200 while being absent from the sidebar, the index and the sitemap. Good
enough for the binary, not good enough for a release.

⚠️ **Internal links in guides are written `/guides/...`, never `/cli/...`.**
`DOCS_MODE` rewrites the prefix at render time. Writing the rendered form produces
links that are dead on the live site, and `pnpm check:links` is what catches it.

### 3 · The version, in both places

```bash
# evnx/Cargo.toml  →  version = "X.Y.Z"
cargo check          # updates Cargo.lock's own entry
```

Pins in the docs also carry it: in `README.md` the `ghcr.io/urwithajit9/evnx:X.Y.Z` Docker
example, the pre-commit `rev: vX.Y.Z` and the `EVNX_VERSION` examples, the same `EVNX_VERSION`
examples in `docs/GETTING_STARTED.md`, and for a minor the supported-versions table in
`SECURITY.md`. `git grep -n 'OLD\.VERSION' -- README.md docs/GETTING_STARTED.md SECURITY.md`
before the tag; a line that describes the old release (`From v0.15.0 the archives carry…`)
stays.
The packaging artefacts (npm, PyPI, Homebrew, Scoop, winget) all derive the version from
the tag.

### 4 · CHANGELOG, and say why the number

In `0.x`, features are a **minor** bump and fixes are a patch. A change to the
output of a command that already shipped is a compatibility change, which is also
a minor bump — 0.8.0 was 0.8.0 rather than 0.7.1 for exactly that reason, and the
entry says so. Write that reasoning down; somebody will ask.

**During stabilisation (0.16.x)** a patch may also add small opt-in flags and
settings (`--skip-without-env`, `--no-hints`, `[spec] hints`, a new pre-commit
hook) as long as no existing default changes: a command run the way it ran on the
previous patch gives the same result. Anything that changes a default, removes a
flag or changes an existing output is still a minor bump.

⛔ **Two branches both adding to `## [Unreleased]` always conflict, and the
resolution is to keep BOTH `###` sections.**

Every branch inserts its entry at the same anchor, so any branch cut before
another one merges will conflict on this file. Taking either side whole is
silently wrong and **no test catches it** — a dropped changelog entry breaks
nothing, so CI stays green and the release note is simply missing a fix.

That is not hypothetical. `fix(diff): --format json printed secret values`
(#117) merged with its code intact and its entry gone: the branch was updated
from a `main` that already had #116's entry, the merge commit resolved the
conflict by taking `main`'s copy whole, and the squash carried that onto `main`.
It took #118 to put it back, and it was found by comparing blob hashes rather
than by anything failing.

Two habits avoid it entirely:

* **Cut branches from an up-to-date `main`.** The conflict only exists when a
  branch predates another's merge.
* **When it happens anyway, merge the sections — never pick a side.** Both
  `###` headings belong under the one `## [Unreleased]`.

ⓘ If parallel branches ever become normal here, the structural fix is one file
per change in a `changelog.d/` directory, concatenated at release time, so two
branches never touch the same file. Not worth the tooling while work is
sequential — but this is the problem it solves.

### 5 · README, if the surface changed

The README enumerates commands. A new top-level command that is not there is a
command most people never find.

### 6 · Sync the winget-pkgs fork

⚠️ **`wingetcreate` fails if the fork is behind**, and it has been tens of
thousands of commits behind before. Sync it on GitHub before tagging.

### 7 · The gates

```bash
cargo fmt --check
cargo clippy --all-features --all-targets -- -D warnings
cargo clippy --all-targets -- -D warnings      # default features too
cargo test --all-features
cargo build --release --all-features && ./target/release/evnx --version
```

⚠️ **Lint both feature sets.** CI has linted only `--all-features` before, which
is how unused imports under default features survived.

### 7a · The install URL and the install script (WP-16)

The one address in every doc and in `evnx update` is `https://evnx.dev/install.sh`
(`core::build::INSTALL_URL`). It lives outside this repository: `evnx.dev/install.sh`
answers 308 with a redirect to `https://www.evnx.dev/install.sh`, which serves the script as
`text/plain` from `main`, and `dotenv.space/install.sh` serves the same file itself (200).
Both are kept answering 200 on purpose: install commands get copied without `curl -L`, and
a redirect turns those into a silent no-op (evnx-web's `next.config.js` explains the same
choice for its own rewrite). Making `evnx.dev` the primary domain, so it answers without the
`www` hop, is a host setting, not a change here. The `install-url`
workflow (`.github/workflows/install-url.yml`) checks both addresses against `main`'s
`scripts/install.sh` every day and on demand. It does not run on pull requests or pushes,
because the site updates up to an hour after a merge. A second workflow,
`install-container` (`.github/workflows/install-container.yml`), runs `scripts/install.sh`
every Monday and on demand in a fresh Ubuntu container and checks that the installed
`evnx --version` is the latest release and that `evnx commands --json` lists the features
the prebuilt binaries carry. Run it once from the Actions tab after the first release that
has it. Check by hand before tagging, from a
machine that can reach it:

```bash
curl -fsSL https://evnx.dev/install.sh | diff - scripts/install.sh && echo same
curl -fsSL https://dotenv.space/install.sh | diff - scripts/install.sh && echo same
curl -sI https://evnx.dev/install.sh | head -1           # 200 once evnx.dev is the primary domain
```

The install script ships on merge to `main`, not with the tag; the
`install-script` job runs its stubbed tests on every pull request, but only a run on a
clean machine proves the live path:

```bash
docker run --rm -it ubuntu:24.04 bash -lc '
  apt-get update -qq && apt-get install -y -qq curl ca-certificates >/dev/null
  curl -fsSL https://evnx.dev/install.sh | EVNX_MODIFY_PATH=1 bash
  . ~/.bashrc && evnx --version'
```

Run it again without `EVNX_MODIFY_PATH`, paste the "Use it now" line it prints, then
`evnx --version`. It installs the latest *published* release, so it tests the last tag, not
the branch.

### 7b · Manifests outside this repository (WP-16)

Completions ship in the Linux and macOS archives (`completions/`). This repository's
workflow generates the Homebrew formula and installs them there; these stay manual:

- **Homebrew tap** (`urwithajit9/homebrew-evnx`): the formula is generated by `release.yml`
  and now calls `bash_completion`, `zsh_completion` and `fish_completion`. Read the first
  generated formula before trusting it.
- **Scoop bucket** (`scoop-evnx`) and **winget** (`urwithajit9.evnx`): Windows archives carry no
  completions; nothing to change. PowerShell users run `evnx completions powershell`.
- **npm** (`@evnx/cli`) and **pip** (`evnx`): no hook installs shell completions from a
  package; the README tells those users to run `evnx completions <shell>` once.

### 7c · Web sync (evnx-web)

Outside this repository, after the tag: `changelog:sync`, `versions.json` and `cli:index`
in evnx-web, so the website shows this CHANGELOG and the new command surface. The 0.14.1
sync and DOC-2b were not done before this release; do them with it.

---

## The tag

```bash
git checkout main && git pull origin main
scripts/check-release-version.sh vX.Y.Z   # the workflows run it too, before anything is published
git tag -a vX.Y.Z -m "evnx vX.Y.Z"
git push origin vX.Y.Z
```

---

## After the tag — what to actually check

⚠️ **A green workflow run is not evidence that anything published.** Each of
these has produced a green run while publishing nothing:

⚠️ **Check the command surface, not just `--version`.** Every release check this
project has ever run read the version string and stopped. That is how PyPI
shipped five releases with no cloud commands without anyone noticing: the binary
reported the right version and was missing a third of its features.

```bash
# for each channel's artefact:
"$BIN" --version
scripts/check-build-features.sh "$BIN"   # exit 1 names any missing feature
```

It reads the compiled feature list from `evnx commands --json`, so it covers
`migrate` and `backup` too; probing `cloud --help` and `org --help` did not
(I-200). The wheel and npm jobs run the same script.

| Channel | Check | The trap |
|---|---|---|
| GitHub Release | 18 assets: 8 archives, the SBOM, and a `.sha256` for each | `verify-provenance` checks the build provenance of every archive and the SBOM attestation (`--predicate-type https://cyclonedx.org/bom`) of one |
| **npm** | `npm view @evnx/cli version` | `npm-publish.yml` fires on `release.yml` *completing* — including when it **fails**, where it correctly skips and still reports green. A green npm run means nothing; read the registry. A **red** one is safe to re-run: the publish steps skip every version already in the registry and finish the rest (I-256). Only an auth failure ("check the trusted publisher") needs a change on npmjs.com first. |
| **crates.io** | `curl -A … https://crates.io/api/v1/crates/evnx` shows the version | `publish-crate` in `release.yml` since v0.11.0 (RM-27). It was a manual `cargo publish` that evnx-crypto skipped twice (0.1.1, 0.1.2). It fails without the trusted publisher above. |
| PyPI | install the wheel and run the binary — **and run `scripts/check-build-features.sh` on it** | ⚠️ Built with `--features full` until 0.9.0, and `full` excludes `cloud`. Five releases of wheels had no `auth`, `vault`, `cloud` or `org`. Fixed to `--all-features`; **verify it on the first release after 0.9.0.** |
| Homebrew / Scoop | formula and manifest bumped | |
| ghcr.io | new digest, not the old one | |
| **winget** | a PR against microsoft/winget-pkgs | 8 of 34 versions held up, for three different reasons. See "Winget validation" below. |
| install script | run `install-container` from the Actions tab once the release is out | It installs the *latest* release, so before the tag it tests the previous one; otherwise it runs on Mondays. |

⚠️ **Checking crates.io needs a `User-Agent`.** Their API refuses an anonymous
request and answers with HTML, so a naive `curl | python3 -c 'json.load(...)'`
dies with a decode error that reads exactly like the crate is missing. It is not:

```bash
curl -s -H "User-Agent: evnx-release-check (urwithajit9)" \
  https://crates.io/api/v1/crates/evnx \
  | python3 -c "import json,sys; print(json.load(sys.stdin)['crate']['max_version'])"
```

Cost ten confusing minutes during 0.9.0, on a release that had in fact published
correctly.

⚠️ **Do not probe a release with `npx -y @evnx/cli@X.Y.Z --version` on a machine
that has evnx installed.** A package-manager install earlier in `PATH` answers
instead, and the output looks like a broken release. Probe the artefact:

```bash
cd "$(mktemp -d)" && npm install @evnx/cli@X.Y.Z >/dev/null && ./node_modules/@evnx/cli/bin/evnx --version
```

### Provenance (RM-26, RM-81, RM-82)

Each build job signs a SLSA provenance attestation for its archive through
Sigstore before uploading it. `verify-provenance` then runs, against the
published assets, the same check the release notes give users:

```bash
gh attestation verify evnx-x86_64-unknown-linux-musl.tar.gz -R urwithajit9/evnx \
  --signer-workflow urwithajit9/evnx/.github/workflows/release.yml \
  --source-ref refs/tags/vX.Y.Z --deny-self-hosted-runners
```

The `attest-sbom` job runs after the builds and the `sbom` job and attaches the
CycloneDX SBOM to every archive as a second attestation (predicate type
`https://cyclonedx.org/bom`). It has the same one-retry pattern, and `release`
waits for it. `verify-provenance` checks it on one archive:

```bash
gh attestation verify evnx-x86_64-unknown-linux-musl.tar.gz -R urwithajit9/evnx \
  --predicate-type https://cyclonedx.org/bom
```

The `actions/attest-sbom` step is pinned by full commit SHA (v4.1.0), like every other
action in the file.

ⓘ **One failed attempt is retried by the build itself** (since v0.11.0): the first
attest step may fail, and after 60 seconds a second one runs. A yellow warning,
"attestation failed once; retrying in 60s", is that and needs nothing. Added after
the second fork dry run lost two of seven builds to a Rekor read timeout
(`error fetching tlog entry … network timeout`).

**PyPI did not publish, and re-running its failed jobs does not help?** Actions →
*Publish to PyPI* → **Run workflow**, branch `main`, and type the tag
(`v0.17.0`). It builds that tag with the workflow on `main`, so a fix to the
workflow reaches a release that is already tagged. A version that is on PyPI
already fails at the last step and changes nothing.

⚠️ **An attest step failed twice** (Sigstore or GitHub's attestation API stayed
down, or a permission was refused). That build job is red, so `release` never ran:
**no GitHub Release, and nothing from Homebrew, Scoop, winget, ghcr, npm or
crates.io.** But
`python-publish.yml` fires on the tag itself, so **PyPI may already be out.**

1. **Re-run failed jobs** on the same `release.yml` run. The build re-signs, and
   `release` and everything after it run as normal.
2. ⛔ **Never delete or move the tag.** PyPI cannot take the same version twice, and
   the channels that already published would point at a different commit.
3. If Sigstore stays down, wait. Its status page is
   [status.sigstore.dev](https://status.sigstore.dev); the public instance targets
   99.5% availability.

⚠️ **`verify-provenance` failed.** Everything is already published; this job gates
nothing (owner decision, 2026-10-27). Read its log: an `::error::` names each archive
that did not verify. Run the command above locally on one archive. If it passes
there, re-run the job. If it fails there too, treat it as a security incident until
explained: a published archive does not match what the build signed.

### Winget validation

Every tag opens a PR on `microsoft/winget-pkgs` for `urwithajit9.evnx` (the
`publish-winget` job). Microsoft's bot installs the release on a test VM, scans it with
Defender and runs it; a community moderator then approves. Most releases merge the same day.
When one does not, the bot's message is generic, so read the moderator's "Validation ended
with" comment to see which of the causes below it is.

⚠️ Do not read a merged PR's final labels as its history: `Validation-Defender-Error`
is *removed* once cleared, so a blocked-then-cleared PR looks identical to one that sailed
through. `scripts/trace-winget-history.sh` reads the label *events* and comments of every
evnx PR and prints the table below (needs `gh` logged in and `jq`).

#### The record (traced 2026-11-19)

35 PRs since the first submission (34 versions and one metadata change). 27 merged with no
hold-up, all on the day or within two days. Six were held up and then merged, one was closed
and one is still open:

| Version | PR | Opened → merged | What blocked it | How it cleared |
|---|---|---|---|---|
| 0.3.7 | [#350273](https://github.com/microsoft/winget-pkgs/pull/350273) | 03-20 → 03-23 (3 d) | Defender flagged the unsigned `evnx.exe` ("Installer failed security check … 0x80004005"; ML verdict `Trojan:Win32/Sprisky.U!cl`). A re-run then hit an installation error. | Moderator re-ran (`@wingetbot run`); a later run passed |
| 0.3.8 | [#353869](https://github.com/microsoft/winget-pkgs/pull/353869) | 03-30 → 04-01 (2 d) | The same Defender security-check failure (0x80004005) | A re-run passed |
| 0.10.9 | [#456321](https://github.com/microsoft/winget-pkgs/pull/456321) | 10-19 → **still open** | `Validation-Executable-Error`: `evnx.exe` returned `-1073741515` (`0xC0000135`, STATUS_DLL_NOT_FOUND). The test VM had no Visual C++ runtime (`VCRUNTIME140.dll`). | Never cleared; later versions superseded it. The cause was fixed on 2026-11-12 (`+crt-static`, "build evnx.exe with the C runtime linked in"). **Close it.** |
| 0.10.12 | [#457033](https://github.com/microsoft/winget-pkgs/pull/457033) | 10-20 → 11-10 (21 d) | `Validation-Defender-Error`, four runs in a row. A WDSI submission (`c08dbec2…`) came back "No malware detected", but re-runs still failed. | A moderator read the log: "Another scan already in progress … Defender race condition". Cleared and approved 11-10. |
| 0.12.0 | [#467535](https://github.com/microsoft/winget-pkgs/pull/467535) | 11-01 → 11-10 (9 d) | `Validation-Defender-Error`, twice | Same Defender race; moderator cleared 11-10 |
| 0.13.0 | [#474876](https://github.com/microsoft/winget-pkgs/pull/474876) | 11-08 → **closed** | `Validation-Installation-Error` ("issue with installing the application"). Built before the 11-12 C-runtime fix, so most likely the same missing DLL. The `.exe` itself scanned clean on WDSI. | Closed as superseded by 0.14.0, which passed |
| 0.14.1 | [#479702](https://github.com/microsoft/winget-pkgs/pull/479702) | 11-13 → 11-19 (6 d) | `Validation-Defender-Error` | Defender race; moderator cleared 11-16, approved 11-19 |
| 0.15.0 | [#483997](https://github.com/microsoft/winget-pkgs/pull/483997) | 11-19 → 11-19 | `Validation-Defender-Error` | Defender race; moderator cleared and approved within the hour |

#### Three different causes behind the same message

1. **A real Defender verdict on the unsigned binary** (0.3.7, 0.3.8; March 2026). A
   cloud-delivered ML verdict, `Trojan:Win32/Sprisky.U!cl`, not a signature match, so it is
   **not stable across releases in either direction**. Clearance: submit the **.exe** (not
   the ZIP) at `microsoft.com/en-us/wdsi/filesubmission` as an incorrect detection, then ask
   for a re-run. The lasting fix is code-signing the Windows binary.
2. **The validator's own Defender race** (0.10.12, 0.12.0, 0.14.1, 0.15.0; since October
   2026). The log says `MpScan … ERROR: Another scan already in progress, cannot start scan`.
   Nothing is wrong with evnx; re-runs often hit the same race, and a moderator clears it by
   hand. A WDSI submission does not help here.
3. **A missing Visual C++ runtime** (0.10.9, most likely 0.13.0). `0xC0000135` /
   `-1073741515` when the bot runs `evnx.exe`. Fixed for good on 2026-11-12 by linking the C
   runtime statically (`+crt-static` in `release.yml`); 0.14.0 and later passed this step.

#### When the bot blocks a release

1. Wait for the moderator's "Automatic Validation ended with" comment, or open the linked
   Azure pipeline run, and match it to a cause above.
2. **Defender race:** comment once, quoting the `MpScan … Another scan already in progress`
   line, and ask for a re-run or a manual clear. Do not change the URL or hash.
3. **Real Defender verdict:** submit the `.exe` to WDSI, post the submission ID and the
   result on the PR, then `@wingetbot run`.
4. **Executable or installation error:** reproduce on a clean Windows VM without the Visual
   C++ Redistributable before anything else.
5. A PR that is superseded by a later version: close it with a one-line note, so it does not
   sit open (0.10.9 still does).

---

## Known, and deliberately not fixed

| | |
|---|---|
| **The Marketplace action is released from its own repo, not from here.** `publish-action.yml` was removed 2026-11-08. On every CLI tag it created an `evnx-action` release named after the CLI version (`v0.13.0`), marked it Latest and moved a floating `v0` tag, while the action's README tells users `@v1`. So the Marketplace advertised `v0.13.0` and `@v1` sat at 2026-10-07, missing every fix since. A CLI release needs nothing in `evnx-action`: it installs `version: latest` at runtime. Release the action with its own `v1.x` tags when the action changes. The `EVNX_ACTION_PAT` secret can be deleted. (The pinned-install 404 noted here before was fixed in action v1.0.) |
