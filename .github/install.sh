#!/usr/bin/env bash
# Installs a command-line tool from a .tar.gz file, if the file has the expected SHA-256 checksum.
# Usage: install.sh <address> <checksum>
set -euo pipefail

folder=$(mktemp --directory --tmpdir="$RUNNER_TEMP")
curl --fail --silent --show-error --location --retry 3 --output "$folder/tool.tar.gz" "$1"
echo "$2  $folder/tool.tar.gz" | sha256sum --check
tar --extract --gzip --file "$folder/tool.tar.gz" --directory "$folder"
find "$folder" -type f -perm -u+x -printf '%h\n' | sort --unique >> "$GITHUB_PATH"
