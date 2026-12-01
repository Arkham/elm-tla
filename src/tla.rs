//! Parse TLA+ state assignments and values from `everystate` DOT node labels
//! using reusable flat arenas with zero per-state heap allocations.
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ValIdx(usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StrRef {
    Source(usize, usize),
    Escaped(usize, usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Value {
    Bool(bool),
    Int(i64),
    Str(StrRef),
    Tuple(usize, usize),
    Record(usize, usize),
}

/// Reusable arena holding one unescaped DOT label and its parsed TLA+ AST.
#[derive(Debug, Default)]
pub(super) struct StateParser {
    source: String,
    escaped: String,
    values: Vec<Value>,
    tuple_items: Vec<ValIdx>,
    record_fields: Vec<(Range<usize>, ValIdx)>,
    vars: Vec<(Range<usize>, ValIdx)>,
    tmp_tuples: Vec<ValIdx>,
    tmp_records: Vec<(Range<usize>, ValIdx)>,
}

impl StateParser {
    /// Unescape `dot_label` and parse its TLA+ assignments in place, reusing all buffers.
    pub(super) fn parse_dot_label(&mut self, dot_label: &str) -> Result<(), String> {
        self.unescape_dot(dot_label)?;
        self.escaped.clear();
        self.values.clear();
        self.tuple_items.clear();
        self.record_fields.clear();
        self.vars.clear();
        self.tmp_tuples.clear();
        self.tmp_records.clear();

        let mut pos = 0;
        self.skip_ws(&mut pos);
        if pos >= self.source.len() {
            return Err("empty TLA+ state label".into());
        }
        while pos < self.source.len() {
            let _ = self.strip(&mut pos, "/\\");
            self.skip_ws(&mut pos);
            let name = self.ident(&mut pos)?;
            self.skip_ws(&mut pos);
            self.expect(&mut pos, "=")?;
            let val = self.parse_value(&mut pos)?;
            let name_str = &self.source[name.clone()];
            if self
                .vars
                .iter()
                .any(|(existing, _)| &self.source[existing.clone()] == name_str)
            {
                return Err(format!("duplicate TLA+ variable: {name_str}"));
            }
            self.vars.push((name, val));
            self.skip_ws(&mut pos);
        }
        Ok(())
    }

    pub(super) fn vars(&self) -> &[(Range<usize>, ValIdx)] {
        &self.vars
    }

    pub(super) fn ident_str(&self, range: &Range<usize>) -> &str {
        &self.source[range.clone()]
    }

    pub(super) fn str_ref(&self, s: StrRef) -> &str {
        match s {
            StrRef::Source(a, b) => &self.source[a..b],
            StrRef::Escaped(a, b) => &self.escaped[a..b],
        }
    }

    pub(super) fn get(&self, idx: ValIdx) -> Value {
        self.values[idx.0]
    }

    pub(super) fn tuple(&self, start: usize, end: usize) -> &[ValIdx] {
        &self.tuple_items[start..end]
    }

    pub(super) fn record(&self, start: usize, end: usize) -> &[(Range<usize>, ValIdx)] {
        &self.record_fields[start..end]
    }

    /// everystate escapes only backslashes, quotes, and the newlines between conjuncts.
    fn unescape_dot(&mut self, input: &str) -> Result<(), String> {
        self.source.clear();
        let mut rest = input;
        while let Some(i) = rest.find('\\') {
            self.source.push_str(&rest[..i]);
            self.source.push(match rest.as_bytes().get(i + 1) {
                Some(b'\\') => '\\',
                Some(b'"') => '"',
                Some(b'n') => '\n',
                _ => return Err("unsupported escape in DOT label".into()),
            });
            rest = &rest[i + 2..];
        }
        self.source.push_str(rest);
        Ok(())
    }

    fn skip_ws(&self, pos: &mut usize) {
        let rest = &self.source[*pos..];
        let trimmed = rest.trim_start();
        *pos = self.source.len() - trimmed.len();
    }

    fn strip(&self, pos: &mut usize, prefix: &str) -> bool {
        if self.source[*pos..].starts_with(prefix) {
            *pos += prefix.len();
            true
        } else {
            false
        }
    }

    fn expect(&self, pos: &mut usize, prefix: &str) -> Result<(), String> {
        if self.strip(pos, prefix) {
            Ok(())
        } else {
            Err(format!("expected {prefix:?} near {:?}", self.snippet(*pos)))
        }
    }

    fn snippet(&self, pos: usize) -> &str {
        let rest = &self.source[pos..];
        let end = rest.char_indices().nth(24).map_or(rest.len(), |(i, _)| i);
        &rest[..end]
    }

    fn ident(&self, pos: &mut usize) -> Result<Range<usize>, String> {
        let bytes = &self.source.as_bytes()[*pos..];
        let len = bytes
            .iter()
            .position(|b| !b.is_ascii_alphanumeric() && *b != b'_')
            .unwrap_or(bytes.len());
        if len == 0 {
            return Err(format!("expected identifier near {:?}", self.snippet(*pos)));
        }
        let start = *pos;
        *pos += len;
        Ok(start..*pos)
    }

    fn push_value(&mut self, val: Value) -> ValIdx {
        let idx = ValIdx(self.values.len());
        self.values.push(val);
        idx
    }

    fn parse_value(&mut self, pos: &mut usize) -> Result<ValIdx, String> {
        self.skip_ws(pos);
        match self.source.as_bytes().get(*pos) {
            Some(b'"') => {
                let s = self.parse_string(pos)?;
                Ok(self.push_value(Value::Str(s)))
            }
            Some(b'<') if self.strip(pos, "<<") => self.parse_tuple(pos),
            Some(b'[') if self.strip(pos, "[") => self.parse_record(pos),
            Some(b'{') => {
                Err("TLA+ sets are unordered; use a sequence <<...>> for Elm List".into())
            }
            Some(b'T' | b'F') => {
                let b = self
                    .keyword_bool(pos)
                    .ok_or_else(|| format!("expected TLA+ value near {:?}", self.snippet(*pos)))?;
                Ok(self.push_value(Value::Bool(b)))
            }
            _ => {
                let n = self.parse_integer(pos)?;
                Ok(self.push_value(Value::Int(n)))
            }
        }
    }

    fn keyword_bool(&self, pos: &mut usize) -> Option<bool> {
        let rest = &self.source[*pos..];
        for (word, value) in [("TRUE", true), ("FALSE", false)] {
            if let Some(tail) = rest.strip_prefix(word)
                && !tail
                    .as_bytes()
                    .first()
                    .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
            {
                *pos += word.len();
                return Some(value);
            }
        }
        None
    }

    fn parse_integer(&self, pos: &mut usize) -> Result<i64, String> {
        let bytes = &self.source.as_bytes()[*pos..];
        let start = usize::from(bytes.first() == Some(&b'-'));
        let digits = bytes[start..]
            .iter()
            .position(|b| !b.is_ascii_digit())
            .unwrap_or(bytes.len() - start);
        if digits == 0 {
            return Err(format!("expected TLA+ value near {:?}", self.snippet(*pos)));
        }
        let raw = &self.source[*pos..*pos + start + digits];
        *pos += start + digits;
        raw.parse()
            .map_err(|e| format!("invalid TLA+ integer {raw:?}: {e}"))
    }

    fn parse_string(&mut self, pos: &mut usize) -> Result<StrRef, String> {
        self.expect(pos, "\"")?;
        let start = *pos;
        let bytes = &self.source.as_bytes()[start..];
        for (i, &b) in bytes.iter().enumerate() {
            if b == b'"' {
                *pos = start + i + 1;
                return Ok(StrRef::Source(start, start + i));
            }
            if b == b'\\' {
                return self.parse_escaped_string(pos);
            }
        }
        Err("unterminated TLA+ string".into())
    }

    fn parse_escaped_string(&mut self, pos: &mut usize) -> Result<StrRef, String> {
        let esc_start = self.escaped.len();
        let rest = &self.source[*pos..];
        let mut chars = rest.char_indices();
        while let Some((i, c)) = chars.next() {
            if c == '"' {
                *pos += i + 1;
                return Ok(StrRef::Escaped(esc_start, self.escaped.len()));
            }
            if c == '\\' {
                match chars.next() {
                    Some((_, '"')) => self.escaped.push('"'),
                    Some((_, '\\')) => self.escaped.push('\\'),
                    Some((_, 'n')) => self.escaped.push('\n'),
                    Some((_, 'r')) => self.escaped.push('\r'),
                    Some((_, 't')) => self.escaped.push('\t'),
                    Some((_, 'f')) => self.escaped.push('\u{c}'),
                    Some((_, other)) => {
                        return Err(format!("unsupported TLA+ string escape \\{other}"));
                    }
                    None => return Err("unterminated TLA+ string".into()),
                }
            } else {
                self.escaped.push(c);
            }
        }
        Err("unterminated TLA+ string".into())
    }

    fn parse_tuple(&mut self, pos: &mut usize) -> Result<ValIdx, String> {
        let tmp_base = self.tmp_tuples.len();
        self.skip_ws(pos);
        if !self.strip(pos, ">>") {
            loop {
                let item = self.parse_value(pos)?;
                self.tmp_tuples.push(item);
                self.skip_ws(pos);
                if self.strip(pos, ">>") {
                    break;
                }
                self.expect(pos, ",")?;
            }
        }
        let start = self.tuple_items.len();
        self.tuple_items.extend(self.tmp_tuples.drain(tmp_base..));
        let end = self.tuple_items.len();
        Ok(self.push_value(Value::Tuple(start, end)))
    }

    fn parse_record(&mut self, pos: &mut usize) -> Result<ValIdx, String> {
        let tmp_base = self.tmp_records.len();
        self.skip_ws(pos);
        if !self.strip(pos, "]") {
            loop {
                self.skip_ws(pos);
                let key = self.ident(pos)?;
                self.skip_ws(pos);
                self.expect(pos, "|->")?;
                let val = self.parse_value(pos)?;
                let key_str = &self.source[key.clone()];
                if self.tmp_records[tmp_base..]
                    .iter()
                    .any(|(existing, _)| &self.source[existing.clone()] == key_str)
                {
                    return Err(format!("duplicate TLA+ record field: {key_str}"));
                }
                self.tmp_records.push((key, val));
                self.skip_ws(pos);
                if self.strip(pos, "]") {
                    break;
                }
                self.expect(pos, ",")?;
            }
        }
        let start = self.record_fields.len();
        self.record_fields
            .extend(self.tmp_records.drain(tmp_base..));
        let end = self.record_fields.len();
        Ok(self.push_value(Value::Record(start, end)))
    }
}

#[cfg(test)]
mod tests {
    use super::{StateParser, Value};

    #[test]
    fn parses_single_and_multi_variable_dot_labels() {
        let mut parser = StateParser::default();
        parser
            .parse_dot_label(r#"state = <<\"Alive\", \"Full\", \"Quiet\">>"#)
            .unwrap();
        assert_eq!(parser.vars().len(), 1);
        assert_eq!(parser.ident_str(&parser.vars()[0].0), "state");
        let Value::Tuple(a, b) = parser.get(parser.vars()[0].1) else {
            panic!("expected tuple");
        };
        let tags: Vec<_> = parser
            .tuple(a, b)
            .iter()
            .map(|&idx| {
                let Value::Str(s) = parser.get(idx) else {
                    panic!("expected str");
                };
                parser.str_ref(s)
            })
            .collect();
        assert_eq!(tags, ["Alive", "Full", "Quiet"]);

        parser
            .parse_dot_label(r#"/\\ hunger = \"Full\"\n/\\ thinking = FALSE\n/\\ count = -3"#)
            .unwrap();
        assert_eq!(parser.get(parser.vars()[1].1), Value::Bool(false));
        assert_eq!(parser.get(parser.vars()[2].1), Value::Int(-3));
    }

    #[test]
    fn decodes_every_tla_string_escape_and_rejects_unknown_ones() {
        let mut parser = StateParser::default();
        parser
            .parse_dot_label(r#"state = \"q\\\"b\\\\n\\n\\t\\r\\f\""#)
            .unwrap();
        let Value::Str(s) = parser.get(parser.vars()[0].1) else {
            panic!("expected str");
        };
        assert_eq!(parser.str_ref(s), "q\"b\\n\n\t\r\u{c}");
        assert!(
            parser
                .parse_dot_label(r#"state = \"\\x\""#)
                .unwrap_err()
                .contains("unsupported TLA+ string escape")
        );
        assert!(
            parser
                .parse_dot_label(r"state = \t")
                .unwrap_err()
                .contains("unsupported escape in DOT label")
        );
    }

    #[test]
    fn parses_records_and_empty_sequences() {
        let mut parser = StateParser::default();
        parser
            .parse_dot_label(r#"state = [decks |-> <<\"Loaded\", <<>>>>, open |-> TRUE]"#)
            .unwrap();
        let Value::Record(a, b) = parser.get(parser.vars()[0].1) else {
            panic!("expected record");
        };
        let fields = parser.record(a, b);
        assert_eq!(parser.ident_str(&fields[1].0), "open");
        assert_eq!(parser.get(fields[1].1), Value::Bool(true));
    }
}
