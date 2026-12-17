#!/usr/bin/env node
// Launcher: runs the prebuilt native binary shipped in ../native/<platform>-<arch>/.
import { spawn } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const exe = process.platform === "win32" ? "elm-tla.exe" : "elm-tla";
const binDir = path.dirname(fileURLToPath(import.meta.url));

function nativeBinary() {
  if (process.env.ELM_TLA_BINARY) return process.env.ELM_TLA_BINARY;
  const file = path.join(binDir, "..", "native", `${process.platform}-${process.arch}`, exe);
  if (!fs.existsSync(file)) return null;
  try {
    fs.accessSync(file, fs.constants.X_OK);
  } catch {
    try {
      fs.chmodSync(file, 0o755);
    } catch {}
  }
  return file;
}

const bin = nativeBinary();
if (!bin) {
  console.error(
    `elm-tla: no prebuilt binary for ${process.platform}-${process.arch}. Install from source with: cargo install elm-tla`,
  );
  process.exit(1);
}

const child = spawn(bin, process.argv.slice(2), { stdio: "inherit" });
const signals = ["SIGINT", "SIGTERM", "SIGHUP"];
for (const sig of signals) process.on(sig, () => child.kill(sig));
child.on("error", (err) => {
  console.error(`elm-tla: cannot run ${bin}: ${err.message}`);
  process.exit(1);
});
child.on("exit", (code, signal) => {
  if (!signal) process.exit(code ?? 1);
  for (const sig of signals) process.removeAllListeners(sig);
  process.kill(process.pid, signal);
});
