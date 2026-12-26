#!/usr/bin/env bash
set -euo pipefail

repo="https://github.com/y-jar/jarwalls"
tag="${1:?usage: update-release <vX.Y.Z>}"
version="${tag#v}"

url="${repo}/releases/download/${tag}/jarwalls-${version}-x86_64.AppImage"

tmp="$(mktemp)"
trap 'rm -f "$tmp"' EXIT

echo "downloading ${url}"
curl -fL --retry 3 -o "$tmp" "$url"

hash="$(nix hash file --type sha256 --sri "$tmp")"

cat > nix/release.nix <<EOF
{ lib }:

{
  version = "${version}";
  url = "${url}";
  hash = "${hash}";
}
EOF

echo "wrote nix/release.nix"
echo "version: ${version}"
echo "hash: ${hash}"
echo "review the diff and commit it manually"
