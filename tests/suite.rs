//! Exercise the CLI against a real TLA+ model.
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn elm_tla(args: &[&dyn AsRef<std::ffi::OsStr>]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_elm-tla"))
        .args(args)
        .output()
        .expect("the elm-tla binary runs")
}

fn suite(args: &[&dyn AsRef<std::ffi::OsStr>]) -> String {
    let out = elm_tla(args);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).expect("suites are UTF-8")
}

fn failure(args: &[&dyn AsRef<std::ffi::OsStr>]) -> String {
    let out = elm_tla(args);
    assert!(
        !out.status.success(),
        "unexpectedly passed: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert_eq!(out.stdout.as_slice(), b"");
    String::from_utf8(out.stderr).expect("errors are UTF-8")
}

/// The `stateN` name the suite defines for the Elm expression `expr`.
fn state<'a>(suite: &'a str, expr: &str) -> &'a str {
    let needle = format!(" =\n    {expr}\n");
    assert!(suite.contains(&needle), "no state {expr}: {suite}");
    let def = suite.find(&needle).expect("checked above");
    let start = suite[..def].rfind('\n').map_or(0, |i| i + 1);
    &suite[start..def]
}

/// A throwaway Elm project with the Lamp `elm.json` and the given `src/` files.
fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
    let temp = tempfile::tempdir().expect("a temporary directory");
    let root = temp.path();
    fs::create_dir(root.join("src")).expect("creating src/");
    fs::copy("examples/lamp/elm.json", root.join("elm.json")).expect("copying elm.json");
    for (path, text) in files {
        fs::write(root.join(path), text).expect("writing an Elm module");
    }
    temp
}

fn write_spec(root: &Path, name: &str, tla: &str) -> std::path::PathBuf {
    let spec = root.join(format!("{name}.tla"));
    fs::write(&spec, tla).expect("writing the spec");
    fs::write(spec.with_extension("cfg"), "INIT Init\nNEXT Next\n").expect("writing the cfg");
    spec
}

#[test]
fn checks_init_and_every_reachable_input_through_the_returned_model() {
    let suite = suite(&[
        &"suite",
        &"examples/lamp/src/Lamp.elm",
        &"examples/lamp/Lamp.tla",
    ]);
    let dark = state(&suite, "App.Dark");
    let lit = state(&suite, "App.Lit");
    for case in [
        format!("Expect.equal {dark} App.init"),
        format!("check {dark} App.SwitchOn {lit}"),
        format!("check {dark} App.SwitchOff {dark}"),
        format!("check {lit} App.SwitchOn {lit}"),
        format!("check {lit} App.SwitchOff {dark}"),
        "returnedModel (App.update msg from)".to_owned(),
    ] {
        assert!(suite.contains(&case), "missing {case}: {suite}");
    }
}

#[test]
fn generates_an_exhaustive_message_pattern_and_a_pure_update_check() {
    let suite = suite(&[
        &"suite",
        &"--pure",
        &"examples/mochi/src/Pet.elm",
        &"examples/mochi/Mochi.tla",
    ]);
    assert!(suite.starts_with("module ElmTlaTest exposing (suite)"));
    assert!(suite.contains("Expect.equal expected (App.update msg from)"));
    assert!(!suite.contains("returnedModel"));
    assert!(suite.contains("case msg of"));
    for msg in ["Tick", "Reply", "Talk", "Feed"] {
        assert!(suite.contains(&format!("App.{msg} ->")));
    }
    // The README and the website both quote 33 tests: 8 states times 4 messages, plus init.
    assert_eq!(suite.matches("check state").count(), 32);
    let full = state(&suite, "App.Alive App.Full App.Quiet");
    let peckish = state(&suite, "App.Alive App.Peckish App.Quiet");
    assert!(suite.contains(&format!("check {full} App.Tick {peckish}")));
}

#[test]
fn supports_record_models_with_multiple_tla_variables_and_imported_types() {
    let temp = project(&[
        (
            "src/Loadable.elm",
            "module Loadable exposing (Loadable(..))\n\ntype Loadable a = Loading | Loaded a\n",
        ),
        (
            "src/Search.elm",
            r#"module Search exposing (Model, Msg(..), init, update)

import Loadable exposing (Loadable(..))

type alias Model =
    { status : Loadable (List String)
    , open : Bool
    }

type Msg
    = Finish
    | Toggle

init : Model
init =
    { status = Loading, open = False }

update : Msg -> Model -> Model
update msg model =
    case msg of
        Finish ->
            { model | status = Loaded [ "ok" ] }

        Toggle ->
            { model | open = not model.open }
"#,
        ),
    ]);
    let root = temp.path();
    let spec = write_spec(
        root,
        "Search",
        r#"---- MODULE Search ----
VARIABLES status, open
Init == status = <<"Loading">> /\ open = FALSE
Finish == status' = <<"Loaded", <<"ok">>>> /\ UNCHANGED open
Toggle == open' = ~open /\ UNCHANGED status
Next == Finish \/ Toggle
====
"#,
    );
    let suite = suite(&[&"suite", &root.join("src/Search.elm"), &spec]);
    assert!(suite.contains("import Loadable\n"), "{suite}");
    let loading = state(&suite, "{ status = Loadable.Loading, open = False }");
    let loaded = state(
        &suite,
        r#"{ status = Loadable.Loaded [ "ok" ], open = False }"#,
    );
    assert!(suite.contains(&format!("Expect.equal {loading} App.init")));
    assert!(suite.contains(&format!("check {loading} App.Finish {loaded}")));
}

