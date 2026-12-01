# AGENTS.md

Guidelines for working on `elm-tla`.

## Core Philosophy

- **Parse, don't validate.** Convert raw inputs into narrow, proof-carrying types at the boundary (e.g. `ConcreteConfig`, `TlaSpec`, `Action`, `Quote.Excerpt`).
- **Make impossible states impossible.** Model domain invariants in types instead of booleans, sentinel strings, or flattened combinatorial enums (e.g. `Egg | Alive Hunger Speech | Gone`, not `FullThinking | PeckishThinking | ...`).
- **Use enums and exhaustive pattern matching** over wildcard catch-alls, stringly-typed flags, and equality hacks.
- **Simplify relentlessly.** Delete dead code, unused CSS, and duplicate modules while keeping every feature intact.
- **Comments explain why, not what.** Keep them terse, only write them when genuinely useful, and never leave comments about removed code.

## Setup & Open-Source Hygiene

- Keep **both** public setups working with Elm `0.19.2`: **Nix Flakes** (`flake.nix`) and **normal npm** (`package.json`).
- Keep `package-lock.json` resolved strictly against `https://registry.npmjs.org`.
- When adding Elm packages to `examples/` or `site/`, update `examples/elm-cache.nix` so offline Nix builds stay hermetic.
- Default CLI behavior checks standard Elm Architecture `update : Msg -> Model -> ( Model, Cmd Msg )`; `--pure` checks `update : Msg -> Model -> Model`.
- In user-facing docs and website copy, refer to **TLA+** (`tlaplus/tlaplus`); mention [EveryState](https://github.com/mattzcarey/everystate) only in the brief note about faster JVM-free checking.

## Rust (`src/`, `tests/`, `benches/`)

- **Zero warnings under strict Clippy**: `pedantic`, `unwrap_used`, `panic`, `wildcard_enum_match_arm`, `excessive_nesting`, `missing_docs`, and `unsafe_code = "forbid"` (`Cargo.toml`, `clippy.toml`).
- **Performance**: avoid per-state heap allocations in hot loops, favor flat/SoA arenas (`StateArena`, `StateParser`) and compact indices (`u32` / `NonZeroU32`), keep demand-driven Elm module loading, and verify hot-path changes with `cargo bench --locked`.
- Add unit or integration tests (`tests/suite.rs`) for every parser, type-decoding, or graph-handling edge case.

## Elm (`examples/`, `site/`)

- Use idiomatic ADTs, records, and exhaustive `case` expressions; avoid boolean blindness and `_` catch-alls on sum types.
- Use `Html.Lazy` (`lazy`, `lazy2`, `lazy5`) at section boundaries and pre-compute static highlighted code blocks so timers and animations never rebuild unchanged DOM.
- Share code instead of duplicating it (`site/elm.json` reuses `../examples/mochi/src` directly).

## Public Website & Accessibility (`site/`)

- The website is written in Elm (`site/src/Site.elm`) and **dogfoods `elm-tla`**: its interactive state machine (`site/src/SiteState.elm`) is verified against `site/Site.tla` on CI.
- **Readability**: keep copy clear for beginners, avoid walls of inline `<code>` pills in prose, keep code snippets narrow enough to avoid horizontal scrollbars, and use commit-pinned GitHub permalinks in case studies.
- **Accessibility**:
  - Prefer native HTML `<button>` elements over `tabindex` on SVG `<g>` elements so keyboard tabbing, `Enter`/`Space` activation, and `:focus-visible` rings work reliably in every browser; pair controls with accurate `role`, `aria-label`, `aria-pressed`, and WAI-ARIA tab attributes.
  - Respect `prefers-reduced-motion` for animations and auto-advancing timers.
  - Use `aria-live="polite"` for dynamic status updates (e.g. Mochi quotes).
- **Agent-readable**: the site must stay readable by agents and crawlers that don't run JavaScript; `scripts/prerender-site.mjs` bakes the initial view into `site/dist/index.html`, so keep it working when changing the site.
- **Freshness**: `scripts/prepare-site.mjs` generates `site/src/Snippets.elm` from `examples/` and `package.json` (never edit or commit it), and checks that `site/src/Site.elm` documents every built-in type in `src/value.rs`. Run `npm run build:site` once before compiling the site by hand.

## Verification Checklist

Run before pushing:

```sh
# With Nix Flakes
nix develop --command bash -c '
  cargo fmt --check &&
  cargo clippy --locked --all-targets -- -D warnings &&
  cargo test --locked &&
  bash examples/check.sh &&
  bash scripts/build-site.sh
'
nix build

# Or with npm + Rust
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
npm run check:examples
npm run build:site
```
