//! Render an indexed transition table into a standalone `elm-test` module.
use std::fmt::Write;

use crate::elm::Module;
use crate::model::Table;
use crate::value::write_elm_escaped;

const INFALLIBLE: &str = "invariant: writing a String cannot fail";

#[derive(Clone, Copy, Debug)]
pub(super) enum Entry {
    WithCmd,
    Pure,
}

/// Each state is defined once as a top-level `stateN` value and every check refers to it
/// by name, so the module stays proportional to states plus transitions for `elm make`.
pub(super) fn render(app: &Module, table: &Table, name: &str, entry: Entry) -> String {
    let module = &app.name;
    let mut rank = vec![0; table.order.len()];
    for (pos, idx) in table.order.iter().enumerate() {
        rank[idx.index()] = pos;
    }
    let mut out = String::new();

    write!(
        out,
        "module {name} exposing (suite)\n\nimport {module} as App\n"
    )
    .expect(INFALLIBLE);
    for extra in &table.imports {
        writeln!(out, "import {extra}").expect(INFALLIBLE);
    }
    out.push_str(
        "import Expect
import Test exposing (Test, describe, test)

messageName : App.Msg -> String
messageName msg =
    case msg of
",
    );
    for msg in &app.messages {
        writeln!(out, "        App.{msg} ->\n            \"{msg}\"\n").expect(INFALLIBLE);
    }
    let call = match entry {
        Entry::Pure => "App.update msg from",
        Entry::WithCmd => {
            out.push_str(
                "\nreturnedModel : ( App.Model, Cmd App.Msg ) -> App.Model\nreturnedModel =\n    Tuple.first\n",
            );
            "returnedModel (App.update msg from)"
        }
    };
    let init = rank[table.initial.index()];
    write!(
        out,
        "\ncheck : App.Model -> App.Msg -> App.Model -> Test\ncheck from msg expected =\n    test (messageName msg) (\\() -> Expect.equal expected ({call}))\n\nsuite : Test\nsuite =\n    describe \"{module} against TLA+\"\n        [ test \"init\" (\\() -> Expect.equal state{init} App.init)\n"
    )
    .expect(INFALLIBLE);

    for (from, &from_idx) in table.order.iter().enumerate() {
        out.push_str("        , describe \"from ");
        write_elm_escaped(table.arena.label(from_idx), &mut out);
        out.push_str("\"\n");
        for (msg_idx, msg) in app.messages.iter().enumerate() {
            let open = if msg_idx == 0 { '[' } else { ',' };
            let to = rank[table.target(from_idx, msg_idx).index()];
            writeln!(
                out,
                "            {open} check state{from} App.{msg} state{to}"
            )
            .expect(INFALLIBLE);
        }
        out.push_str("            ]\n");
    }
    out.push_str("        ]\n");

    for (pos, &idx) in table.order.iter().enumerate() {
        let expr = table.arena.expr(idx);
        write!(
            out,
            "\n\nstate{pos} : App.Model\nstate{pos} =\n    {expr}\n"
        )
        .expect(INFALLIBLE);
    }
    out
}
