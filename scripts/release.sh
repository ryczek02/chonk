#!/bin/sh
# Bump the version, update CHANGELOG.md, commit, tag and push.
# GitHub Actions then builds the files and publishes the release.
#
# Usage: scripts/release.sh 0.2.0
set -eu

V=${1:?"usage: scripts/release.sh <version>, for example 0.2.0"}
V=${V#v}
DATE=$(date +%Y-%m-%d)

echo "$V" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' || { echo "Version must look like 1.2.3"; exit 1; }
[ "$(git branch --show-current)" = master ] || { echo "Switch to the master branch first"; exit 1; }
[ -z "$(git status --porcelain)" ] || { echo "Commit or stash your changes first"; exit 1; }
if git rev-parse -q --verify "refs/tags/v$V" >/dev/null; then echo "Tag v$V already exists"; exit 1; fi
grep -q '^## Unreleased$' CHANGELOG.md || { echo "CHANGELOG.md needs a '## Unreleased' line"; exit 1; }

# First "version = ..." line in Cargo.toml is the package version.
perl -0pi -e "s/^version = \"[^\"]*\"/version = \"$V\"/m" Cargo.toml
cargo update --workspace --quiet

# Keep an empty "Unreleased" section and put the notes under the new version.
perl -pi -e "s/^## Unreleased\$/## Unreleased\n\n## $V - $DATE/" CHANGELOG.md

git add Cargo.toml Cargo.lock CHANGELOG.md
git commit -m "Release v$V"
git tag -a "v$V" -m "v$V"
git push origin master "v$V"

echo "Pushed v$V. The build is here: https://github.com/ryczek02/chonk/actions"
