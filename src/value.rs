//! Decode TLA+ states directly into a flat string arena with stack-scoped type environments.
use std::collections::BTreeSet;
use std::fmt::Write;
use std::num::NonZeroU32;
use std::ops::Range;

use crate::elm::{Module, TypeDef, TypeExpr, Variant};
use crate::tla::{StateParser, ValIdx, Value};

/// 1-based compact state index so `Option<StateIdx>` fits in 4 bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct StateIdx(NonZeroU32);

impl StateIdx {
    pub(super) fn index(self) -> usize {
        (self.0.get() - 1) as usize
    }
}

/// Every decoded Elm `Model` state, appended back to back. State `i` spans from the
/// previous state's end to its own, so only end offsets are stored.
#[derive(Debug, Default)]
pub(super) struct StateArena {
    exprs: String,
    labels: String,
    expr_ends: Vec<u32>,
    label_ends: Vec<u32>,
}

impl StateArena {
    pub(super) fn len(&self) -> usize {
        self.expr_ends.len()
    }

    /// The fully qualified Elm expression for state `idx`.
    pub(super) fn expr(&self, idx: StateIdx) -> &str {
        span(&self.exprs, &self.expr_ends, idx.index())
    }

    /// The unqualified, human-readable form of state `idx`.
    pub(super) fn label(&self, idx: StateIdx) -> &str {
        span(&self.labels, &self.label_ends, idx.index())
    }
}

fn span<'t>(text: &'t str, ends: &[u32], idx: usize) -> &'t str {
    let start = idx.checked_sub(1).map_or(0, |prev| ends[prev] as usize);
    &text[start..ends[idx] as usize]
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Builtin {
    Bool,
    Int,
    Float,
    String,
    List,
    Maybe,
    Result,
}

impl Builtin {
    pub(super) fn parse(qualifier: Option<&str>, name: &str) -> Option<Self> {
        match (qualifier, name) {
            (None | Some("Basics"), "Bool") => Some(Self::Bool),
            (None | Some("Basics"), "Int") => Some(Self::Int),
            (None | Some("Basics"), "Float") => Some(Self::Float),
            (None | Some("String"), "String") => Some(Self::String),
            (None | Some("List"), "List") => Some(Self::List),
            (None | Some("Maybe"), "Maybe") => Some(Self::Maybe),
            (None | Some("Result"), "Result") => Some(Self::Result),
            _ => None,
        }
    }
}

/// Zero-allocation stack-linked type parameter environment.
#[derive(Clone, Copy)]
enum Env<'a, 'e> {
    Empty,
    Bound {
        params: &'a [String],
        args: &'a [TypeExpr],
        arg_module: &'a str,
        parent: &'e Self,
    },
}

impl<'a, 'e> Env<'a, 'e> {
    fn lookup(&self, name: &str) -> Option<(&'a str, &'a TypeExpr, &'e Self)> {
        match self {
            Self::Empty => None,
            Self::Bound {
                params,
                args,
                arg_module,
                parent,
            } => {
                if let Some(pos) = params.iter().position(|p| p == name) {
                    Some((arg_module, &args[pos], parent))
                } else {
                    parent.lookup(name)
                }
            }
        }
    }
}

/// What a type is decoded from: one TLA+ value, or the top-level TLA+ variables,
/// which map field by field onto a record `Model`.
#[derive(Clone, Copy)]
enum Source<'p> {
    Value(ValIdx),
    Variables(&'p [(Range<usize>, ValIdx)]),
}

/// Whether a compound expression such as `Just 1` must be parenthesized where it is written.
#[derive(Clone, Copy)]
enum Position {
    Standalone,
    Argument,
}

#[derive(Clone, Copy)]
struct Scope<'a, 'e> {
    module: &'a str,
    env: &'e Env<'a, 'e>,
    depth: usize,
    pos: Position,
}

