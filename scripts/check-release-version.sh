#!/usr/bin/env bash
# The version in Cargo.toml, Cargo.lock and the top released heading of
# CHANGELOG.md must be one version, and so must the tag when it is given.
#
#   scripts/check-release-version.sh            # in a pull request
#   scripts/check-release-version.sh v0.17.0    # before and after tagging
#
# Exit 0 when they agree, 1 when they do not, 2 when one cannot be read.
set -euo pipefail
cd "$(dirname "$0")/.."

# The first `version` of [package]; the `=` may be aligned with spaces.
crate=$(sed -nE '/^\[package\]/,/^\[[^p]/s/^version[[:space:]]*=[[:space:]]*"([^"]+)".*/\1/p' Cargo.toml | head -n 1)
lock=$(grep -A1 '^name = "evnx"$' Cargo.lock | sed -nE 's/^version = "([^"]+)".*/\1/p')
changelog=$(sed -nE 's/^## \[([0-9][^]]*)\].*/\1/p' CHANGELOG.md | head -n 1)

for pair in "Cargo.toml:$crate" "Cargo.lock:$lock" "CHANGELOG.md:$changelog"; do
  if [ -z "${pair#*:}" ]; then
    echo "::error::no version found in ${pair%%:*}"
    exit 2
  fi
done

bad=0
differs() {
  echo "::error::$1 says $2, but Cargo.toml says $crate"
  bad=1
}
[ "$lock" = "$crate" ] || differs Cargo.lock "$lock"
[ "$changelog" = "$crate" ] || differs "CHANGELOG.md (its top released heading)" "$changelog"
if [ $# -gt 0 ] && [ "$1" != "v$crate" ]; then
  differs "the tag" "$1"
fi
if [ "$bad" -ne 0 ]; then
  echo "Nothing may be released until they agree."
  exit 1
fi
echo "ok: $crate in Cargo.toml, Cargo.lock and CHANGELOG.md${1:+, and the tag $1}"
