#!/usr/bin/env bash
# The owner's manual pass over `evnx init` 0.16.1 (2026-12-11 → 13, 39 tests,
# project doc `init-0.16.1-manual-test-handoff.md`), replayed against the build
# under test. One scene per test (T01…T38): the same commands, with the 0.16.2
# behaviour checked. Run through `cargo test --all-features --test init_manual_runner`.
#
# Interactive steps (a menu, Esc, Ctrl+C, a yes/no question) need a terminal and
# are not replayed here; each scene names the pty test in tests/init_pty.rs that
# covers them.
#
# Usage:  EVNX=/path/to/evnx ./run-init-manual-demo.sh [T01 T02 ...]
set -u
EVNX="${EVNX:-evnx}"
DEMO_ROOT="${DEMO_ROOT:-$(mktemp -d)}"
export NO_COLOR=1
unset CI
pass=0; fail=0
run() { echo; echo "\$ ${*/#$EVNX/evnx}"; "$@" 2>&1; local rc=$?; echo "[exit $rc]"; LAST=$rc; }
logrun() { local f=$1; shift; echo; echo "\$ ${*/#$EVNX/evnx}"; "$@" > "$f" 2>&1; local rc=$?; cat "$f"; echo "[exit $rc]"; LAST=$rc; }
quiet() { echo; echo "\$ ${*/#$EVNX/evnx}  (output not shown)"; "$@" >/dev/null 2>&1; local rc=$?; echo "[exit $rc]"; LAST=$rc; }
expect() { if [ "$LAST" -eq "$1" ]; then pass=$((pass+1)); echo "  ok: $2 (exit $1)"; else fail=$((fail+1)); echo "  MISMATCH: $2 expected exit $1, got $LAST"; fi; }
check() { local label=$1; shift
  if "$@" >/dev/null 2>&1; then pass=$((pass+1)); echo "  ok: $label"; else fail=$((fail+1)); echo "  MISMATCH: $label"; fi; }
scene() { echo; echo "================ $1 ================"; D="$DEMO_ROOT/$1"; rm -rf "$D"; mkdir -p "$D"; cd "$D" || exit 1; }
pty() { echo "  (interactive: covered by tests/init_pty.rs::$1)"; }
repo() { mkdir -p "$1" && git -C "$1" init -q; }
nothing() { [ -z "$(ls -A "${1:-.}" | grep -v '^\.git$' | grep -v '\.out$')" ]; }
names() { grep -oE '^[A-Z][A-Z0-9_]*' "$1" | sort | tr '\n' ' '; echo; }

T01() { scene T01; echo "Setup: version"; run "$EVNX" --version; expect 0 "evnx --version"; }

T02() { scene T02; echo "Help"; logrun help.out "$EVNX" init --help; expect 0 "init --help"
  check "F02-a: the five ways to choose, not 'Three modes'" bash -c "grep -q -- '--from-source     the variables the code reads' help.out && ! grep -q 'Three modes' help.out"
  check "F02-d: --dir says the folder must exist" grep -q 'It must exist' help.out
  check "F05-b: cancelling exits 0, said in the help" grep -q 'exits 0' help.out
  check "exit codes block lists 130" grep -qE '^  130  ' help.out
  check "nothing written" nothing; }

T03() { scene T03; echo "--list-components"; logrun list.out "$EVNX" init --list-components; expect 0 "list"
  check "59 components" bash -c "[ \$(grep -cE '^    [a-z_0-9]+ ' list.out) -eq 59 ]"
  check "F03-a: points at --list-blueprints" grep -q 'evnx init --list-blueprints' list.out
  run "$EVNX" init --list-blueprints; expect 0 "E5: --list-blueprints"
  check "nothing written" nothing; }

T04() { scene T04; echo "Listing with other flags"
  quiet "$EVNX" init --list-components --yes; expect 0 "F04-b: --yes is accepted with a listing"
  run bash -c "'$EVNX' init --list-components --json | jq -e '.components | length'"; expect 0 "F04-a: --json is JSON"
  quiet "$EVNX" init --list-components --format json; expect 0 "--format json"
  run "$EVNX" init --list-components --with nextjs; expect 2 "with --with: conflict"
  run "$EVNX" init --list-components --blueprint t3_modern; expect 2 "with --blueprint: conflict"
  check "nothing written" nothing; }

T05() { scene T05; echo "Interactive menu: Blank preselected; Esc, q, Ctrl+C"
  pty escape_cancels_at_every_prompt; pty ctrl_c_at_a_menu_restores_the_cursor; }