impl<'a> Scope<'a, '_> {
    /// Descend into a part of the current TLA+ value. Every value is finite, so only
    /// expansions that consume no value (aliases and type variables) can loop.
    fn inside(self, pos: Position) -> Self {
        Self {
            pos,
            depth: 0,
            ..self
        }
    }

    fn in_module<'n>(
        &self,
        module: &'a str,
        env: &'n Env<'a, 'n>,
    ) -> Result<Scope<'a, 'n>, String> {
        if self.depth >= 64 {
            return Err("Elm type aliases expand too deeply (possible cycle)".into());
        }
        Ok(Scope {
            module,
            env,
            depth: self.depth + 1,
            pos: self.pos,
        })
    }
}

struct Decoder<'a, 'b> {
    app: &'a Module,
    parsed: &'b StateParser,
    imports: &'b mut BTreeSet<String>,
    exprs: &'b mut String,
    labels: &'b mut String,
}

/// Decode the current state in `parsed` directly into `arena`, returning its index.
pub(super) fn decode_state_into(
    parsed: &StateParser,
    app: &Module,
    arena: &mut StateArena,
    imports: &mut BTreeSet<String>,
) -> Result<StateIdx, String> {
    let idx = u32::try_from(arena.len() + 1)
        .ok()
        .and_then(NonZeroU32::new)
        .map(StateIdx)
        .ok_or("too many reachable states")?;
    let expr_start = arena.exprs.len();
    let label_start = arena.labels.len();
    let empty_env = Env::Empty;
    let scope = Scope {
        module: &app.name,
        env: &empty_env,
        depth: 0,
        pos: Position::Standalone,
    };
    let mut decoder = Decoder {
        app,
        parsed,
        imports,
        exprs: &mut arena.exprs,
        labels: &mut arena.labels,
    };
    let vars = Source::Variables(parsed.vars());
    let result = match app.model_def() {
        TypeDef::Custom { variants, .. } => decoder
            .value(vars)
            .and_then(|val| decoder.decode_custom(val, "Model", variants, scope)),
        TypeDef::Alias { body, .. } => decoder.decode(vars, body, scope),
    };
    if let Err(err) = result {
        arena.exprs.truncate(expr_start);
        arena.labels.truncate(label_start);
        return Err(err);
    }
    let overflow = |_| "state arena overflow";
    arena
        .expr_ends
        .push(u32::try_from(arena.exprs.len()).map_err(overflow)?);
    arena
        .label_ends
        .push(u32::try_from(arena.labels.len()).map_err(overflow)?);
    Ok(idx)
}

struct NamedRef<'a> {
    qualifier: Option<&'a str>,
    name: &'a str,
    args: &'a [TypeExpr],
}

impl<'a, 'b> Decoder<'a, 'b> {
    fn push_both(&mut self, text: &str) {
        self.exprs.push_str(text);
        self.labels.push_str(text);
    }

    fn push_both_char(&mut self, c: char) {
        self.exprs.push(c);
        self.labels.push(c);
    }

    fn push_int(&mut self, n: i64) {
        let start = self.exprs.len();
        write!(self.exprs, "{n}").expect("invariant: writing a String cannot fail");
        self.labels.push_str(&self.exprs[start..]);
    }

    /// Qualify constructors with their defining module; labels stay unqualified.
    fn push_constructor(&mut self, module: &str, tag: &str) {
        if module == self.app.name {
            self.exprs.push_str("App.");
        } else {
            if !self.imports.contains(module) {
                self.imports.insert(module.to_owned());
            }
            self.exprs.push_str(module);
            self.exprs.push('.');
        }
        self.push_both(tag);
    }

    fn compound(
        &mut self,
        pos: Position,
        write: impl FnOnce(&mut Self) -> Result<(), String>,
    ) -> Result<(), String> {
        match pos {
            Position::Standalone => write(self),
            Position::Argument => {
                self.push_both_char('(');
                write(self)?;
                self.push_both_char(')');
                Ok(())
            }
        }
    }

    fn value(&self, src: Source<'b>) -> Result<ValIdx, String> {
        match src {
            Source::Value(val) => Ok(val),
            Source::Variables(vars) => single_state(self.parsed, vars).ok_or_else(|| {
                "expected a single TLA+ variable named state for a non-record Model".into()
            }),
        }
    }

