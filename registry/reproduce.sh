#!/usr/bin/env bash
#
# Reproduce every submitted digest.
#
# Usage: registry/reproduce.sh <submissions-dir>
#
# For each submitted version: clone the repository at the exact commit,
# validate the profile, recompute its content digest, and compare with what
# was submitted. A mismatch fails.
#
# This is what makes the registry's promise real. Without it, a submission
# could claim any digest, and the check a user's machine performs before
# running a fetched profile would be comparing against a number the
# publisher made up.
#
# Runs the same `cratelier profile validate` a user would, which executes
# the profile's script in the same sandbox: no filesystem, network, or
# process access, and no writing outside the project it generates.

set -euo pipefail

submissions="${1:?usage: reproduce.sh <submissions-dir>}"

if [[ ! -d "$submissions" ]]; then
  echo "no submissions directory at $submissions; nothing to reproduce"
  exit 0
fi

# Built once, then reused for every submission.
cargo build --quiet -p cratelier
cratelier="$(pwd)/target/debug/cratelier"

failures=0
checked=0

# Pull the fields out of a submission's [[versions]] blocks. Done with awk
# rather than a TOML parser so this script has no dependencies beyond what
# a runner already has; `cratelier-registry check` has already proved the
# file is well formed by the time we get here.
read_versions() {
  awk '
    /^\[\[versions\]\]/ { if (v != "") print v, git, rev, path, digest; v=""; git=""; rev=""; path=""; digest="" }
    /^version[[:space:]]*=/ { gsub(/.*= *"|".*/, ""); v=$0 }
    /^git[[:space:]]*=/     { gsub(/.*= *"|".*/, ""); git=$0 }
    /^rev[[:space:]]*=/     { gsub(/.*= *"|".*/, ""); rev=$0 }
    /^path[[:space:]]*=/    { gsub(/.*= *"|".*/, ""); path=$0 }
    /^digest[[:space:]]*=/  { gsub(/.*= *"|".*/, ""); digest=$0 }
    END { if (v != "") print v, git, rev, path, digest }
  ' "$1"
}

while IFS= read -r -d '' submission; do
  reference="$(awk '/^reference[[:space:]]*=/ { gsub(/.*= *"|".*/, ""); print; exit }' "$submission")"

  while read -r version git rev path digest; do
    [[ -z "${version:-}" ]] && continue
    checked=$((checked + 1))

    workdir="$(mktemp -d)"
    trap 'rm -rf "$workdir"' EXIT

    echo "== ${reference}@${version}"
    echo "   ${git} @ ${rev}"

    # --no-checkout so the commit is fetched before any of its content
    # lands on disk; --filter keeps a large repository from being cloned
    # whole for one directory.
    if ! git clone --quiet --no-checkout --filter=blob:none "$git" "$workdir/repo" 2>/dev/null; then
      echo "   FAIL: could not clone ${git}"
      failures=$((failures + 1))
      rm -rf "$workdir"; trap - EXIT; continue
    fi

    if ! git -C "$workdir/repo" checkout --quiet "$rev" 2>/dev/null; then
      echo "   FAIL: repository has no commit ${rev}"
      failures=$((failures + 1))
      rm -rf "$workdir"; trap - EXIT; continue
    fi

    profile="$workdir/repo/$path"
    if [[ ! -d "$profile" ]]; then
      echo "   FAIL: ${path} is not a directory at that commit"
      failures=$((failures + 1))
      rm -rf "$workdir"; trap - EXIT; continue
    fi

    output="$("$cratelier" profile validate "$profile" --digest 2>&1)" || {
      echo "   FAIL: the profile does not validate"
      echo "$output" | sed 's/^/     /'
      failures=$((failures + 1))
      rm -rf "$workdir"; trap - EXIT; continue
    }

    actual="$(echo "$output" | awk '/digest:/ { print $2 }')"
    if [[ "$actual" != "$digest" ]]; then
      echo "   FAIL: digest mismatch"
      echo "     submitted: ${digest}"
      echo "     actual:    ${actual}"
      failures=$((failures + 1))
    else
      echo "   ok: ${actual}"
    fi

    rm -rf "$workdir"; trap - EXIT
  done < <(read_versions "$submission")
done < <(find "$submissions" -name '*.toml' -print0)

echo
if (( failures > 0 )); then
  echo "${failures} of ${checked} submitted version(s) could not be reproduced"
  exit 1
fi

echo "${checked} submitted version(s) reproduced"
