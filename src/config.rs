//! Screen the model configuration before interpreting its graph as concrete Elm states.
use std::fmt;
use std::fs;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reduction {
    View,
    Symmetry,
    Constraint,
    ActionConstraint,
}

impl fmt::Display for Reduction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::View => f.write_str("VIEW can merge states that Elm distinguishes"),
            Self::Symmetry => f.write_str("SYMMETRY can merge states that Elm distinguishes"),
            // A pruned state keeps its incoming arrows but loses its outgoing ones,
            // which would read as "every message must leave it unchanged".
            Self::Constraint => f.write_str("CONSTRAINT can drop transitions that Elm still takes"),
            Self::ActionConstraint => {
                f.write_str("ACTION_CONSTRAINT can drop transitions that Elm still takes")
            }
        }
    }
}

/// A `.cfg` file proven free of reductions that merge states or drop transitions.
#[derive(Debug)]
pub(super) struct ConcreteConfig(String);

impl ConcreteConfig {
    pub(super) fn load(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::parse(raw).map_err(|keyword| {
            format!(
                "{}: {keyword}; use a configuration without state reduction",
                path.display()
            )
        })
    }

    fn parse(raw: String) -> Result<Self, Reduction> {
        if let Some(keyword) = reduction(&raw) {
            return Err(keyword);
        }
        Ok(Self(raw))
    }

    pub(super) fn as_str(&self) -> &str {
        &self.0
    }
}

/// Find the first reduction keyword outside strings and comments.
fn reduction(config: &str) -> Option<Reduction> {
    let mut bytes = config.as_bytes();
    while let [first, tail @ ..] = bytes {
        bytes = match bytes {
            [b'\\', b'*', rest @ ..] => rest.splitn(2, |b| *b == b'\n').nth(1).unwrap_or_default(),
            [b'(', b'*', rest @ ..] => after_comment(rest),
            [b'"', rest @ ..] => after_string(rest),
            _ if word_byte(*first) => {
                let end = bytes
                    .iter()
                    .position(|b| !word_byte(*b))
                    .unwrap_or(bytes.len());
                match &bytes[..end] {
                    b"VIEW" => return Some(Reduction::View),
                    b"SYMMETRY" => return Some(Reduction::Symmetry),
                    b"CONSTRAINT" | b"CONSTRAINTS" => return Some(Reduction::Constraint),
                    b"ACTION_CONSTRAINT" | b"ACTION_CONSTRAINTS" => {
                        return Some(Reduction::ActionConstraint);
                    }
                    _ => &bytes[end..],
                }
            }
            _ => tail,
        };
    }
    None
}

fn word_byte(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

fn after_comment(mut bytes: &[u8]) -> &[u8] {
    let mut depth = 1;
    loop {
        bytes = match bytes {
            [b'(', b'*', tail @ ..] => {
                depth += 1;
                tail
            }
            [b'*', b')', tail @ ..] => {
                depth -= 1;
                if depth == 0 {
                    return tail;
                }
                tail
            }
            [_, tail @ ..] => tail,
            [] => return bytes,
        };
    }
}

fn after_string(mut bytes: &[u8]) -> &[u8] {
    loop {
        bytes = match bytes {
            [b'"', tail @ ..] => return tail,
            [b'\\', _, tail @ ..] | [_, tail @ ..] => tail,
            [] => return bytes,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::{ConcreteConfig, Reduction, reduction};

    #[test]
    fn only_bare_keywords_can_request_a_reduction() {
        let config = r#"CONSTANT LABEL = "\" VIEW \\ SYMMETRY"
(* (* nested *) VIEW CONSTRAINT *) INIT Init_WITH_VIEW \* SYMMETRY ignored
NEXT Next"#;
        assert_eq!(reduction(config), None);
        assert!(ConcreteConfig::parse(config.into()).is_ok());
        assert_eq!(
            reduction(&format!("{config}\nVIEW Collapse")),
            Some(Reduction::View)
        );
        for (setting, expected) in [
            ("SYMMETRY Sym", Reduction::Symmetry),
            ("CONSTRAINT Small", Reduction::Constraint),
            ("CONSTRAINTS Small Tiny", Reduction::Constraint),
            ("ACTION_CONSTRAINT Slow", Reduction::ActionConstraint),
            ("ACTION_CONSTRAINTS Slow", Reduction::ActionConstraint),
        ] {
            assert_eq!(reduction(&format!("{config}\n{setting}")), Some(expected));
        }
    }
}
