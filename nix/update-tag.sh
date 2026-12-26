#!/usr/bin/env bash
# `nix run .#update -- tag <version|patch|minor|major>`
#
# Sets the app version in every file that carries it, so the git tag you push
# next matches what CI checks (the tag must equal the Cargo.toml version).
#
# It only edits files. It never commits, tags or pushes: at the end it prints
# the exact commands to run, in order.
#
# Files updated: Cargo.toml, Cargo.lock, Packager.toml, packaging/nfpm.yaml.
set -euo pipefail

version_re='^[0-9]+\.[0-9]+\.[0-9]+$'

usage() {
  cat <<'USAGE'
update tag: set the app version in every file that carries it

usage: update tag [options] <VERSION | patch | minor | major>

  VERSION        an exact version, digits and dots: 0.2.0 (a leading v is fine)
  patch          0.1.3 -> 0.1.4
  minor          0.1.3 -> 0.2.0
  major          0.1.3 -> 1.0.0
  -n, --dry-run  show what would change; do not edit any file
  -f, --force    allow a dirty working tree
  -h, --help     show this help

It checks first: you are on a clean `main`, the new version is higher than the
current one, and the tag does not already exist locally or on origin.
It only edits files, then prints the commands to commit, tag and push.
USAGE
}

die() {
  echo "update tag: $*" >&2
  exit 1
}

dry_run=0
force=0
target=""
while [ $# -gt 0 ]; do
  case "$1" in
    -h | --help)
      usage
      exit 0
      ;;
    -n | --dry-run) dry_run=1 ;;
    -f | --force) force=1 ;;
    -*) die "unknown option '$1' (try --help)" ;;
    *)
      [ -z "$target" ] || die "more than one version given"
      target="$1"
      ;;
  esac
  shift
done
[ -n "$target" ] || {
  usage >&2
  exit 1
}

[ -f Cargo.toml ] && [ -f Packager.toml ] && [ -d nix ] || die "run this from the jarwalls repository root"

current="$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)"
[[ "$current" =~ $version_re ]] || die "cannot read the current version from Cargo.toml (got '$current')"

IFS=. read -r cur_major cur_minor cur_patch <<<"$current"
case "$target" in
  patch) new="${cur_major}.${cur_minor}.$((cur_patch + 1))" ;;
  minor) new="${cur_major}.$((cur_minor + 1)).0" ;;
  major) new="$((cur_major + 1)).0.0" ;;
  *) new="${target#v}" ;;
esac
[[ "$new" =~ $version_re ]] || die "'$new' is not a version like 0.2.0 (digits and dots only)"

# true when $1 is strictly greater than $2 (both X.Y.Z)
version_gt() {
  [ "$1" != "$2" ] && [ "$(printf '%s\n%s\n' "$1" "$2" | sort -V | tail -n 1)" = "$1" ]
}
version_gt "$new" "$current" || die "new version $new must be higher than the current $current"

tag="v${new}"

# --- safety checks -----------------------------------------------------------
if git rev-parse --git-dir >/dev/null 2>&1; then
  branch="$(git rev-parse --abbrev-ref HEAD)"
  [ "$branch" = "main" ] || die "you are on '$branch'; releases are cut from main"
  if [ "$force" -eq 0 ] && [ -n "$(git status --porcelain)" ]; then
    die "the working tree has uncommitted changes; commit or stash them (or pass --force)"
  fi
  if git rev-parse -q --verify "refs/tags/${tag}" >/dev/null; then
    die "tag ${tag} already exists locally"
  fi
  if git remote get-url origin >/dev/null 2>&1; then
    if git ls-remote --exit-code --tags origin "refs/tags/${tag}" >/dev/null 2>&1; then
      die "tag ${tag} already exists on origin"
    fi
  fi
fi

echo "current version: ${current}"
echo "new version:     ${new}  (tag ${tag})"

if [ "$dry_run" -eq 1 ]; then
  echo "dry run: no files changed"
  exit 0
fi

# --- edit the files ----------------------------------------------------------
sed -i "0,/^version = \".*\"/s//version = \"${new}\"/" Cargo.toml
sed -i "s/^version = .*/version = \"${new}\"/" Packager.toml
sed -i "s/^version: .*/version: ${new}/" packaging/nfpm.yaml

# Cargo.lock: only this crate's own entry changes with a version bump, so edit
# that one line directly (no cargo, no network needed).
sed -i "/^name = \"jarwalls\"/{n;s/^version = .*/version = \"${new}\"/}" Cargo.lock

# --- verify what we just wrote -----------------------------------------------
check() {
  local file="$1" want="$2" got="$3"
  [ "$got" = "$want" ] || die "${file} says '${got}', expected '${want}' (nothing was committed; use git checkout to undo)"
}
check Cargo.toml "$new" "$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)"
check Packager.toml "$new" "$(grep -m1 '^version' Packager.toml | cut -d'"' -f2)"
check packaging/nfpm.yaml "$new" "$(grep -m1 '^version:' packaging/nfpm.yaml | awk '{print $2}')"
check Cargo.lock "$new" "$(grep -A1 '^name = "jarwalls"' Cargo.lock | grep '^version' | cut -d'"' -f2)"

echo
echo "updated: Cargo.toml, Cargo.lock, Packager.toml, packaging/nfpm.yaml"
echo
cat <<NEXT
Next steps, in order:

  1. Check:   nix develop --command bash -c 'cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test'
  2. Commit:  git commit -am "release: ${tag}"
  3. Push:    git push origin main
  4. Tag:     git tag ${tag} && git push origin ${tag}
  5. Wait for the Release workflow (github.com/y-jar/jarwalls/actions). It builds
     every platform and publishes the release by itself.
  6. Hash:    nix run .#update -- hash ${new}
  7. Commit and push the new hash: git commit -am "nix: release hash ${tag}" && git push origin main

Run 'nix run .#help' for the full guide.
NEXT
