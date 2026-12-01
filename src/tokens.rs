//! Split Elm source into the tokens of its top-level declarations.

/// Tokenize only top-level `module`, `port`, `import`, and `type` declarations,
/// returning one token list per declaration. Comments, strings, and GLSL shaders
/// are always skipped accurately so text inside literals can never look like a declaration.
pub(super) fn declarations(source: &str) -> Result<Vec<Vec<&str>>, String> {
    let mut rest = source;
    let mut decls: Vec<Vec<&str>> = Vec::new();
    let mut keep = false;
    while !rest.is_empty() {
        let b = rest.as_bytes()[0];
        if b.is_ascii_whitespace() {
            rest = rest.trim_start();
            continue;
        }
        if rest.starts_with("--") {
            rest = rest.find('\n').map_or("", |end| &rest[end..]);
            continue;
        }
        if let Some(body) = rest.strip_prefix("{-") {
            rest = after_comment(body)?;
            continue;
        }
        let len = if rest.starts_with("[glsl|") {
            rest.find("|]").ok_or("unterminated Elm shader")? + 2
        } else if b == b'"' || b == b'\'' {
            let delimiter = if rest.starts_with("\"\"\"") { 3 } else { 1 };
            quoted_len(rest, delimiter)?
        } else if b.is_ascii_alphanumeric() || b == b'_' {
            rest.as_bytes()
                .iter()
                .position(|v| !v.is_ascii_alphanumeric() && *v != b'_')
                .unwrap_or(rest.len())
        } else if b.is_ascii() {
            1
        } else {
            let c = rest.chars().next().expect("invariant: rest is non-empty");
            if c.is_whitespace() {
                rest = rest.trim_start();
                continue;
            }
            if c.is_alphanumeric() {
                rest.find(|v: char| !v.is_alphanumeric() && v != '_')
                    .unwrap_or(rest.len())
            } else {
                c.len_utf8()
            }
        };
        let offset = source.len() - rest.len();
        let (text, tail) = rest.split_at(len);
        if offset == 0 || source.as_bytes()[offset - 1] == b'\n' {
            keep = matches!(text, "module" | "port" | "import" | "type");
            if keep {
                decls.push(Vec::new());
            }
        }
        if keep && let Some(decl) = decls.last_mut() {
            decl.push(text);
        }
        rest = tail;
    }
    Ok(decls)
}

fn after_comment(mut rest: &str) -> Result<&str, String> {
    let mut depth = 1;
    while let Some(i) = rest.find(['{', '-']) {
        let s = &rest[i..];
        if let Some(next) = s.strip_prefix("-}") {
            depth -= 1;
            if depth == 0 {
                return Ok(next);
            }
            rest = next;
        } else if let Some(next) = s.strip_prefix("{-") {
            depth += 1;
            rest = next;
        } else {
            rest = &s[1..];
        }
    }
    Err("unterminated Elm comment".into())
}

fn quoted_len(input: &str, width: usize) -> Result<usize, String> {
    let mut chars = input[width..].char_indices();
    while let Some((i, c)) = chars.next() {
        if c == '\\' {
            chars.next();
        } else if input[width + i..].starts_with(&input[..width]) {
            return Ok(width + i + width);
        }
    }
    Err("unterminated Elm literal".into())
}

#[cfg(test)]
mod tests {
    use super::declarations;

    #[test]
    fn literals_and_shaders_cannot_hide_or_fake_declarations() {
        let source = r#"module M exposing (..)
quote = '"'
shader = [glsl|
type Fake = Glsl
|]
text = "{- not a comment -- nor this"
type alias Real = { a : Int }
"#;
        let kinds: Vec<_> = declarations(source)
            .unwrap()
            .iter()
            .map(|decl| decl[..2].join(" "))
            .collect();
        assert_eq!(kinds, ["module M", "type alias"]);
    }

    #[test]
    fn a_multiline_string_ends_at_its_first_triple_quote() {
        let decls = declarations("x = \"\"\"a \" b\"\"\"\ntype T = T\n").unwrap();
        assert_eq!(decls, [["type", "T", "=", "T"]]);
        assert!(declarations("x = \"\"\"open\n").is_err());
    }
}
