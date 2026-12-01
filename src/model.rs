//! Read `everystate`'s labelled transitions into a dense, indexed transition table.
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::config::ConcreteConfig;
use crate::elm::Module;
use crate::tla::StateParser;
use crate::tools;
use crate::value::{StateArena, StateIdx, decode_state_into};

/// A validated `.tla` specification path paired with its `.cfg` sibling.
#[derive(Debug)]
pub(super) struct TlaSpec {
    tla: PathBuf,
    cfg: PathBuf,
}

impl TlaSpec {
    pub(super) fn parse(path: &Path) -> Result<Self, String> {
        if path.extension().is_none_or(|s| s != "tla") {
            return Err("expected a .tla file".into());
        }
        let tla = path
            .canonicalize()
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let cfg = tla.with_extension("cfg");
        Ok(Self { tla, cfg })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct NodeId(i64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MsgIdx(usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NodeKind {
    Initial,
    Reachable,
}

enum DotRow<'a> {
    RankHint,
    Edge {
        from: NodeId,
        action: &'a str,
        to: NodeId,
    },
    Node {
        id: NodeId,
        kind: NodeKind,
        raw_label: &'a str,
    },
}

/// DOT node ids (TLC state fingerprints) sorted for binary search.
struct NodeIndex(Vec<(NodeId, StateIdx)>);

impl NodeIndex {
    fn build(mut entries: Vec<(NodeId, StateIdx)>) -> Result<Self, String> {
        entries.sort_unstable_by_key(|&(id, _)| id);
        if let Some(pair) = entries.windows(2).find(|pair| pair[0].0 == pair[1].0) {
            return Err(format!("duplicate model node id {}", pair[0].0.0));
        }
        Ok(Self(entries))
    }

    fn get(&self, id: NodeId) -> Result<StateIdx, String> {
        self.0
            .binary_search_by_key(&id, |&(node, _)| node)
            .ok()
            .map(|pos| self.0[pos].1)
            .ok_or_else(|| format!("model arrow names missing state {}", id.0))
    }
}

/// Dense, indexed transition table: all state strings live in one contiguous [`StateArena`]
/// and every `(state, msg)` transition is an O(1) flat array lookup.
#[derive(Debug)]
pub(super) struct Table {
    pub(super) initial: StateIdx,
    pub(super) arena: StateArena,
    pub(super) order: Vec<StateIdx>,
    msg_count: usize,
    transitions: Vec<Option<StateIdx>>,
    pub(super) imports: BTreeSet<String>,
}

impl Table {
    pub(super) fn target(&self, from: StateIdx, msg: usize) -> StateIdx {
        self.transitions[from.index() * self.msg_count + msg].unwrap_or(from)
    }

    pub(super) fn read(dot: &str, app: &Module) -> Result<Self, String> {
        let lines = dot
            .trim_end()
            .strip_prefix(HEADER)
            .and_then(|s| s.strip_suffix("}\n}"))
            .ok_or("expected a complete everystate labelled graph")?;

        let mut initial = None;
        let mut arena = StateArena::default();
        let mut node_entries = Vec::new();
        let mut edges = Vec::new();
        let mut imports = BTreeSet::new();
        let mut parser = StateParser::default();

        for line in lines.lines() {
            match parse_dot_row(line)? {
                DotRow::RankHint => {}
                DotRow::Edge { from, action, to } => {
                    let msg = resolve_msg(&app.messages, action)?;
                    edges.push((from, msg, to));
                }
                DotRow::Node {
                    id,
                    kind,
                    raw_label,
                } => {
                    parser.parse_dot_label(raw_label)?;
                    let idx = decode_state_into(&parser, app, &mut arena, &mut imports)?;
                    if kind == NodeKind::Initial && initial.replace(idx).is_some() {
                        return Err("expected exactly one initial state".into());
                    }
                    node_entries.push((id, idx));
                }
            }
        }

        let initial = initial.ok_or("the model has no initial state")?;
        let index = NodeIndex::build(node_entries)?;
        let order = sort_and_verify_unique(&arena, &index.0)?;
        let msg_count = app.messages.len();
        let transitions = build_transitions(&arena, &index, &edges, &app.messages)?;

        Ok(Self {
            initial,
            arena,
            order,
            msg_count,
            transitions,
            imports,
        })
    }
}

pub(super) fn explore(spec: &TlaSpec, app: &Module) -> Result<Table, String> {
    let config = ConcreteConfig::load(&spec.cfg)?;
    let temp = tempfile::tempdir().map_err(|e| format!("temporary directory: {e}"))?;
    // Check the exact screened configuration, even if the source file changes.
    let checked = temp.path().join("concrete.cfg");
    fs::write(&checked, config.as_str())
        .map_err(|e| format!("writing the model configuration: {e}"))?;
    let dot = temp.path().join("model.dot");
    let run = tools::command("everystate", &spec.tla)
        .args(["-workers", "auto", "-deadlock", "-dump", "dot,actionlabels"])
        .arg(&dot)
        .arg("-config")
        .arg(&checked)
        .arg(&spec.tla)
        .output()
        .map_err(|e| {
            format!("cannot run everystate (run `npm install` or enter `nix develop`): {e}")
        })?;
    if !run.status.success() {
        return Err(format!(
            "everystate {}:\n{}{}",
            run.status,
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        ));
    }
    let graph =
        fs::read_to_string(dot).map_err(|e| format!("reading the everystate graph: {e}"))?;
    Table::read(&graph, app)
}

const HEADER: &str =
    "strict digraph DiskGraph {\nnodesep=0.35;\nsubgraph cluster_graph {\ncolor=\"white\";\n";

fn parse_dot_row(line: &str) -> Result<DotRow<'_>, String> {
    if line.starts_with("{rank = same;") && line.ends_with('}') {
        return Ok(DotRow::RankHint);
    }
    let (ids, attrs) = line
        .split_once(" [label=\"")
        .ok_or_else(|| format!("unknown everystate row: {line}"))?;
    if let Some((from, to)) = ids.split_once(" -> ") {
        let (action, _) = attrs
            .split_once("\",color=")
            .ok_or("expected a labelled model action")?;
        return Ok(DotRow::Edge {
            from: parse_node_id(from)?,
            action,
            to: parse_node_id(to)?,
        });
    }
    let (raw_label, kind) = if let Some(label) = attrs.strip_suffix("\",style = filled]") {
        (label, NodeKind::Initial)
    } else if let Some(label) = attrs.strip_suffix("\"];") {
        (label, NodeKind::Reachable)
    } else {
        return Err(format!("unknown model state: {line}"));
    };
    Ok(DotRow::Node {
        id: parse_node_id(ids)?,
        kind,
        raw_label,
    })
}

fn sort_and_verify_unique(
    arena: &StateArena,
    nodes: &[(NodeId, StateIdx)],
) -> Result<Vec<StateIdx>, String> {
    let mut order: Vec<_> = nodes.iter().map(|&(_, idx)| idx).collect();
    order.sort_unstable_by(|&a, &b| arena.expr(a).cmp(arena.expr(b)));
    if let Some(pair) = order
        .windows(2)
        .find(|pair| arena.expr(pair[0]) == arena.expr(pair[1]))
    {
        return Err(format!(
            "two TLA+ states decode to the same Elm model: {}",
            arena.label(pair[1])
        ));
    }
    Ok(order)
}

fn build_transitions(
    arena: &StateArena,
    index: &NodeIndex,
    edges: &[(NodeId, MsgIdx, NodeId)],
    messages: &[String],
) -> Result<Vec<Option<StateIdx>>, String> {
    let msg_count = messages.len();
    let mut transitions = vec![None; arena.len() * msg_count];
    for &(from_id, msg, to_id) in edges {
        let from = index.get(from_id)?;
        let to = index.get(to_id)?;
        let slot = &mut transitions[from.index() * msg_count + msg.0];
        if let Some(previous) = *slot
            && previous != to
        {
            return Err(format!(
                "{} from {} has more than one target",
                messages[msg.0],
                arena.label(from)
            ));
        }
        *slot = Some(to);
    }
    Ok(transitions)
}

fn resolve_msg(constructors: &[String], name: &str) -> Result<MsgIdx, String> {
    constructors
        .iter()
        .position(|c| c.as_str() == name)
        .map(MsgIdx)
        .ok_or_else(|| format!("{name:?} is not a nullary Elm Msg constructor"))
}

fn parse_node_id(text: &str) -> Result<NodeId, String> {
    text.parse()
        .map(NodeId)
        .map_err(|e| format!("invalid model node id {text:?}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::{HEADER, Table};
    use crate::elm::Module;

    #[test]
    fn one_input_cannot_choose_between_two_expected_results() {
        let app = Module::parse_source(include_str!("../examples/lamp/src/Lamp.elm")).unwrap();
        let graph = format!(
            "{HEADER}{}\n}}\n}}",
            r#"0 [label="state = \"Dark\"",style = filled]
1 [label="state = \"Lit\""];
0 -> 0 [label="SwitchOn",color="black",fontcolor="black"];
0 -> 1 [label="SwitchOn",color="black",fontcolor="black"];"#
        );
        assert!(
            Table::read(&graph, &app)
                .unwrap_err()
                .contains("SwitchOn from Dark has more than one target")
        );
    }

    #[test]
    fn one_node_id_cannot_name_two_states() {
        let app = Module::parse_source(include_str!("../examples/lamp/src/Lamp.elm")).unwrap();
        let graph = format!(
            "{HEADER}{}\n}}\n}}",
            r#"7 [label="state = \"Dark\"",style = filled]
7 [label="state = \"Lit\""];"#
        );
        assert!(
            Table::read(&graph, &app)
                .unwrap_err()
                .contains("duplicate model node id 7")
        );
    }
}
