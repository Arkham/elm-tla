#!/usr/bin/env bash
# Shared Elm environment setup for examples/check.sh and scripts/build-site.sh.
repo_root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

if [ -d "$repo_root/node_modules/.bin" ]; then
  export PATH="$repo_root/node_modules/.bin:$PATH"
fi

if [ -n "${ELM_TLA_PACKAGE_CACHE:-}" ]; then
  # Elm writes compiled interfaces beside its package sources.
  export ELM_HOME
  ELM_HOME=$(mktemp -d)
  trap 'rm -rf "$ELM_HOME"' EXIT
  cp -R "$ELM_TLA_PACKAGE_CACHE/." "$ELM_HOME/"
  chmod -R u+w "$ELM_HOME"
fi
