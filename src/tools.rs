//! Locate external CLI tools on PATH or in a nearby npm `node_modules/.bin`.
use std::env;
use std::path::Path;
use std::process::Command;

/// Build a [`Command`] for `program`, searching `PATH` first and falling back to
/// `node_modules/.bin` above `near` or the current directory.
pub(super) fn command(program: &str, near: &Path) -> Command {
    let cwd = env::current_dir().ok();
    let node_bins = near
        .ancestors()
        .chain(cwd.iter().flat_map(|dir| dir.ancestors()))
        .map(|dir| dir.join("node_modules").join(".bin"))
        .filter(|bin| bin.is_dir());
    let path = env::var_os("PATH").unwrap_or_default();
    let mut cmd = Command::new(program);
    // On Unix a PATH set on the Command is also the one searched for `program`.
    if let Ok(joined) = env::join_paths(env::split_paths(&path).chain(node_bins)) {
        cmd.env("PATH", joined);
    }
    cmd
}
