#!/usr/bin/env bash
# `nix run .#update -- hash [version]`
#
# Refresh nix/release.nix from a published GitHub release, so the
# `jarwalls-bin` package has a matching hash for remote users of the flake.
# It downloads the release AppImage, hashes it and rewrites that one file.
#
# It never commits, pushes or opens a pull request: review the diff, then
# commit and push yourself.
set -euo pipefail

repo="y-jar/jarwalls"
release_file="nix/release.nix"
version_re='^[0-9]+\.[0-9]+\.[0-9]+$'

usage() {
  cat <<'USAGE'
update hash: refresh nix/release.nix from a published jarwalls release

usage: update hash [options] [VERSION]

  VERSION        0.1.5 or v0.1.5 (default: the latest published release)
  -v, --version  same as VERSION, as an option
  -n, --dry-run  print what would be written; do not change any file
  -h, --help     show this help

Run it AFTER the Release workflow has published the release: the AppImage must
be publicly downloadable. Then review `git diff` and commit and push
nix/release.nix.
USAGE
}

die() {
  echo "update hash: $*" >&2
  exit 1
}

version=""
dry_run=0
while [ $# -gt 0 ]; do
  case "$1" in
    -h | --help)
      usage
      exit 0
      ;;
    -n | --dry-run) dry_run=1 ;;
    -v | --version)
      [ $# -ge 2 ] || die "$1 needs a version, e.g. $1 0.1.5"
      version="$2"
      shift
      ;;
    -*) die "unknown option '$1' (try --help)" ;;
    *)
      [ -z "$version" ] || die "more than one version given"
      version="$1"
      ;;
  esac
  shift
done

[ -f flake.nix ] && [ -d nix ] || die "run this from the jarwalls repository root"

latest_version() {
  local tag
  tag="$(curl -fsSL "https://api.github.com/repos/${repo}/releases/latest" 2>/dev/null |
    sed -n 's/.*"tag_name": *"v\([^"]*\)".*/\1/p' | head -n 1)" || true
  [ -n "$tag" ] || die "no published release found for ${repo} (a draft does not count)"
  echo "$tag"
}

[ -n "$version" ] || version="$(latest_version)"
version="${version#v}"
[[ "$version" =~ $version_re ]] || die "'$version' is not a version like 0.1.5 (digits and dots only)"

tag="v${version}"
url="https://github.com/${repo}/releases/download/${tag}/jarwalls-${version}-x86_64.AppImage"

tmp="$(mktemp)"
trap 'rm -f "$tmp"' EXIT

echo "downloading ${url}"
curl -fsSL --retry 3 -o "$tmp" "$url" 2>/dev/null ||
  die "download failed: is ${tag} published, with jarwalls-${version}-x86_64.AppImage attached? (check the Release workflow)"

hash="$(nix hash file --type sha256 --sri "$tmp")"

new_contents="$(
  cat <<NIX
{ lib }:

{
  version = "${version}";
  url = "${url}";
  hash = "${hash}";
}
NIX
)"

echo "version: ${version}"
echo "hash:    ${hash}"

if [ "$dry_run" -eq 1 ]; then
  echo "dry run: ${release_file} not changed"
  exit 0
fi

printf '%s\n' "$new_contents" >"$release_file"
echo "wrote ${release_file}"

if git rev-parse --git-dir >/dev/null 2>&1 && ! git diff --quiet -- "$release_file"; then
  git --no-pager diff -- "$release_file"
else
  echo "no change: ${release_file} was already up to date"
fi

echo
echo "Next: git commit -am \"nix: release hash ${tag}\" && git push origin main"