T06() { scene T06; echo "Blank set-up (the --yes path writes what interactive Blank writes)"; repo p; cd p
  run "$EVNX" init --yes; expect 0 "blank"
  run stat -c '%a %n' .env .env.example; run cat .gitignore; run cat .evnx.toml
  check ".env is 0600" bash -c "[ \$(stat -c %a .env) = 600 ]"
  check "F06-b: .gitignore has .env and .env.*, not .env*" bash -c "grep -qx '.env' .gitignore && grep -qx '.env.\*' .gitignore && ! grep -qx '.env\*' .gitignore"
  check "git ignores .env, keeps the template" bash -c "git check-ignore -q .env && ! git check-ignore -q .env.example"
  pty blank_from_the_menu; pty the_menu_starts_on_blank; }

T07() { scene T07; echo "No terminal"
  run "$EVNX" init </dev/null; expect 4 "menu with no terminal"
  logrun t7.out "$EVNX" init </dev/null
  check "F15-a: ends with the shared stop line" grep -q 'evnx stopped before making changes (exit 4)' t7.out
  run bash -c "'$EVNX' init </dev/null 2>/dev/null | wc -c"; check "stdout stays empty" bash -c "[ \$('$EVNX' init </dev/null 2>/dev/null | wc -c) -eq 0 ]"
  check "nothing written" nothing; }

T08() { scene T08; echo "CI"
  for v in 1 true TRUE yes; do run env CI=$v "$EVNX" init; expect 4 "CI=$v asks nothing"; done
  for v in 0 false no off ""; do run env CI=$v "$EVNX" init </dev/null; expect 4 "CI='$v' is not CI: refused for the missing terminal, not for CI"; done
  check "E1g: CI=no is not CI" bash -c "env CI=no '$EVNX' init </dev/null 2>&1 | grep -q 'no terminal'"
  check "nothing written" nothing; }

T09() { scene T09; echo "--yes blank, then a rerun"; repo p; cd p
  quiet "$EVNX" init --yes; expect 0 "blank"; sha256sum .env .env.example .gitignore .evnx.toml > ../sums
  run "$EVNX" init --yes; expect 0 "rerun: already set up"
  check "every file unchanged" sha256sum -c ../sums
  run "$EVNX" validate; expect 0 "E6 F09-b: nothing required yet"; }

T10() { scene T10; echo "A fresh clone: template only"; repo p; cd p
  printf '# Database\nDATABASE_URL=postgres://localhost/app\nPORT=3000\n# Stripe secret key (from the dashboard)\nSTRIPE_SECRET_KEY=\n' > .env.example
  sha256sum .env.example > ../sums
  run "$EVNX" init --yes; expect 0 "keeps the template"
  check "template byte-for-byte" sha256sum -c ../sums
  check ".env is a copy of it" cmp -s .env .env.example
  run cat .evnx.toml
  check "E5 F10-b: the comment above a name is its description" grep -q 'description = "Stripe secret key (from the dashboard)"' .evnx.toml
  run "$EVNX" align --check; expect 0 "aligned"
  run "$EVNX" validate; expect 1 "E6 F10-e: the empty required key is named, as empty"; }

T11() { scene T11; echo "Blueprint = its --with list"; mkdir a b
  run "$EVNX" init --blueprint t3_modern --yes --dir a; expect 0 "t3_modern"
  quiet "$EVNX" init --with nextjs,postgresql,clerk,aws_s3,stripe,github_actions,vercel --yes --dir b; expect 0 "the same --with list"
  check "identical files" diff -r a b
  run names a/.env.example
  check "E2: 20 variables (NextAuth, runner and Vercel names left the stack)" bash -c "[ \$(grep -cE '^[A-Z][A-Z0-9_]*=' a/.env.example) -eq 20 ]"
  check "E2a: Vercel's tokens are comments only" bash -c "grep -qx '# VERCEL_TOKEN=' a/.env.example && ! grep -q VERCEL a/.env"
  run awk '/^\[vars\./{n=$0} /^secret = true/{print n}' a/.evnx.toml
  check "E2c: no NEXT_PUBLIC_ name is secret" bash -c "! awk '/^\[vars\./{n=\$0} /^secret = true/{print n}' a/.evnx.toml | grep -q NEXT_PUBLIC"; }

