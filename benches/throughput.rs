//! Throughput benchmarks for `elm-tla`'s Elm parser, DOT reader, value decoder, and suite generator.
use std::fmt::Write;
use std::hint::black_box;
use std::time::{Duration, Instant};

const STRUCTURED_ELM: &str =
    "module Bench exposing (Loadable(..), Model, Msg(..), Phase(..), init, update)

type Phase = Idle | Running | Done
type Loadable a = Loading | Unavailable String | Loaded a
type alias Model =
    { id : Int
    , phase : Phase
    , items : Loadable (List String)
    , open : Bool
    }
type Msg = Step | Toggle | Load | Reset
";

/// TLC names DOT nodes by 64-bit state fingerprints, not by dense indices.
fn fingerprint(i: usize) -> i64 {
    let mut x = (i as u64).wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    i64::from_ne_bytes((x ^ (x >> 31)).to_ne_bytes())
}

fn generate_dot(num_states: usize) -> String {
    let mut dot = String::with_capacity(num_states * 260);
    dot.push_str(
        "strict digraph DiskGraph {\nnodesep=0.35;\nsubgraph cluster_graph {\ncolor=\"white\";\n",
    );
    let phases = ["Idle", "Running", "Done"];
    let actions = ["Step", "Toggle", "Load", "Reset"];
    for i in 0..num_states {
        let phase = phases[i % phases.len()];
        let open = if i % 2 == 0 { "TRUE" } else { "FALSE" };
        let items = match i % 3 {
            0 => r#"<<\"Loading\">>"#,
            1 => r#"<<\"Unavailable\", \"err\">>"#,
            _ => r#"<<\"Loaded\", <<\"a\", \"b\">>>>"#,
        };
        let suffix = if i == 0 { ",style = filled]" } else { "];" };
        let id = fingerprint(i);
        writeln!(
            dot,
            "{id} [label=\"/\\\\ id = {i}\\n/\\\\ phase = \\\"{phase}\\\"\\n/\\\\ items = {items}\\n/\\\\ open = {open}\"{suffix}"
        )
        .expect("invariant: writing a String cannot fail");
        for (a, action) in actions.iter().enumerate() {
            let to = fingerprint((i + a + 1) % num_states);
            writeln!(
                dot,
                "{id} -> {to} [label=\"{action}\",color=\"black\",fontcolor=\"black\"];"
            )
            .expect("invariant: writing a String cannot fail");
        }
    }
    dot.push_str("}\n}\n");
    dot
}

fn generate_large_elm(padding_fns: usize) -> String {
    let mut src = String::from(STRUCTURED_ELM);
    for i in 0..padding_fns {
        writeln!(
            src,
            "\nhelper{i} : Int -> Int\nhelper{i} x =\n    let\n        y = x + {i}\n    in\n    y * 2\n"
        )
        .expect("invariant: writing a String cannot fail");
    }
    src
}

fn bench(name: &str, iterations: u32, items: usize, mut f: impl FnMut() -> usize) {
    black_box(f());

    let mut best = Duration::MAX;
    let mut total = Duration::ZERO;
    let mut bytes = 0;
    for _ in 0..iterations {
        let start = Instant::now();
        bytes = black_box(f());
        let elapsed = start.elapsed();
        best = best.min(elapsed);
        total += elapsed;
    }
    let avg = total / iterations;
    let per_sec = if avg.as_secs_f64() > 0.0 {
        items as f64 / avg.as_secs_f64()
    } else {
        0.0
    };
    println!(
        "{name:<42} avg {:>7.2} ms  best {:>7.2} ms  ({:>10.0} states/s, {:>7.1} KB out)",
        avg.as_secs_f64() * 1000.0,
        best.as_secs_f64() * 1000.0,
        per_sec,
        bytes as f64 / 1024.0
    );
}

fn run_case(elm: &str, dot: &str) -> usize {
    match elm_tla::render_from_dot(elm, dot) {
        Ok(out) => out.len(),
        Err(err) => {
            eprintln!("benchmark failed: {err}");
            std::process::exit(1);
        }
    }
}

fn main() {
    let small_dot = generate_dot(100);
    let medium_dot = generate_dot(1_000);
    let large_dot = generate_dot(10_000);
    let large_elm = generate_large_elm(1_500);

    println!("elm-tla throughput benchmarks (release)");
    println!(
        "large Elm file size: {:.1} KB | 10k-state DOT size: {:.1} MB\n",
        large_elm.len() as f64 / 1024.0,
        large_dot.len() as f64 / (1024.0 * 1024.0),
    );

    bench("100 states / 400 edges (structured)", 50, 100, || {
        run_case(STRUCTURED_ELM, &small_dot)
    });
    bench("1,000 states / 4,000 edges (structured)", 20, 1_000, || {
        run_case(STRUCTURED_ELM, &medium_dot)
    });
    bench(
        "10,000 states / 40,000 edges (structured)",
        10,
        10_000,
        || run_case(STRUCTURED_ELM, &large_dot),
    );
    bench("125 KB Elm module + 1,000 states", 10, 1_000, || {
        run_case(&large_elm, &medium_dot)
    });
}