#[test]
fn resolves_aliased_imported_record_model_without_loading_unused_imports() {
    let temp = project(&[
        (
            "src/Inner.elm",
            "module Inner exposing (Model)\n\ntype alias Model = { count : Int, active : Bool }\n",
        ),
        // Unreferenced by Model, so its unterminated comment must not matter.
        ("src/Unused.elm", "module Unused exposing (..)\n{- broken"),
        (
            "src/Wrapper.elm",
            r"module Wrapper exposing (Model, Msg(..), init, update)

import Inner
import Unused

type alias Model = Inner.Model

type Msg = Bump

init : Model
init = { count = 0, active = False }

update : Msg -> Model -> Model
update Bump m = { m | count = m.count + 1, active = True }
",
        ),
    ]);
    let root = temp.path();
    let spec = write_spec(
        root,
        "Wrapper",
        r"---- MODULE Wrapper ----
VARIABLES count, active
Init == count = 0 /\ active = FALSE
Bump == count = 0 /\ count' = 1 /\ active' = TRUE
Next == Bump
====
",
    );
    let suite = suite(&[&"suite", &"--pure", &root.join("src/Wrapper.elm"), &spec]);
    let before = state(&suite, "{ count = 0, active = False }");
    let after = state(&suite, "{ count = 1, active = True }");
    assert!(suite.contains(&format!("Expect.equal {before} App.init")));
    assert!(suite.contains(&format!("check {before} App.Bump {after}")));
}

#[test]
fn resolves_a_type_through_any_import_sharing_its_alias() {
    let temp = project(&[
        (
            "src/A.elm",
            "module A exposing (Foo(..))\n\ntype Foo = Foo\n",
        ),
        // A dependency's own Msg is not checked, so the parser may not understand it.
        (
            "src/B.elm",
            "module B exposing (Bar(..))\n\ntype Bar = Bar\n\ntype Msg = Broken |\n",
        ),
        (
            "src/M.elm",
            "module M exposing (Model, Msg(..), init, update)

import A as X
import B as X

type alias Model = { b : X.Bar }

type Msg = Go

init : Model
init = { b = X.Bar }

update : Msg -> Model -> Model
update _ m = m
",
        ),
    ]);
    let root = temp.path();
    let spec = write_spec(
        root,
        "M",
        "---- MODULE M ----\nVARIABLE b\nInit == b = \"Bar\"\nGo == UNCHANGED b\nNext == Go\n====\n",
    );
    let suite = suite(&[&"suite", &"--pure", &root.join("src/M.elm"), &spec]);
    assert!(suite.contains("import B\n"), "{suite}");
    let only = state(&suite, "{ b = B.Bar }");
    assert!(suite.contains(&format!("check {only} App.Go {only}")));
}

#[test]
fn reports_why_a_needed_module_cannot_be_read() {
    let temp = project(&[
        (
            "src/Broken.elm",
            "module Broken exposing (T(..))\n{- unterminated\ntype T = T\n",
        ),
        (
            "src/M.elm",
            "module M exposing (Model, Msg(..), init, update)\n\nimport Broken\n\ntype alias Model = { t : Broken.T }\n\ntype Msg = Go\n",
        ),
    ]);
    let root = temp.path();
    let spec = write_spec(
        root,
        "M",
        "---- MODULE M ----\nVARIABLE t\nInit == t = \"T\"\nGo == UNCHANGED t\nNext == Go\n====\n",
    );
    let error = failure(&[&"suite", &"--pure", &root.join("src/M.elm"), &spec]);
    assert!(
        error.contains("Broken.elm: unterminated Elm comment"),
        "{error}"
    );
}

#[test]
fn cannot_check_a_different_copy_of_the_module() {
    let lamp = include_str!("../examples/lamp/src/Lamp.elm");
    let temp = project(&[("src/Lamp.elm", lamp)]);
    let root = temp.path();
    fs::create_dir(root.join("backup")).unwrap();
    fs::write(root.join("backup/Lamp.elm"), lamp).unwrap();
    let error = failure(&[
        &"check",
        &root.join("backup/Lamp.elm"),
        &"examples/lamp/Lamp.tla",
    ]);
    assert!(
        error.contains("is not the project source for Lamp"),
        "{error}"
    );
}

#[test]
fn rejects_configurations_that_merge_states_or_drop_transitions() {
    let temp = tempfile::tempdir().unwrap();
    let spec = temp.path().join("Lamp.tla");
    fs::write(
        &spec,
        include_str!("../examples/lamp/Lamp.tla").replace("====", "AllStates == TRUE\n===="),
    )
    .unwrap();
    for (setting, effect) in [
        ("VIEW", "can merge states"),
        ("SYMMETRY", "can merge states"),
        ("CONSTRAINT", "can drop transitions"),
        ("ACTION_CONSTRAINT", "can drop transitions"),
    ] {
        fs::write(
            spec.with_extension("cfg"),
            format!("INIT Init NEXT Next (* reduction *){setting}\nAllStates"),
        )
        .unwrap();
        let error = failure(&[&"suite", &"examples/lamp/src/Lamp.elm", &spec]);
        assert!(error.contains(&format!("{setting} {effect}")), "{error}");
    }
}

#[test]
fn prints_version() {
    let expected = format!("elm-tla {}\n", env!("CARGO_PKG_VERSION"));
    for flag in ["--version", "-V"] {
        let out = elm_tla(&[&flag]);
        assert!(out.status.success());
        assert_eq!(String::from_utf8(out.stdout).unwrap(), expected);
    }
}