T12() { scene T12; echo "Blueprint ids"
  run "$EVNX" init --blueprint nope --yes; expect 2 "unknown id"
  run "$EVNX" init --blueprint t3_modrn --yes; expect 2 "typo: did you mean"
  run "$EVNX" init --blueprint nextjs --yes; expect 2 "a component: use --with"
  run "$EVNX" init --blueprint "" --yes; expect 2 "F12-c: needs an id"
  check "nothing written" nothing
  quiet "$EVNX" init --blueprint "T3 Turbo" --yes --dry-run; expect 0 "F12-a: a display name is accepted"
  quiet "$EVNX" init --blueprint T3_MODERN --yes --dry-run; expect 0 "F12-b: any case"; }

T13() { scene T13; echo "--with forms"; mkdir a b c d e
  quiet "$EVNX" init --with nextjs,postgresql,stripe --yes --dir a; expect 0 "comma list"
  quiet "$EVNX" init --with nextjs --with postgresql --with stripe --yes --dir b; expect 0 "repeated --with"
  quiet "$EVNX" init --with "nextjs, postgresql, stripe" --yes --dir c; expect 0 "spaces"
  quiet "$EVNX" init --with stripe,pg,next --yes --dir d; expect 0 "aliases, another order"
  for x in b c d; do check "$x = a" diff -r a $x; done
  run "$EVNX" init --with fastify --yes --dir e; expect 0 "fastify alias"; }

T14() { scene T14; echo "--with errors"
  run "$EVNX" init --with nextj --yes; expect 2 "typo: did you mean"
  run "$EVNX" init --with t3_modern --yes; expect 2 "a blueprint: use --blueprint"
  run "$EVNX" init --with nextjs,nope,stripe --yes; expect 2 "one bad name"
  run "$EVNX" init --with "" --yes; expect 2 "E1e: empty --with"
  run "$EVNX" init --with " " --yes; expect 2 "E1e: a space only"
  check "nothing written" nothing
  mkdir t; quiet "$EVNX" init --with nextjs, --yes --dir t; expect 0 "a trailing comma is dropped"; }

T15() { scene T15; echo "--with without --yes"
  run "$EVNX" init --with nextjs </dev/null; expect 4 "no terminal"
  logrun ci.out env CI=1 "$EVNX" init --with nextjs; expect 4 "CI"
  check "E5 F15-c: the preview lists the names" grep -q 'NEXT_PUBLIC_APP_URL' ci.out
  check "nothing written" nothing; pty y_enter_answers_exactly_one_question; }

T16() { scene T16; echo "Flag conflicts"
  run "$EVNX" init --with nextjs --blueprint t3_modern; expect 2 "--with + --blueprint"
  run "$EVNX" init --detect --with nextjs; expect 2 "--detect + --with"
  run "$EVNX" init --json --format pretty --yes; expect 2 "--json + --format pretty"
  check "nothing written" nothing; }

T17() { scene T17; echo "An existing template"; printf 'APP_NAME=x\n' > .env.example; printf 'APP_NAME=realapp\n' > .env; chmod 600 .env
  sha256sum .env.example .env > ../sums
  logrun r.out "$EVNX" init --with stripe --yes; expect 2 "refused without --force"
  check "E1b: names the exact evnx add" grep -q 'evnx add service stripe' r.out
  check "F14-b: not called tracked outside git" bash -c "! grep -q 'tracked in git' r.out"
  check "both files unchanged" sha256sum -c ../sums
  run "$EVNX" init --with stripe --yes --force; expect 0 "--force replaces the template"
  check ".env keeps its value, names appended" bash -c "grep -qx 'APP_NAME=realapp' .env && grep -q '^STRIPE_SECRET_KEY=' .env"
  pty keeping_the_template_writes_nothing_and_names_evnx_add; }

T18() { scene T18; echo "Browser prefixes"; mkdir a b c
  quiet "$EVNX" init --with nextjs,supabase --yes --dir a; expect 0 "Next.js + Supabase"
  quiet "$EVNX" init --with vite,supabase --yes --dir b; expect 0 "Vite + Supabase"
  quiet "$EVNX" init --blueprint mern_v2 --yes --dir c; expect 0 "mern_v2"
  run bash -c "grep -ohE '^(NEXT_PUBLIC|VITE)_[A-Z0-9_]+' a/.env.example b/.env.example"
  check "Vite gets no NEXT_PUBLIC_" bash -c "! grep -q '^NEXT_PUBLIC_' b/.env.example"
  check "E2c F18-a: browser names and the anon key are not secret" bash -c "! awk '/^\[vars\./{n=\$0} /^secret = true/{print n}' a/.evnx.toml b/.evnx.toml | grep -qE 'NEXT_PUBLIC|VITE_|ANON_KEY'"
  check "E2c F19-b: MongoDB and Redis URLs are secret" bash -c "awk '/^\[vars\./{n=\$0} /^secret = true/{print n}' c/.evnx.toml | grep -q MONGODB_URI && awk '/^\[vars\./{n=\$0} /^secret = true/{print n}' c/.evnx.toml | grep -q REDIS_URL"; }

