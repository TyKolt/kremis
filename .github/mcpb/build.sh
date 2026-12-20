#!/usr/bin/env bash
# Builds kremis.mcpb from the four release archives.
#
# One bundle serves every platform: MCPB picks the command by operating system
# (platform_overrides), not by architecture, so macOS gets a universal binary.
# kremis sits next to kremis-mcp in each directory because the bridge starts
# the server from the binary beside it.
#
# `mcpb pack` stores Unix permissions only when it runs on Unix, and forces the
# execute bit only on the entry point: run this on Linux or macOS.
#
# Usage: .github/mcpb/build.sh <archive dir> <version, no leading v> <output>
# Run from the repository root.
set -euo pipefail

src=$1
version=$2
out=$3

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

for target in x86_64-unknown-linux-gnu x86_64-apple-darwin aarch64-apple-darwin; do
  mkdir -p "$work/$target"
  tar xzf "$src/kremis-v$version-$target.tar.gz" -C "$work/$target"
done
mkdir -p "$work/x86_64-pc-windows-msvc"
unzip -q "$src/kremis-v$version-x86_64-pc-windows-msvc.zip" -d "$work/x86_64-pc-windows-msvc"

bundle="$work/bundle"
mkdir -p "$bundle/server/linux" "$bundle/server/darwin" "$bundle/server/win32"
for bin in kremis kremis-mcp; do
  cp "$work/x86_64-unknown-linux-gnu/$bin" "$bundle/server/linux/$bin"
  lipo -create -output "$bundle/server/darwin/$bin" \
    "$work/x86_64-apple-darwin/$bin" "$work/aarch64-apple-darwin/$bin"
  cp "$work/x86_64-pc-windows-msvc/$bin.exe" "$bundle/server/win32/$bin.exe"
done
chmod 755 "$bundle"/server/linux/* "$bundle"/server/darwin/*
cp LICENSE "$bundle/LICENSE"

jq --arg v "$version" '.version = $v' .github/mcpb/manifest.json > "$bundle/manifest.json"

npx --yes @anthropic-ai/mcpb@2.1.2 pack "$bundle" "$out"
