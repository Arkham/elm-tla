#!/usr/bin/env bash
set -euo pipefail

source "$(cd "$(dirname "$0")/.." && pwd)/scripts/elm-env.sh"

check() (
  cd "$repo_root/$1"
  cargo run --quiet --locked --manifest-path "$repo_root/Cargo.toml" -- check "${@:4}" "src/$2.elm" "$3.tla"
)

check examples/lamp Lamp Lamp
check examples/mochi Pet Mochi --pure
check site SiteState Site --pure
(cd "$repo_root/examples/mochi" && elm-test tests/GameTest.elm tests/QuoteTest.elm && elm make src/Main.elm --optimize --output=mochi.js)
