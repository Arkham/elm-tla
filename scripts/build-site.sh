#!/usr/bin/env bash
set -euo pipefail

source "$(cd "$(dirname "$0")" && pwd)/elm-env.sh"

node "$repo_root/scripts/prepare-site.mjs"
mkdir -p "$repo_root/site/dist"
(cd "$repo_root/site" && elm make src/Site.elm --optimize --output=dist/site.js)
cp "$repo_root/site/index.html" "$repo_root/site/styles.css" "$repo_root/site/dist/"
node "$repo_root/scripts/prerender-site.mjs"