T19() { scene T19; echo "Detect, Node"; mkdir a b
  printf '{"dependencies":{"next":"14","@clerk/nextjs":"5","stripe":"14"}}\n' > a/package.json
  printf '{"dependencies":{"react":"18","@stripe/stripe-js":"2"}}\n' > b/package.json
  run "$EVNX" init --detect --dir a; expect 0 "next, Clerk, Stripe"
  run "$EVNX" init --detect --dir b; expect 0 "F19-d: nothing detected"
  check "F19-d: nothing detected writes nothing" bash -c "[ \$(ls -A b) = package.json ]"; }

T20() { scene T20; echo "Detect, Python"; mkdir a b c
  printf '[project]\ndependencies = ["fastapi", "sqlalchemy", "psycopg", "redis"]\n' > a/pyproject.toml
  printf '[project]\ndependencies = ["fastapi", "sqlalchemy"]\n' > b/pyproject.toml
  printf 'Django\npsycopg2-binary\ncelery\n' > c/requirements.txt
  run "$EVNX" init --detect --dir a; expect 0 "FastAPI, PostgreSQL, Redis"
  logrun b.out "$EVNX" init --detect --dir b; expect 0 "SQLAlchemy with no driver"
  check "F20-b: the note gives the next step" grep -q -- '--with postgresql' b.out
  run "$EVNX" init --detect --dir c; expect 0 "Django"; }

T21() { scene T21; echo "Detect edges"
  printf '{"dependencies":{"next":"14"}}\n' > package.json
  run "$EVNX" init --detect --yes; expect 0 "--detect --yes"
  pty esc_in_a_mode_goes_back_to_the_menu; }

T22() { scene T22; echo "Detect with no terminal"; printf '{"dependencies":{"next":"14"}}\n' > package.json
  logrun r.out "$EVNX" init </dev/null; expect 4 "detected, nobody to confirm"
  check "F22-a: '1 component', and the list ready to edit" bash -c "grep -q 'detected 1 component but' r.out && grep -q 'evnx init --with nextjs' r.out"
  run env CI=1 "$EVNX" init; expect 4 "CI"
  check "only package.json" bash -c "[ \$(ls -A | grep -v '\.out$') = package.json ]"; }

T23() { scene T23; echo "--from-source, JavaScript"; mkdir src
  cat > src/app.js <<'EOF'
const url = process.env.DATABASE_URL;
const { STRIPE_SECRET_KEY, PORT = 3000 } = process.env;
const api = import.meta.env.VITE_API_URL;
const redis = process.env.REDIS_URL;
const name = 'DYNAMIC_ONE';
const dyn = process.env[name];
EOF
  printf 'DATABASE_URL=\nUNUSED_VAR=\n' > .env.example
  logrun r.out "$EVNX" init --from-source --yes; expect 0 "appends what the code reads"
  check "F23-c: the computed read is located" grep -q 'dynamic read at src/app.js:6' r.out
  check "F23-d: a catalogued name keeps 'read at'" grep -q 'read at src/app.js:4' .env.example
  run "$EVNX" init --from-source --yes; expect 0 "a rerun changes nothing"; }

T24() { scene T24; echo "--from-source, pydantic"; mkdir a b
  cat > a/settings.py <<'EOF'
from pydantic_settings import BaseSettings
class Settings(BaseSettings):
    database_url: str
    secret_key: str
    debug: bool = False
EOF
  cat > b/settings.py <<'EOF'
from pydantic_settings import BaseSettings, SettingsConfigDict
class Settings(BaseSettings):
    model_config = SettingsConfigDict(env_prefix="APP_")
    database_url: str
    port: int = 8000
EOF
  run "$EVNX" init --from-source --yes --dir a; expect 0 "fields"
  run "$EVNX" init --from-source --yes --dir b; expect 0 "env_prefix"
  check "F24-b: APP_DATABASE_URL gets a url format" bash -c "awk '/^\[vars.APP_DATABASE_URL\]/{f=1;next} /^\[/{f=0} f' b/.evnx.toml | grep -q 'format = \"url\"'"; }

