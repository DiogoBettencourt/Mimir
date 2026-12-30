#!/usr/bin/env bash
# Builds the app with sample data instead of a server, for a website that only has files.
# Build map3d and the galaxy first. Usage: build.sh <folder of the website, such as /mimir>
set -euo pipefail

base=${1%/}
cd "$(dirname "$0")"
result=$PWD/dist

(cd .. && MIMIR_BASE=$base trunk build --release --locked --public-url "$base/" --dist "$result")

cp standin.js prototype.css view.html "$result/"
# What a browser kept from another version of the sample data is left alone.
version=$(sha256sum standin.js | cut -c 1-12)
# The stand-in has to be there before the app asks for anything.
extra="<meta name=\"robots\" content=\"noindex\"><link rel=\"stylesheet\" href=\"$base/prototype.css\"><script src=\"$base/standin.js?v=$version\"></script>"
sed --in-place \
  -e "s#<head>#<head>$extra#" \
  -e "s#href=\"/fonts/#href=\"$base/fonts/#" \
  -e "s#import('/#import('$base/#" \
  -e "s#pathname === '/'#pathname === '$base/'#" \
  "$result/index.html"
if grep --quiet "[\"']/\(\(fonts\|map3d\|galaxy\)/\|'\)" "$result/index.html"; then
  echo "index.html still leads out of $base" >&2
  exit 1
fi
# GitHub Pages shows this for every address without a file, so that links into the app work.
cp "$result/index.html" "$result/404.html"
