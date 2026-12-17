# elm-tla

**Check that your real Elm `update` function matches a TLA+ state machine—with zero boilerplate.**

`elm-tla` reads a standard [TLA+](https://github.com/tlaplus/tlaplus) model,
explores every reachable state with a [tlaplus](https://github.com/tlaplus/tlaplus)-compatible
model checker, and automatically generates and runs an `elm-test` suite against
your **actual** Elm `init` and `update` functions.

Your Elm code does not need any library imports, JSON encoders, or test hooks.
Just write normal Elm—custom types with payloads, records, `Bool`, `Int`,
`String`, `Maybe`, `Result`, `List`, tuples—and let `elm-tla` check every
reachable state against every possible message.

---

## Install

### npm (prebuilt binaries, no Rust required)

```sh
npm install --save-dev elm-tla
npx elm-tla check src/Main.elm Main.tla
```

The npm package ships prebuilt binaries for macOS, Linux, and Windows and
installs the TLA+ model checker (`everystate`) automatically. Your Elm project
only needs `elm` and `elm-test`.

### Cargo

```sh
cargo install elm-tla
```

Requires `everystate` and `elm-test` on `PATH` (or in your project's
`node_modules/.bin`).

---

## Quick Start (this repository)

To run the bundled examples (`lamp`, `mochi`, and the website), choose
**normal npm** or **Nix Flakes**.

### Option 1: npm + Rust

You need [Node.js 20+](https://nodejs.org/) and [Rust](https://rustup.rs/).

```sh
npm install
cargo run -- check examples/lamp/src/Lamp.elm examples/lamp/Lamp.tla
```

`npm install` installs `elm` (0.19.2), `elm-test`, and the TLA+ model checker
locally in `node_modules/`, and `elm-tla` finds them there automatically.

> **Fast TLA+ checking:** Under the hood, both the npm and Nix setups use
> [EveryState](https://github.com/mattzcarey/everystate)—a faster,
> TLC-compatible implementation of [tlaplus/tlaplus](https://github.com/tlaplus/tlaplus)
> that runs without a JVM. If you want faster TLA+ model checking in your own
> workflow, you can use EveryState directly too.

To run all examples and build the Mochi browser demo:

```sh
npm run check:examples
```

### Option 2: Nix Flakes

You only need [Nix](https://nixos.org/) with flakes enabled.

```sh
nix develop
cargo run -- check examples/lamp/src/Lamp.elm examples/lamp/Lamp.tla
```

Or run `elm-tla` directly without entering a shell:

```sh
nix run . -- check examples/lamp/src/Lamp.elm examples/lamp/Lamp.tla
```

To run all examples (offline, using the pinned Elm package cache):

```sh
nix develop --command bash examples/check.sh
```

---

## Short Tutorial: Why `elm-tla` Is Awesome

Most UI bugs in Elm aren't crashes—Elm's compiler already stops those. The bugs
that sneak into production are **state-machine bugs**:

- A late HTTP response arrives after the user already closed a modal or navigated away.
- A timer fires after an item was already dismissed and pops it back open.
- A button click in an unexpected state resets part of your `Model` that should have stayed put.

Unit tests only check the paths you *remembered* to write down. **`elm-tla`
checks every reachable state against every message—including the messages that
are supposed to do nothing.**

Let's see how it works in 2 minutes using the tiny **Lamp** example.

### Step 1: Write your rules in TLA+ (`examples/lamp/Lamp.tla`)

Even if you have never read TLA+ before, this whole spec is short and readable:

```tla
---- MODULE Lamp ----
\* A lamp that toggles between Dark and Lit.
VARIABLE state

Init ==
    state = "Dark"

\* Only enabled while the lamp is Dark.
SwitchOn ==
    /\ state = "Dark"
    /\ state' = "Lit"

\* Only enabled while the lamp is Lit.
SwitchOff ==
    /\ state = "Lit"
    /\ state' = "Dark"

Next ==
    SwitchOn \/ SwitchOff

TypeOK ==
    state \in {"Dark", "Lit"}
====
```

Read it in plain English:

- `Init`: the lamp starts `"Dark"`.
- `SwitchOn`: when `state` is `"Dark"`, the next state (`state'`) becomes `"Lit"`.
- `SwitchOff`: when `state` is `"Lit"`, the next state (`state'`) becomes `"Dark"`.
- `Next`: at any moment, either `SwitchOn` or `SwitchOff` can happen.
- `TypeOK`: `state` is always `"Dark"` or `"Lit"`.

Its config file (`examples/lamp/Lamp.cfg`) simply tells the model checker where
to start and what invariant to verify:

```tla
INIT Init
NEXT Next
INVARIANT TypeOK
```

### Step 2: Write completely ordinary Elm (`examples/lamp/src/Lamp.elm`)

```elm
module Lamp exposing (Model(..), Msg(..), init, update)

import Process
import Task


type Model
    = Dark
    | Lit


type Msg
    = SwitchOn
    | SwitchOff


init : Model
init =
    Dark


update : Msg -> Model -> ( Model, Cmd Msg )
update msg _ =
    case msg of
        SwitchOn ->
            ( Lit
            , Process.sleep 1000
                |> Task.perform (always SwitchOff)
            )

        SwitchOff ->
            ( Dark
            , Cmd.none
            )
```

Notice there are **no `elm-tla` imports**, no encoders, and no test glue.

### Step 3: Run `elm-tla check`

```sh
cargo run -- check examples/lamp/src/Lamp.elm examples/lamp/Lamp.tla
```

`elm-tla` model-checks `Lamp.tla` to find every reachable state and transition,
generates an exhaustive `elm-test` suite on the fly, and runs it:

```text
TEST RUN PASSED

Passed:   5
Failed:   0
```

Why **5** tests for a 2-state lamp?

1. `init` must equal `Dark`.
2. From `Dark`, `SwitchOn` → `Lit`.
3. From `Dark`, `SwitchOff` → **`Dark`** (not allowed in the spec, so Elm *must* ignore it!).
4. From `Lit`, `SwitchOn` → **`Lit`** (already lit, so Elm *must* keep it `Lit`!).
5. From `Lit`, `SwitchOff` → `Dark`.

### Step 4: Introduce a bug and watch `elm-tla` catch it

Now imagine a tiny mistake in `examples/lamp/src/Lamp.elm`—say `SwitchOff`
accidentally returns `Lit` instead of `Dark`:

```elm
        SwitchOff ->
            ( Lit, Cmd.none )
```

Run `elm-tla check` again:

```text
↓ Lamp against TLA+
↓ from Dark
✗ SwitchOff
    Lit
    ╷
    │ Expect.equal
    ╵
    Dark

↓ from Lit
✗ SwitchOff
    Lit
    ╷
    │ Expect.equal
    ╵
    Dark

TEST RUN FAILED
Passed:   3
Failed:   2
```

Notice it caught **both** failures:
- `SwitchOff` failed to turn off a `Lit` lamp, **and**
- `SwitchOff` accidentally turned on a `Dark` lamp—a case many hand-written unit
  tests never bother to check!

Now imagine that same exhaustive guarantee on a real state machine with 8, 30,
or 200 reachable states (like async requests, timers, retries, and dialogs). You
write one short, readable TLA+ spec, and `elm-tla` verifies **every reachable
state × every message** every time you change your Elm code.

---

## Meet Mochi (A Real Interactive Example)

`examples/mochi` is a tiny virtual pet written in Elm.

- Mochi starts as an `Egg` and hatches after 5 seconds.
- Clicking **Talk** fetches a quote from the [Elm quote service](https://elm-lang.org/examples/quotes) while Mochi's hunger clock keeps ticking.
- Clicking **Feed** restores Mochi's appetite—even while Mochi is still thinking.
- If Mochi starves and becomes `Gone`, a late HTTP reply **cannot** bring it back to life.

Instead of flattening everything into one giant enum, [`Pet.elm`](examples/mochi/src/Pet.elm)
uses idiomatic Elm algebraic data types:

```elm
type Hunger
    = Full
    | Peckish
    | Starving


type Speech
    = Quiet
    | Thinking


type Model
    = Egg
    | Alive Hunger Speech
    | Gone
```

[`Mochi.tla`](examples/mochi/Mochi.tla) models those exact 8 reachable states
independently, and `elm-tla` automatically checks `init` plus all **32**
`(state, message)` pairs (33 tests total). Browser timers and HTTP live outside
`Pet.elm`, in [`Game.elm`](examples/mochi/src/Game.elm) and
[`Mochi.elm`](examples/mochi/src/Mochi.elm).

Run the check and build the web page:

```sh
npm run check:examples        # with npm
# or:
nix develop --command bash examples/check.sh   # with Nix
```

Then open `examples/mochi/index.html` in your browser! (Only the live quote
request uses the network; offline, Mochi says *"I lost my thought."*)

---

## Using `elm-tla` on Your Own Elm Module

### 1. What your Elm module needs to expose

By default, `elm-tla` checks a standard Elm Architecture module exposing these
four things (along with any custom type constructors used inside `Model`):

```elm
module MyMachine exposing (Model(..), Msg(..), init, update)

type Model = ...          -- or: type alias Model = { ... }
type Msg = ...            -- nullary constructors matching TLA+ action names
init : Model
update : Msg -> Model -> ( Model, Cmd Msg )
```

`elm-tla` compares the returned `Model` (`Tuple.first`) against the spec and
does not execute the `Cmd`.

`elm-tla check` runs the generated suite with `elm-test`, so your `elm.json`
needs `elm-explorations/test` in its `test-dependencies` (`elm-test init` adds it).

If your module uses a pure transition function (`update : Msg -> Model -> Model`,
like `examples/mochi/src/Pet.elm` or `Browser.sandbox`), pass `--pure`:

```sh
cargo run -- check --pure examples/mochi/src/Pet.elm examples/mochi/Mochi.tla
```

### 2. Supported Elm `Model` types and how they map to TLA+

| Elm type | TLA+ value | Example |
|---|---|---|
| Nullary constructor (`Dark`, `Egg`) | `"Dark"` or `<<"Egg">>` | `state = "Dark"` |
| Constructor with args (`Alive Full Quiet`) | `<<"Alive", "Full", "Quiet">>` | `state = <<"Alive", "Full", "Quiet">>` |
| `Bool` | `TRUE` / `FALSE` | `thinking = FALSE` |
| `Int` (or `Float` with whole numbers) | Integer (`0`, `42`, `-1`) | `count = 3` |
| `String` | String (`"hello"`) | `query = "sol"` |
| `Maybe a` | `"Nothing"` / `<<"Nothing">>` / `<<"Just", x>>` | `<<"Just", "Full">>` |
| `Result e a` | `<<"Ok", x>>` / `<<"Err", e>>` | `<<"Err", "offline">>` |
| `List a` | Sequence `<<x, y>>` | `<<"a", "b">>` |
| Tuple `( a, b )` / Unit `()` | `<<x, y>>` / `<<>>` | `<<1, TRUE>>` |
| Record `{ a : A, b : B }` | `[a \|-> x, b \|-> y]` **or** `VARIABLES a, b` | See below! |

> **Tip for TLA+ sum types:** TLA+ (TLC) doesn't allow comparing a bare
> string `"Egg"` with a tuple `<<"Alive", "Full", "Quiet">>` in the same set.
> When a custom type mixes nullary constructors and constructors with arguments,
> wrap the nullary ones as 1-tuples (`<<"Egg">>`, `<<"Gone">>`). `elm-tla`
> accepts both `"Egg"` and `<<"Egg">>`.

> **Tip for `type alias Model = { ... }`:** If your `Model` is a record, you can
> write idiomatic multi-variable TLA+ (`VARIABLES hunger, thinking`) where each
> TLA+ variable name matches a record field name! `elm-tla` also resolves custom
> types and type aliases imported from other modules in your `elm.json`
> `source-directories`.

### 3. Rules for the TLA+ spec

- Name each action in `Next == ActionA \/ ActionB` after its Elm `Msg` constructor.
- Have a **single** initial state (`Init`) and **deterministic** transitions
  (one message from one state cannot lead to two different target states).
- Keep distinct TLA+ states distinct in Elm: `"Nothing"` and `<<"Nothing">>`
  both decode to `Nothing`, so a model that reaches both is rejected.
- Do not use `VIEW` or `SYMMETRY` in your `.cfg` file (they can merge states
  that Elm distinguishes), or `CONSTRAINT` / `ACTION_CONSTRAINT` (a pruned state
  loses its outgoing arrows, which would read as "every message is ignored here").
  Bound your model inside `Next` instead, for example with `count < 3 /\ ...`.
- Every reachable state is tested against **every** `Msg`. If the TLA+ model has
  no arrow for a message in a state, `elm-tla` asserts that `update` leaves the
  model unchanged.

### 4. Inspecting or saving the generated Elm tests

Use `suite` instead of `check` to print the generated `elm-test` module to
stdout:

```sh
cd examples/lamp
mkdir -p tests
cargo run --manifest-path ../../Cargo.toml -- suite src/Lamp.elm Lamp.tla > tests/ElmTlaTest.elm
npx elm-test tests/ElmTlaTest.elm   # or plain elm-test inside nix develop
```

`suite --pure` works the same way for pure `update : Msg -> Model -> Model` modules. Regenerate the file whenever your
TLA+ model or Elm types change.

---

## Learn More

- [Design notes](DESIGN.md) explain how the Elm parser, TLA+ graph reader, and
  test generator work, along with current limitations.
- Licensed under the [MIT License](LICENSE).