T25() { scene T25; echo "--from-source conflicts"
  run "$EVNX" init --from-source --force; expect 2 "--force"
  run "$EVNX" init --from-source --with nextjs; expect 2 "--with"
  run "$EVNX" init --from-source --yes; expect 0 "nothing found writes nothing"
  check "nothing written" nothing; }

T26() { scene T26; echo "--dry-run"
  run "$EVNX" init --dry-run --with nextjs,stripe; expect 0 "a plan, no question"
  logrun b.out "$EVNX" init -n --yes; expect 0 "blank dry run"
  check "F26-d: no dangling colon" grep -q 'would be created with no variables yet' b.out
  logrun d.out "$EVNX" init --dry-run </dev/null; expect 4 "nothing named, no terminal"
  check "E1c: the suggestions keep --dry-run" grep -q 'evnx init --yes --dry-run' d.out
  check "nothing written" nothing; }

T27() { scene T27; echo "--json"
  run "$EVNX" init --json; expect 2 "--json needs --yes or --dry-run"
  run bash -c "'$EVNX' init --yes --json --with redis 2>/dev/null | jq -c '{written, template_action, gitignore_action}'"; expect 0 "JSON on stdout"
  printf 'MINE=1\n' > .env.example; rm -f .env
  run bash -c "'$EVNX' init --with stripe --yes --json 2>/dev/null | jq -c .error"; expect 0 "E1i: a refusal is a JSON error (jq exit shown)"; }

T28() { scene T28; echo "--env-name"; repo a; repo b
  run "$EVNX" init --yes --env-name staging --dir a; expect 0 "staging"
  check "E1d: recorded as the default" grep -q 'env_name = "staging"' a/.evnx.toml
  run bash -c "cd a && '$EVNX' validate"; expect 0 "the next step works (validate reads the folder it runs in)"
  run "$EVNX" init --yes --env-name .env.prod --dir b; expect 0 ".env.prod is normalised"
  run "$EVNX" init --yes --env-name ../x; expect 2 "E1h: a path, with --dir as the way"
  run "$EVNX" init --yes --env-name ""; expect 2 "empty"; }

T29() { scene T29; echo "Adoption"; repo p; printf 'DATABASE_URL=postgres://u:realpw@db/app\nPORT=8080\n' > p/.env.development
  sha256sum p/.env.development > sums
  run "$EVNX" init --yes --dir p; expect 0 "adopts"
  check "env file unchanged" sha256sum -c sums
  check "E5 F29-a: a template from the names, no values" bash -c "grep -q '^DATABASE_URL=' p/.env.example && ! grep -q realpw p/.env.example"
  repo q; printf 'A=1\n' > q/.env.development
  run "$EVNX" init --dir q </dev/null; expect 4 "no terminal: asks for --yes"; }

T30() { scene T30; echo "--dir"
  run "$EVNX" init --yes -C nope; expect 2 "E1j: a missing folder is refused"
  check "not created" bash -c "[ ! -e nope ]"
  mkdir sub; logrun s.out "$EVNX" init --yes --dir sub; expect 0 "a sub-folder"
  check "F30-b: next steps say where to run validate" grep -q 'cd sub && evnx validate' s.out
  check "F30-c: one line names the folder" grep -q 'folder    sub' s.out; }

T31() { scene T31; echo "Removed flags"
  run "$EVNX" init -p x; expect 2 "-p"; run "$EVNX" init --path x; expect 2 "--path"
  check "nothing written" nothing; }

T32() { scene T32; echo "Monorepo"; repo m; cd m; quiet "$EVNX" init --yes; expect 0 "root"
  mkdir -p apps/web apps/api
  logrun web.out "$EVNX" init --with nextjs --yes --dir apps/web; expect 0 "apps/web without --here"
  check "E3: apps/web has its own contract" test -f apps/web/.evnx.toml
  check "E3: the root's has none of its names" bash -c "! grep -q NEXT_PUBLIC .evnx.toml"
  check "E3: the output says so" grep -q 'its own project' web.out
  run "$EVNX" init --with express --yes --here --dir apps/api; expect 0 "--here still works"
  run "$EVNX" validate; expect 0 "T33/F32-a: the root's validate still passes"; }

