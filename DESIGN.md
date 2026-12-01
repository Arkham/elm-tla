# How `elm-tla` works

The question is whether an Elm application can take a step that its TLA+
model forbids, or miss one the model requires. The checker uses the Elm
compiler for the application and a [tlaplus](https://github.com/tlaplus/tlaplus)-compatible
model checker for the specification. Neither evaluates the other side's code.

## From a TLA+ graph to Elm tests

Elm's `update` takes a message and a `Model` value. Because every reachable
state in a finite TLA+ specification can be reconstructed directly as a concrete
Elm expression, each test calls `update` directly at that state without first
replaying a path to it.

`elm-tla` reads the initial state and labelled transitions from the TLC-format
graph written by `-dump dot,actionlabels`. The checker rejects `VIEW` and
`SYMMETRY` in the `.cfg` file: a reduced graph can replace the actual target of
an Elm message with an equivalent representative state that Elm must distinguish.
It also rejects `CONSTRAINT` and `ACTION_CONSTRAINT`: a state outside the
constraint is still reached but never expanded, so its missing arrows would
wrongly demand that every message leave it unchanged.
The checker requires one initial state and rejects nondeterministic transitions
(two different targets for the same message at the same state), as well as two
TLA+ states that decode to the same Elm `Model`, since `update` could not tell
them apart.

Each TLA+ state is decoded against the Elm module's `Model` type:

- A single variable `state` maps directly to `Model` (strings like `"Dark"`,
  tuples like `<<"Alive", "Full", "Quiet">>`, records, booleans, integers, or
  sequences).
- Multiple TLA+ variables (such as `VARIABLES hunger, thinking`) map field-by-field
  to a record `type alias Model = { ... }`.
- Constructors of custom types map from `"Tag"` or `<<"Tag">>` (nullary) and
  `<<"Tag", arg1, ...>>` (with payloads). Built-in `Bool`, `Int`, `Float`,
  `String`, `()`, `Maybe`, `Result`, `List`, tuples, and records map recursively.

Each decoded state is emitted once as a top-level `stateN : App.Model` value, and
every test refers to it by name, so the generated module grows with states plus
transitions rather than repeating whole `Model` expressions in every test.

For every reachable state, the checker generates one Elm test per **Elm `Msg`**,
not per model arrow. If the TLA+ graph has no outgoing arrow for a message, the
expected result is the starting state. This catches an `update` that acts on a
disabled message or late async reply. A separate test checks `init`.

By default, the suite checks `update : Msg -> Model -> ( Model, Cmd Msg )`,
extracting the returned model with `Tuple.first` without executing the `Cmd`.
In `--pure` mode it checks `update : Msg -> Model -> Model` directly. Each failure names the
starting state and the message. The Elm compiler type-checks every generated
expression and the exhaustive `case msg of` helper.

`check` writes a temporary test module in the application's `tests/` directory
and runs it with `elm-test`, verifying that the module name resolves to the
exact file requested. The application imports nothing from `elm-tla` and can
use ordinary Elm code inside `update`.

## How much Elm does Rust parse?

Full grammars such as [tree-sitter-elm](https://docs.rs/tree-sitter-elm/) or
an Elm worker using [elm-syntax](https://package.elm-lang.org/packages/stil4m/elm-syntax/latest/)
provide far more detail than this check needs.

`elm-tla` reads only top-level `module`, `import`, `type`, and `type alias`
declarations in Rust. The tokenizer respects top-level layout, skips nested
comments, and keeps strings and GLSL shaders opaque. When `Model` references a
type imported from another module in `elm.json`'s `source-directories`, the
checker loads that module's type declarations too and emits the corresponding
`import` in the generated test suite.

`Msg` must still be a custom type with nullary constructors because
TLA+ action labels in `-dump dot,actionlabels` carry only action names, not
parameters. The Elm
compiler validates everything else—including exposing lists, expression types,
and exhaustiveness—when `elm-test` runs.

## Should the tool generate the model too?

For finite types it could evaluate a compiled `update` at each pair and emit a
TLA+ transition table. That would support an **independent invariant** or
reachability query, but it would not check conformance: a bug in `update` would
appear on both sides. `elm-tla` therefore checks your Elm code against a
separate specification.
