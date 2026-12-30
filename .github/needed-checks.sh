#!/usr/bin/env bash
# Reads the paths of changed files, one on each line, and prints which jobs of the Checks workflow
# they need, such as `server=true`. A file that no rule knows needs all of them.
# Usage: git diff --name-only --no-renames main | .github/needed-checks.sh
set -euo pipefail

jobs=(rust map server web dependencies)
declare -A needed

while IFS= read -r file; do
  # The first rule that fits counts. In these patterns, * also matches folders in between.
  case "$file" in
    # The job for workflows and links always runs, and nothing else reads these.
    *.md | LICENSE) needs=() ;;

    # Settings for a single job. Every Cargo.toml counts for all jobs, through the last rule.
    deny.toml) needs=(dependencies) ;;
    api/package.json | api/package-lock.json | api/wrangler.toml) needs=(server) ;;
    web/Trunk.toml) needs=(web) ;;

    # Tests that only one job runs.
    api/test/* | api/debug.mjs) needs=(server) ;;
    map3d/browser-test/*) needs=(map) ;;
    web/browser-test/* | web/prototype/*) needs=(web) ;;
    shared/tests/*) needs=(rust) ;;

    # The tests of `shared` build a database with the migrations.
    api/src/* | api/build.rs | api/migrations/*) needs=(rust server) ;;
    # The web app contains the map, but not the page that shows the map on its own.
    map3d/index.html) needs=(map) ;;
    map3d/load.js) needs=(map web) ;;
    map3d/src/* | map3d/sample.json) needs=(rust map web) ;;
    # The web app and the server ask the galaxy where systems are.
    galaxy/src/* | galaxy/settings/* | galaxy/*.js) needs=(rust map server web) ;;
    galaxy/examples/*) needs=(rust) ;;
    galaxy/index.html) needs=(map) ;;
    web/src/*) needs=(rust web) ;;
    web/index.html | web/style.css | web/fonts/* | web/pictures/*) needs=(web) ;;
    # The server, the map and the web app all contain `shared`.
    shared/src/*) needs=(rust map server web) ;;

    # Workflows, Cargo.lock, the Rust version, and anything new.
    *) needs=("${jobs[@]}") ;;
  esac
  echo "$file: ${needs[*]:-no builds}" >&2
  for job in "${needs[@]}"; do
    needed[$job]=true
  done
done

for job in "${jobs[@]}"; do
  echo "$job=${needed[$job]:-false}"
done