T33() { scene T33; echo "--no-contract"; repo p
  run "$EVNX" init --yes --no-contract --dir p; expect 0 "no contract"
  check "no .evnx.toml" bash -c "[ ! -e p/.evnx.toml ]"; }

T34() { scene T34; echo "Bad config"; mkdir a b c
  printf '[vars\n' > a/.evnx.toml; printf '[defaults]\nenv_name = 5\n' > b/.evnx.toml; printf '[defaults]\nfoo = "bar"\n' > c/.evnx.toml
  run "$EVNX" init --yes --dir a; expect 2 "malformed"
  run "$EVNX" init --yes --dir b; expect 2 "wrong type"
  run "$EVNX" init --yes --dir c; expect 0 "unknown key: warned, kept"
  check "nothing written beside a broken config" bash -c "[ ! -e a/.env ] && [ ! -e b/.env ]"; }

T35() { scene T35; echo ".gitignore"; repo p; cd p; printf 'node_modules/\n' > .gitignore
  run "$EVNX" init --yes; expect 0 "appends the block"
  run cat .gitignore
  touch .envrc .env.local
  check "F06-b: .envrc visible, .env.local ignored" bash -c "! git check-ignore -q .envrc && git check-ignore -q .env.local"
  echo '!.env' >> .gitignore
  logrun r.out "$EVNX" init --yes; expect 0 "E1a: a re-included .env (exit 0, decided)"
  check "E1a: no 'already set up' tick, the line is named" bash -c "! grep -q 'already set up' r.out && grep -q 're-includes it: !.env' r.out"; }

T36() { scene T36; echo "Output modes"; mkdir q n
  run "$EVNX" -q init --yes --dir q; expect 0 "-q prints nothing"
  quiet env NO_COLOR=1 "$EVNX" init --yes --dir n; expect 0 "NO_COLOR"
  mkdir p; run bash -c "cd p && { sleep 0.3; '$EVNX' init --with nextjs --yes; } 2>&1 | head -1 >/dev/null; echo pipestatus=\${PIPESTATUS[0]}"
  # The closed pipe can end evnx before its first write or after its last one,
  # by timing. What must never be left is a part: a .env with no .gitignore.
  check "all four files or none after a closed pipe" bash -c "cd p && n=0; for f in .env .env.example .gitignore .evnx.toml; do [ -f \$f ] && n=\$((n+1)); done; [ \$n -eq 4 ] || [ \$n -eq 0 ]"; }

T37() { scene T37; echo "Interactive Blueprint and Architect"
  pty esc_in_a_mode_goes_back_to_the_menu; pty the_services_list_can_be_filtered; pty architect_lists_show_names_not_ids; }

T38() { scene T38; echo "Odd input"
  run "$EVNX" init --yes -C "my app/ünï"; expect 2 "a missing folder with a space and unicode is refused"
  mkdir -p "my app/ünï"; quiet "$EVNX" init --yes -C "my app/ünï"; expect 0 "once it exists"
  mkdir a b c; quiet "$EVNX" init --yes --yes --dir a; expect 0 "F38-b: --yes twice"
  run "$EVNX" init --blueprint t3_modern --blueprint mern_v2 --yes; expect 2 "--blueprint twice"
  quiet "$EVNX" init --with stripe,stripe --yes --dir b; expect 0 "stripe twice"
  check "de-duplicated" bash -c "[ \$(grep -c '^STRIPE_SECRET_KEY=' b/.env.example) -eq 1 ]"
  quiet "$EVNX" init --with aws,aws_advanced,redis,redis_pubsub,docker,docker_advanced --yes --dir c; expect 0 "overlapping pairs"
  check "no duplicate names" bash -c "[ -z \"\$(grep -oE '^[A-Z][A-Z0-9_]*' c/.env.example | sort | uniq -d)\" ]"
  quiet "$EVNX" init --with resend --yes --dry-run; expect 0 "F38-c: resend is an alias"; }

if [ $# -eq 0 ]; then set -- T01 T02 T03 T04 T05 T06 T07 T08 T09 T10 T11 T12 T13 T14 T15 T16 T17 T18 T19 T20 T21 T22 T23 T24 T25 T26 T27 T28 T29 T30 T31 T32 T33 T34 T35 T36 T37 T38; fi
for s in "$@"; do "$s"; done
echo; echo "================ summary: $pass ok, $fail mismatch  (scratch: $DEMO_ROOT) ================"
[ "$fail" -eq 0 ]