    /// The TLA+ fields to match against an Elm record. A lone `state` variable holding a
    /// TLA+ record is the whole `Model`, unless `state` is itself one of the Elm fields
    /// and the TLA+ record lacks it.
    fn record_pairs(
        &self,
        src: Source<'b>,
        fields: &[(String, TypeExpr)],
    ) -> Result<&'b [(Range<usize>, ValIdx)], String> {
        let parsed = self.parsed;
        let as_record = |val| match parsed.get(val) {
            Value::Record(a, b) => Some(parsed.record(a, b)),
            Value::Bool(_) | Value::Int(_) | Value::Str(_) | Value::Tuple(..) => None,
        };
        match src {
            Source::Value(val) => as_record(val).ok_or_else(|| {
                format!(
                    "expected TLA+ record or multiple variables for Elm record, got {:?}",
                    parsed.get(val)
                )
            }),
            Source::Variables(vars) => {
                let elm_has_state = fields.iter().any(|(f, _)| f == "state");
                Ok(single_state(parsed, vars)
                    .and_then(as_record)
                    .filter(|pairs| {
                        !elm_has_state || pairs.iter().any(|(k, _)| parsed.ident_str(k) == "state")
                    })
                    .unwrap_or(vars))
            }
        }
    }

    fn decode(
        &mut self,
        src: Source<'b>,
        ty: &'a TypeExpr,
        scope: Scope<'a, '_>,
    ) -> Result<(), String> {
        match ty {
            TypeExpr::Var(name) => {
                let (bound_mod, bound_ty, parent_env) = scope
                    .env
                    .lookup(name)
                    .ok_or_else(|| format!("unbound Elm type variable {name:?}"))?;
                let next = scope.in_module(bound_mod, parent_env)?;
                self.decode(src, bound_ty, next)
            }
            TypeExpr::Unit => self.decode_unit(self.value(src)?),
            TypeExpr::Tuple(elems) => self.decode_tuple(self.value(src)?, elems, scope),
            TypeExpr::Record(fields) => {
                let pairs = self.record_pairs(src, fields)?;
                self.decode_record_fields(pairs, fields, scope)
            }
            TypeExpr::Named { module, name, args } => self.decode_named(
                src,
                &NamedRef {
                    qualifier: module.as_deref(),
                    name,
                    args,
                },
                scope,
            ),
            TypeExpr::ExtensibleRecord => {
                Err("extensible record types cannot be constructed as concrete Model values".into())
            }
            TypeExpr::Function => Err("function types cannot appear inside Model".into()),
        }
    }

    fn decode_unit(&mut self, val: ValIdx) -> Result<(), String> {
        let raw = self.parsed.get(val);
        if let Value::Tuple(a, b) = raw
            && a == b
        {
            self.push_both("()");
            return Ok(());
        }
        Err(format!("expected <<>> for Elm (), got {raw:?}"))
    }

    fn decode_tuple(
        &mut self,
        val: ValIdx,
        elems: &'a [TypeExpr],
        scope: Scope<'a, '_>,
    ) -> Result<(), String> {
        let raw = self.parsed.get(val);
        let Value::Tuple(a, b) = raw else {
            return Err(format!(
                "expected TLA+ tuple <<...>> for Elm tuple, got {raw:?}"
            ));
        };
        let items = self.parsed.tuple(a, b);
        if items.len() != elems.len() {
            return Err(format!(
                "expected {}-element tuple, got {}",
                elems.len(),
                items.len()
            ));
        }
        self.push_both("( ");
        for (i, (&item, ty)) in items.iter().zip(elems).enumerate() {
            if i > 0 {
                self.push_both(", ");
            }
            self.decode(Source::Value(item), ty, scope.inside(Position::Standalone))?;
        }
        self.push_both(" )");
        Ok(())
    }

    fn decode_record_fields(
        &mut self,
        pairs: &[(Range<usize>, ValIdx)],
        fields: &'a [(String, TypeExpr)],
        scope: Scope<'a, '_>,
    ) -> Result<(), String> {
        // `pairs` keys are already unique, so an unexpected field can only exist when
        // the lengths differ (or when a required field lookup below fails).
        if pairs.len() != fields.len() {
            for (key_range, _) in pairs {
                let key = self.parsed.ident_str(key_range);
                if !fields.iter().any(|(f, _)| f == key) {
                    return Err(format!(
                        "unexpected TLA+ field/variable {key:?} not in Elm record"
                    ));
                }
            }
        }
        if fields.is_empty() {
            self.push_both("{}");
            return Ok(());
        }
        self.push_both("{ ");
        for (i, (name, ty)) in fields.iter().enumerate() {
            let (_, item) = pairs
                .iter()
                .find(|(k, _)| self.parsed.ident_str(k) == name)
                .ok_or_else(|| format!("missing TLA+ field/variable {name:?} for Elm record"))?;
            if i > 0 {
                self.push_both(", ");
            }
            self.push_both(name);
            self.push_both(" = ");
            self.decode(Source::Value(*item), ty, scope.inside(Position::Standalone))?;
        }
        self.push_both(" }");
        Ok(())
    }

    fn decode_named(
        &mut self,
        src: Source<'b>,
        named: &NamedRef<'a>,
        scope: Scope<'a, '_>,
    ) -> Result<(), String> {
        if let Some(builtin) = Builtin::parse(named.qualifier, named.name) {
            return self.decode_builtin(self.value(src)?, builtin, named.args, scope);
        }
        let (def_module, def) = self
            .app
            .resolve_type(scope.module, named.qualifier, named.name)
            .ok_or_else(|| format!("unknown Elm type {:?} in {}", named.name, scope.module))?;
        let (TypeDef::Alias { params, .. } | TypeDef::Custom { params, .. }) = def;
        check_arity(named.name, params.len(), named.args.len())?;
        let sub_env = Env::Bound {
            params,
            args: named.args,
            arg_module: scope.module,
            parent: scope.env,
        };
        let next = scope.in_module(def_module, &sub_env)?;
        match def {
            TypeDef::Alias { body, .. } => self.decode(src, body, next),
            TypeDef::Custom { variants, .. } => {
                self.decode_custom(self.value(src)?, named.name, variants, next)
            }
        }
    }

    fn decode_builtin(
        &mut self,
        val: ValIdx,
        builtin: Builtin,
        args: &'a [TypeExpr],
        scope: Scope<'a, '_>,
    ) -> Result<(), String> {
        match (builtin, args) {
            (Builtin::Bool, []) => self.decode_bool(val),
            (Builtin::Int, []) => self.decode_number(val, "Int", scope.pos),
            (Builtin::Float, []) => self.decode_number(val, "Float", scope.pos),
            (Builtin::String, []) => self.decode_string(val),
            (Builtin::List, [elem]) => self.decode_list(val, elem, scope),
            (Builtin::Maybe, [inner]) => self.decode_maybe(val, inner, scope),
            (Builtin::Result, [err_ty, ok_ty]) => self.decode_result(val, err_ty, ok_ty, scope),
            _ => Err(format!(
                "wrong number of type arguments ({}) for built-in Elm type {builtin:?}",
                args.len()
            )),
        }
    }

    fn decode_bool(&mut self, val: ValIdx) -> Result<(), String> {
        let raw = self.parsed.get(val);
        if let Value::Bool(b) = raw {
            self.push_both(if b { "True" } else { "False" });
            return Ok(());
        }
        Err(format!(
            "expected TLA+ TRUE/FALSE for Elm Bool, got {raw:?}"
        ))
    }

    fn decode_number(&mut self, val: ValIdx, name: &str, pos: Position) -> Result<(), String> {
        let raw = self.parsed.get(val);
        let Value::Int(n) = raw else {
            return Err(format!("expected TLA+ integer for Elm {name}, got {raw:?}"));
        };
        if n < 0 {
            return self.compound(pos, |d| {
                d.push_int(n);
                Ok(())
            });
        }
        self.push_int(n);
        Ok(())
    }

    fn decode_string(&mut self, val: ValIdx) -> Result<(), String> {
        let raw = self.parsed.get(val);
        if let Value::Str(s) = raw {
            let text = self.parsed.str_ref(s);
            write_elm_string(text, self.exprs);
            write_elm_string(text, self.labels);
            return Ok(());
        }
        Err(format!("expected TLA+ string for Elm String, got {raw:?}"))
    }

    fn decode_list(
        &mut self,
        val: ValIdx,
        elem: &'a TypeExpr,
        scope: Scope<'a, '_>,
    ) -> Result<(), String> {
        let raw = self.parsed.get(val);
        let Value::Tuple(a, b) = raw else {
            return Err(format!(
                "expected TLA+ sequence <<...>> for Elm List, got {raw:?}"
            ));
        };
        let items = self.parsed.tuple(a, b);
        if items.is_empty() {
            self.push_both("[]");
            return Ok(());
        }
        self.push_both("[ ");
        for (i, &item) in items.iter().enumerate() {
            if i > 0 {
                self.push_both(", ");
            }
            self.decode(
                Source::Value(item),
                elem,
                scope.inside(Position::Standalone),
            )?;
        }
        self.push_both(" ]");
        Ok(())
    }

    fn decode_maybe(
        &mut self,
        val: ValIdx,
        inner: &'a TypeExpr,
        scope: Scope<'a, '_>,
    ) -> Result<(), String> {
        match split_variant(self.parsed, val, "Maybe")? {
            ("Nothing", []) => {
                self.push_both("Nothing");
                Ok(())
            }
            ("Just", [item]) => self.compound(scope.pos, |d| {
                d.push_both("Just ");
                d.decode(
                    Source::Value(*item),
                    inner,
                    scope.inside(Position::Argument),
                )
            }),
            _ => Err(format!(
                "expected \"Nothing\" or <<\"Just\", x>> for Elm Maybe, got {:?}",
                self.parsed.get(val)
            )),
        }
    }

    fn decode_result(
        &mut self,
        val: ValIdx,
        err_ty: &'a TypeExpr,
        ok_ty: &'a TypeExpr,
        scope: Scope<'a, '_>,
    ) -> Result<(), String> {
        let (tag, ty, item) = match split_variant(self.parsed, val, "Result")? {
            ("Ok", [item]) => ("Ok ", ok_ty, *item),
            ("Err", [item]) => ("Err ", err_ty, *item),
            _ => {
                return Err(format!(
                    "expected <<\"Ok\", x>> or <<\"Err\", e>> for Elm Result, got {:?}",
                    self.parsed.get(val)
                ));
            }
        };
        self.compound(scope.pos, |d| {
            d.push_both(tag);
            d.decode(Source::Value(item), ty, scope.inside(Position::Argument))
        })
    }

    fn decode_custom(
        &mut self,
        val: ValIdx,
        ty_name: &str,
        variants: &'a [Variant],
        scope: Scope<'a, '_>,
    ) -> Result<(), String> {
        let (tag, raw_args) = split_variant(self.parsed, val, ty_name)?;
        let variant = variants
            .iter()
            .find(|v| v.name == tag)
            .ok_or_else(|| format!("{tag:?} is not an Elm {ty_name} constructor"))?;
        if variant.fields.len() != raw_args.len() {
            return Err(format!(
                "{ty_name}.{tag} expects {} argument(s), got {}",
                variant.fields.len(),
                raw_args.len()
            ));
        }
        if raw_args.is_empty() {
            self.push_constructor(scope.module, tag);
            return Ok(());
        }
        self.compound(scope.pos, |d| {
            d.push_constructor(scope.module, tag);
            for (&arg, field_ty) in raw_args.iter().zip(&variant.fields) {
                d.push_both_char(' ');
                d.decode(
                    Source::Value(arg),
                    field_ty,
                    scope.inside(Position::Argument),
                )?;
            }
            Ok(())
        })
    }
}

