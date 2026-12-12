#!/usr/bin/env bash
# Publishes the pre-release of one delivered version on GitHub: the tag `v<version>` on the
# commit whose subject starts with `[<version>] ` on `origin/main`, the title "GeppUI <version>",
# and the notes of that version's entry in the CHANGELOG of that same commit. The version is
# the one the root `Cargo.toml` of `origin/main` holds, or the one given, which that commit's
# root `Cargo.toml` must hold. It refuses a version that is not on `origin/main`, one whose
# checks (pushed to main) did not pass, and one already released or tagged. A pre-release
# carries no file.
#
#   scripts/release.sh            the version of the root Cargo.toml on origin/main
#   scripts/release.sh 0.1.0
set -euo pipefail

repo="GeppLabs/GeppUI"

cd "$(dirname "$0")/.."
git fetch --quiet origin main

# The `version` of `[workspace.package]` in the root manifest of a commit.
manifest_version() {
  git show "$1:Cargo.toml" | awk '
    /^\[/ { inside = ($0 == "[workspace.package]"); next }
    inside && !found && /^version = "/ { sub(/^version = "/, ""); sub(/".*$/, ""); print; found = 1 }
  '
}

version="${1:-$(manifest_version origin/main)}"
if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z]+(\.[0-9A-Za-z]+)*)?$ ]]; then
  echo "usage: scripts/release.sh [<version>], such as 0.1.0 (found '$version')" >&2
  exit 2
fi
tag="v$version"

# The one commit on origin/main whose subject starts with "[<version>] ".
sha=""
found=0
while read -r candidate subject; do
  if [[ "$subject" == "[$version] "* ]]; then
    sha="$candidate"
    found=$((found + 1))
  fi
done < <(git log origin/main --format='%H %s')
if [[ "$found" -ne 1 ]]; then
  echo "no single commit on origin/main whose subject starts with [$version] (found $found)" >&2
  exit 1
fi

declared="$(manifest_version "$sha")"
if [[ "$declared" != "$version" ]]; then
  echo "the root Cargo.toml of $sha holds version '$declared', not $version" >&2
  exit 1
fi

checks="$(gh run list -R "$repo" --commit "$sha" --workflow Checks --branch main --event push \
  --json conclusion,status \
  --jq 'map(select(.status == "completed")) | first | .conclusion // "none"')"
if [[ "$checks" != "success" ]]; then
  echo "the checks of $sha did not pass (latest completed run: $checks)" >&2
  exit 1
fi

if gh release view "$tag" -R "$repo" >/dev/null 2>&1; then
  echo "$tag is already released" >&2
  exit 1
fi
set +e
git ls-remote --exit-code --tags origin "refs/tags/$tag" >/dev/null 2>&1
tag_status=$?
set -e
if [[ "$tag_status" -eq 0 ]]; then
  echo "the tag $tag already exists on origin" >&2
  exit 1
elif [[ "$tag_status" -ne 2 ]]; then
  echo "could not read the tags of origin (git ls-remote exited $tag_status)" >&2
  exit 1
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
git show "$sha:CHANGELOG.md" >"$work/changelog.md"
awk -v heading="## $version" '
  $0 == heading { inside = 1; next }
  inside && /^## / { inside = 0 }
  inside { print }
' "$work/changelog.md" | sed -e '/./,$!d' >"$work/notes.md"
if [[ ! -s "$work/notes.md" ]]; then
  echo "the CHANGELOG of $sha has no entry for $version" >&2
  exit 1
fi

gh release create "$tag" -R "$repo" --target "$sha" --title "GeppUI $version" \
  --notes-file "$work/notes.md" --prerelease
