//! Locate external CLI tools on PATH or in a nearby npm `node_modules/.bin`.
use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Build a [`Command`] for `program`, searching `PATH` first and falling back to
/// `node_modules/.bin` above `near`, the current directory, or the `elm-tla` binary.
pub(super) fn command(program: &str, near: &Path) -> Command {
    let cwd = env::current_dir().ok();
    let exe = env::current_exe().ok();
    let path = env::var_os("PATH").unwrap_or_default();
    let dirs: Vec<PathBuf> = env::split_paths(&path)
        .chain(
            near.ancestors()
                .chain(cwd.iter().flat_map(|dir| dir.ancestors()))
                .chain(exe.iter().flat_map(|dir| dir.ancestors()))
                .map(|dir| dir.join("node_modules").join(".bin"))
                .filter(|bin| bin.is_dir()),
        )
        .collect();
    let resolved = resolve(program, &dirs);
    let mut cmd = Command::new(resolved);
    if let Ok(joined) = env::join_paths(&dirs) {
        cmd.env("PATH", joined);
    }
    cmd
}

/// Resolve `program` against `dirs` explicitly so Windows finds `.cmd` npm shims and
/// entries added to the child `PATH`.
fn resolve(program: &str, dirs: &[PathBuf]) -> OsString {
    let suffixes: &[&str] = if env::consts::OS == "windows" {
        &[".exe", ".cmd", ".bat", ""]
    } else {
        &[""]
    };
    for dir in dirs {
        for suffix in suffixes {
            let candidate = dir.join(format!("{program}{suffix}"));
            if candidate.is_file() {
                return candidate.into_os_string();
            }
        }
    }
    OsString::from(program)
}