fn single_state(parsed: &StateParser, vars: &[(Range<usize>, ValIdx)]) -> Option<ValIdx> {
    match vars {
        [(name, val)] if parsed.ident_str(name) == "state" => Some(*val),
        _ => None,
    }
}

fn check_arity(name: &str, expected: usize, actual: usize) -> Result<(), String> {
    if expected == actual {
        Ok(())
    } else {
        Err(format!(
            "Elm type {name} expects {expected} type argument(s), got {actual}"
        ))
    }
}

fn split_variant<'a>(
    parsed: &'a StateParser,
    val: ValIdx,
    ty_name: &str,
) -> Result<(&'a str, &'a [ValIdx]), String> {
    let raw = parsed.get(val);
    let tagged = match raw {
        Value::Str(tag) => Some((tag, &[][..])),
        Value::Tuple(a, b) => match parsed.tuple(a, b).split_first() {
            Some((&first, rest)) => match parsed.get(first) {
                Value::Str(tag) => Some((tag, rest)),
                Value::Bool(_) | Value::Int(_) | Value::Tuple(..) | Value::Record(..) => None,
            },
            None => None,
        },
        Value::Bool(_) | Value::Int(_) | Value::Record(..) => None,
    };
    tagged
        .map(|(tag, rest)| (parsed.str_ref(tag), rest))
        .ok_or_else(|| {
            format!(
                "expected constructor string or <<\"Tag\", ...>> for Elm {ty_name}, got {raw:?}"
            )
        })
}

