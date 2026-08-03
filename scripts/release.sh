#!/usr/bin/env bash
#
# scripts/release.sh — cut a BZML release consistently.
#
# Usage: ./scripts/release.sh X.Y.Z[-prerelease]
#
# Bumps Cargo.toml (and Cargo.lock, if cargo is available) to the given version, sanity-checks the
# working tree and CHANGELOG, commits, and creates an annotated git tag `vX.Y.Z`. It deliberately
# does NOT push — review the commit and tag, then `git push origin <branch> --follow-tags`.
#
# The tag it creates is exactly what release.yml validates against Cargo.toml, so following this
# script guarantees the CI version check passes.

set -euo pipefail

die() { echo "error: $*" >&2; exit 1; }

[ $# -eq 1 ] || die "usage: $0 X.Y.Z[-prerelease]"
VERSION="$1"
TAG="v${VERSION}"

# 1. Validate SemVer.
SEMVER_RE='^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?(\+[0-9A-Za-z.-]+)?$'
[[ "$VERSION" =~ $SEMVER_RE ]] || die "'$VERSION' is not valid SemVer (expected X.Y.Z)."

# 2. Must be run from the repo root (Cargo.toml present).
[ -f Cargo.toml ] || die "run this from the repository root (Cargo.toml not found)."

# 3. Clean working tree.
if [ -n "$(git status --porcelain)" ]; then
  die "working tree is dirty; commit or stash changes before releasing."
fi

# 4. Tag must not already exist.
if git rev-parse -q --verify "refs/tags/${TAG}" >/dev/null; then
  die "tag ${TAG} already exists."
fi

# 5. Warn if CHANGELOG has no section for this version.
if [ -f CHANGELOG.md ] && ! grep -q "## \[${VERSION}\]" CHANGELOG.md; then
  echo "warning: CHANGELOG.md has no '## [${VERSION}]' section — release notes will be auto-generated."
fi

# 6. Bump Cargo.toml version (first `version = "..."` line only).
CURRENT="$(grep -m1 '^version' Cargo.toml | sed -E 's/version *= *"([^"]+)".*/\1/')"
echo "Cargo.toml: ${CURRENT} -> ${VERSION}"
# Portable in-place edit (macOS/BSD and GNU sed).
if sed --version >/dev/null 2>&1; then
  sed -i -E "0,/^version = \"[^\"]+\"/s//version = \"${VERSION}\"/" Cargo.toml
else
  sed -i '' -E "1,/^version = \"[^\"]+\"/s//version = \"${VERSION}\"/" Cargo.toml
fi

# 7. Keep Cargo.lock in sync if cargo is present.
if command -v cargo >/dev/null 2>&1; then
  cargo update -p bzml --precise "${VERSION}" 2>/dev/null || cargo generate-lockfile || true
fi

# 8. Commit and tag.
git add Cargo.toml Cargo.lock CHANGELOG.md 2>/dev/null || git add Cargo.toml
git commit -m "chore(release): ${TAG}"
git tag -a "${TAG}" -m "BZML ${TAG}"

echo
echo "Created commit and tag ${TAG}."
echo "Review, then push with:  git push origin \"\$(git rev-parse --abbrev-ref HEAD)\" --follow-tags"
