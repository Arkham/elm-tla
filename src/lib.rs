//! Check a finite Elm transition function against its TLA+ specification.
mod config;
mod elm;
mod model;
mod suite;
mod tla;
mod tokens;
mod tools;
mod value;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use elm::{ElmProject, Module};
use model::TlaSpec;
use suite::Entry;

const USAGE: &str = "Usage: elm-tla check [--pure] <Module.elm> <Model.tla>\n       elm-tla suite [--pure] <Module.elm> <Model.tla>\ncheck runs the Elm tests. suite writes ElmTlaTest.elm to stdout.\nBy default, checks update : Msg -> Model -> ( Model, Cmd Msg ).\n--pure checks update : Msg -> Model -> Model.";

const VERSION: &str = concat!("elm-tla ", env!("CARGO_PKG_VERSION"));

#[derive(Debug)]
struct RunSpec {
    module_file: PathBuf,
    spec_file: PathBuf,
    entry: Entry,
}

#[derive(Debug)]
enum Action {
    Help,
    Version,
    Suite(RunSpec),
    Check(RunSpec),
}

impl Action {
    fn parse(args: &[String]) -> Result<Self, String> {
        if matches!(args, [help] if help == "--help" || help == "-h") {
            return Ok(Self::Help);
        }
        if matches!(args, [version] if version == "--version" || version == "-V") {
            return Ok(Self::Version);
        }
        let (cmd, file, model, entry) = match args {
            [cmd, file, model] if file != "--pure" => (cmd.as_str(), file, model, Entry::WithCmd),
            [cmd, flag, file, model] if flag == "--pure" => {
                (cmd.as_str(), file, model, Entry::Pure)
            }
            _ => return Err(USAGE.into()),
        };
        let spec = RunSpec {
            module_file: PathBuf::from(file),
            spec_file: PathBuf::from(model),
            entry,
        };
        match cmd {
            "suite" => Ok(Self::Suite(spec)),
            "check" => Ok(Self::Check(spec)),
            _ => Err(USAGE.into()),
        }
    }
}

/// Entry point for the `elm-tla` CLI.
pub fn run_cli() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    if let Err(error) = execute(&args) {
        eprintln!("elm-tla: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

/// Parse an Elm module and a pre-generated `everystate` DOT graph, returning the rendered test suite.
///
/// # Errors
///
/// Returns an error string if the Elm module, DOT graph, or state decoding fails.
pub fn render_from_dot(elm_source: &str, dot: &str) -> Result<String, String> {
    let app = Module::parse_source(elm_source)?;
    let table = model::Table::read(dot, &app)?;
    Ok(suite::render(&app, &table, "ElmTlaTest", Entry::WithCmd))
}

fn execute(args: &[String]) -> Result<(), String> {
    match Action::parse(args)? {
        Action::Help => {
            println!("{USAGE}");
            Ok(())
        }
        Action::Version => {
            println!("{VERSION}");
            Ok(())
        }
        Action::Suite(spec) => run_suite(&spec),
        Action::Check(spec) => run_check(&spec),
    }
}

fn run_suite(spec: &RunSpec) -> Result<(), String> {
    let source_dirs = ElmProject::discover(&spec.module_file)?
        .map(|(project, _)| project.source_dirs)
        .unwrap_or_default();
    let app = Module::load(&spec.module_file, &source_dirs)?;
    let tla = TlaSpec::parse(&spec.spec_file)?;
    let table = model::explore(&tla, &app)?;
    print!("{}", suite::render(&app, &table, "ElmTlaTest", spec.entry));
    Ok(())
}

fn run_check(spec: &RunSpec) -> Result<(), String> {
    let (project, canonical) = ElmProject::discover(&spec.module_file)?
        .ok_or("cannot find elm.json above the Elm module")?;
    let app = Module::load(&canonical, &project.source_dirs)?;
    project.verify_source(&app.name, &canonical)?;
    let tla = TlaSpec::parse(&spec.spec_file)?;
    let table = model::explore(&tla, &app)?;
    let tests = project.root.join("tests");
    let created = !tests.is_dir();
    fs::create_dir_all(&tests).map_err(|e| format!("{}: {e}", tests.display()))?;
    let result = run_elm_test(&project.root, &tests, |module| {
        suite::render(&app, &table, module, spec.entry)
    });
    let cleanup = if created {
        fs::remove_dir(&tests).map_err(|e| format!("{}: {e}", tests.display()))
    } else {
        Ok(())
    };
    result.and(cleanup)
}

fn run_elm_test(
    root: &Path,
    tests: &Path,
    render: impl FnOnce(&str) -> String,
) -> Result<(), String> {
    // A fresh module in tests/ can import application modules without changing elm.json.
    let dir = tempfile::Builder::new()
        .prefix("ElmTla")
        .tempdir_in(tests)
        .map_err(|e| format!("creating a test module: {e}"))?;
    let prefix = dir
        .path()
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("invalid test module name")?;
    let test = dir.path().join("Suite.elm");
    fs::write(&test, render(&format!("{prefix}.Suite")))
        .map_err(|e| format!("writing the test module: {e}"))?;
    let status = tools::command("elm-test", root)
        .current_dir(root)
        .arg(test)
        .status()
        .map_err(|e| {
            format!("cannot run elm-test (run `npm install` or enter `nix develop`): {e}")
        })?;
    if !status.success() {
        // elm-test's reproduce hint names the temporary module, which is gone by now.
        return Err(format!(
            "elm-test {status}; run `elm-tla suite` with the same arguments to keep the tests"
        ));
    }
    Ok(())
}