/// Append `s` with Elm string escapes directly into `out` (without surrounding quotes).
pub(super) fn write_elm_escaped(s: &str, out: &mut String) {
    let bytes = s.as_bytes();
    let mut start = 0;
    for (i, &b) in bytes.iter().enumerate() {
        if !(b.is_ascii_control() || b == b'\\' || b == b'"') {
            continue;
        }
        out.push_str(&s[start..i]);
        match b {
            b'\\' => out.push_str("\\\\"),
            b'"' => out.push_str("\\\""),
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            _ => write!(out, "\\u{{{b:04X}}}").expect("invariant: writing a String cannot fail"),
        }
        start = i + 1;
    }
    out.push_str(&s[start..]);
}

/// Append `s` as a properly escaped Elm string literal directly into `out`.
fn write_elm_string(s: &str, out: &mut String) {
    out.push('"');
    write_elm_escaped(s, out);
    out.push('"');
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{Builtin, StateArena, decode_state_into};
    use crate::elm::Module;
    use crate::tla::StateParser;

    #[test]
    fn rejects_mismatched_qualified_builtins() {
        assert!(Builtin::parse(Some("Basics"), "Int").is_some());
        assert!(Builtin::parse(Some("String"), "String").is_some());
        assert!(Builtin::parse(Some("String"), "Int").is_none());
        assert!(Builtin::parse(Some("List"), "Bool").is_none());
    }

    #[test]
    fn decodes_adt_with_payloads() {
        let app = Module::parse_source(
            "module Pet exposing (..)
type Hunger = Full | Peckish | Starving
type Speech = Quiet | Thinking
type Model = Egg | Alive Hunger Speech | Gone
type Msg = Tick
",
        )
        .unwrap();
        let mut parser = StateParser::default();
        let mut arena = StateArena::default();
        let mut imports = BTreeSet::new();

        parser
            .parse_dot_label(r#"state = <<\"Alive\", \"Full\", \"Quiet\">>"#)
            .unwrap();
        let alive = decode_state_into(&parser, &app, &mut arena, &mut imports).unwrap();
        assert_eq!(arena.expr(alive), "App.Alive App.Full App.Quiet");
        assert_eq!(arena.label(alive), "Alive Full Quiet");
        assert!(imports.is_empty());

        parser.parse_dot_label(r#"state = <<\"Egg\">>"#).unwrap();
        let egg = decode_state_into(&parser, &app, &mut arena, &mut imports).unwrap();
        assert_eq!(arena.expr(egg), "App.Egg");
        assert_eq!(arena.label(egg), "Egg");
    }

    #[test]
    fn decodes_record_model_from_multiple_tla_variables() {
        let app = Module::parse_source(
            "module Search exposing (..)
type Loadable a = Loading | Unavailable String | Loaded a
type alias Model = { decks : Loadable (List String), query : String, hits : Int, open : Bool }
type Msg = Clear
",
        )
        .unwrap();
        let mut parser = StateParser::default();
        let mut arena = StateArena::default();
        let mut imports = BTreeSet::new();
        parser
            .parse_dot_label(
                r#"/\\ decks = <<\"Loaded\", <<\"Sol Ring\">>>>\n/\\ query = \"sol\"\n/\\ hits = 1\n/\\ open = TRUE"#,
            )
            .unwrap();
        let idx = decode_state_into(&parser, &app, &mut arena, &mut imports).unwrap();
        assert_eq!(
            arena.expr(idx),
            r#"{ decks = App.Loaded [ "Sol Ring" ], query = "sol", hits = 1, open = True }"#
        );
        assert_eq!(
            arena.label(idx),
            r#"{ decks = Loaded [ "Sol Ring" ], query = "sol", hits = 1, open = True }"#
        );
    }

    #[test]
    fn decodes_unit_results_tuples_and_nested_negative_payloads() {
        let app = Module::parse_source(
            "module E exposing (..)
type alias Model = ( Maybe (Maybe Int), List (Result String ( Int, () )) )
type Msg = Go
",
        )
        .unwrap();
        let mut parser = StateParser::default();
        let mut arena = StateArena::default();
        let mut imports = BTreeSet::new();
        parser
            .parse_dot_label(
                r#"state = <<<<\"Just\", <<\"Just\", -3>>>>, <<<<\"Ok\", <<1, <<>>>>>>, <<\"Err\", \"a\\f\">>>>>>"#,
            )
            .unwrap();
        let idx = decode_state_into(&parser, &app, &mut arena, &mut imports).unwrap();
        assert_eq!(
            arena.expr(idx),
            r#"( Just (Just (-3)), [ Ok ( 1, () ), Err "a\u{000C}" ] )"#
        );
    }

    #[test]
    fn recursive_values_may_nest_deeper_than_alias_expansion() {
        let app = Module::parse_source(
            "module Peano exposing (..)
type Nat = Z | S Nat
type alias Model = { n : Nat }
type Msg = Inc
",
        )
        .unwrap();
        let mut label = String::from(r#"\"Z\""#);
        for _ in 0..100 {
            label = format!(r#"<<\"S\", {label}>>"#);
        }
        let mut parser = StateParser::default();
        let mut arena = StateArena::default();
        let mut imports = BTreeSet::new();
        parser.parse_dot_label(&format!("n = {label}")).unwrap();
        let idx = decode_state_into(&parser, &app, &mut arena, &mut imports).unwrap();
        assert!(
            arena
                .expr(idx)
                .ends_with(&format!("App.Z{} }}", ")".repeat(99)))
        );
    }

    #[test]
    fn cyclic_aliases_are_rejected() {
        let app = Module::parse_source(
            "module Loop exposing (..)
type alias A = B
type alias B = A
type alias Model = A
type Msg = Go
",
        )
        .unwrap();
        let mut parser = StateParser::default();
        parser.parse_dot_label("state = 1").unwrap();
        let error = decode_state_into(
            &parser,
            &app,
            &mut StateArena::default(),
            &mut BTreeSet::new(),
        )
        .unwrap_err();
        assert!(error.contains("possible cycle"), "{error}");
    }

    #[test]
    fn decodes_nested_parameterized_aliases() {
        let app = Module::parse_source(
            "module Nested exposing (..)
type Box a = Box a
type alias ListBox b = Box (List b)
type alias Model = { items : ListBox (Maybe Int) }
type Msg = Noop
",
        )
        .unwrap();
        let mut parser = StateParser::default();
        let mut arena = StateArena::default();
        let mut imports = BTreeSet::new();
        parser
            .parse_dot_label(
                r#"state = [items |-> <<\"Box\", <<\"Nothing\", <<\"Just\", -2>>>>>>]"#,
            )
            .unwrap();
        let idx = decode_state_into(&parser, &app, &mut arena, &mut imports).unwrap();
        assert_eq!(
            arena.expr(idx),
            "{ items = App.Box [ Nothing, Just (-2) ] }"
        );
    }
}
