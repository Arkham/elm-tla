//! Parse Elm module headers, imports, projects, and type declarations.
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::tokens::declarations;
use crate::value::Builtin;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum TypeExpr {
    Named {
        module: Option<String>,
        name: String,
        args: Vec<Self>,
    },
    Var(String),
    Unit,
    Tuple(Vec<Self>),
    Record(Vec<(String, Self)>),
    ExtensibleRecord,
    Function,
}

#[derive(Debug)]
pub(super) struct Variant {
    pub(super) name: String,
    pub(super) fields: Vec<TypeExpr>,
}

#[derive(Debug)]
pub(super) enum TypeDef {
    Custom {
        params: Vec<String>,
        variants: Vec<Variant>,
    },
    Alias {
        params: Vec<String>,
        body: TypeExpr,
    },
}

#[derive(Debug)]
enum Exposing {
    All,
    Named(BTreeSet<String>),
}

impl Exposing {
    fn exposes(&self, name: &str) -> bool {
        match self {
            Self::All => true,
            Self::Named(set) => set.contains(name),
        }
    }
}

#[derive(Debug)]
struct Import {
    module: String,
    alias: Option<String>,
    exposing: Exposing,
}

#[derive(Debug)]
struct ParsedModule {
    name: String,
    imports: Vec<Import>,
    types: BTreeMap<String, TypeDef>,
}

impl ParsedModule {
    /// Modules that `qualifier.name` written here may refer to, in Elm's lookup order.
    /// Several imports can share one alias, so a qualified name can have many candidates.
    fn candidates<'m>(
        &'m self,
        qualifier: Option<&str>,
        name: &str,
    ) -> impl Iterator<Item = &'m str> {
        let local =
            (qualifier.is_none() && self.types.contains_key(name)).then_some(self.name.as_str());
        let imported = self
            .imports
            .iter()
            .filter(move |imp| match qualifier {
                Some(q) => imp.alias.as_deref() == Some(q) || imp.module == q,
                None => imp.exposing.exposes(name),
            })
            .map(|imp| imp.module.as_str());
        local.into_iter().chain(imported)
    }
}

/// Only the checked module must declare usable `Model` and `Msg` types;
/// a dependency's own `Msg` is irrelevant and must not block loading it.
#[derive(Clone, Copy, Debug)]
enum Role {
    Root,
    Dependency,
}

/// A parsed `elm.json` project root and its resolved source directories.
#[derive(Debug)]
pub(super) struct ElmProject {
    pub(super) root: PathBuf,
    pub(super) source_dirs: Vec<PathBuf>,
}

impl ElmProject {
    /// Locate and parse `elm.json` above `file`, returning `Ok(None)` when no manifest exists.
    pub(super) fn discover(file: &Path) -> Result<Option<(Self, PathBuf)>, String> {
        let canonical = fs::canonicalize(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let Some(root) = canonical
            .ancestors()
            .skip(1)
            .find(|p| p.join("elm.json").is_file())
            .map(Path::to_path_buf)
        else {
            return Ok(None);
        };
        let manifest = root.join("elm.json");
        let text =
            fs::read_to_string(&manifest).map_err(|e| format!("{}: {e}", manifest.display()))?;
        let json: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", manifest.display()))?;
        let source_dirs = match json["type"].as_str() {
            Some("package") => vec![root.join("src")],
            Some("application") => json["source-directories"]
                .as_array()
                .ok_or("missing Elm source-directories")?
                .iter()
                .map(|v| {
                    v.as_str()
                        .map(|s| root.join(s))
                        .ok_or("invalid Elm source directory")
                })
                .collect::<Result<Vec<_>, _>>()?,
            _ => return Err("expected an Elm application or package".into()),
        };
        Ok(Some((Self { root, source_dirs }, canonical)))
    }

    /// Prove that `elm-test` will resolve `module_name` to `canonical_file`.
    pub(super) fn verify_source(
        &self,
        module_name: &str,
        canonical_file: &Path,
    ) -> Result<(), String> {
        let relative = format!("{}.elm", module_name.replace('.', "/"));
        if self.source_dirs.iter().any(|dir| {
            dir.join(&relative)
                .canonicalize()
                .is_ok_and(|p| p == canonical_file)
        }) {
            return Ok(());
        }
        Err(format!(
            "{} is not the project source for {module_name}",
            canonical_file.display()
        ))
    }
}

#[derive(Debug)]
pub(super) struct Module {
    pub(super) name: String,
    pub(super) messages: Vec<String>,
    /// Loaded modules indexed by canonical Elm module name (always includes `self.name`).
    modules: BTreeMap<String, ParsedModule>,
}

impl Module {
    /// Parse a single Elm module without reading imported files from disk.
    pub(super) fn parse_source(source: &str) -> Result<Self, String> {
        let parsed = parse_module(source, Role::Root)?;
        build_module(parsed, &[])
    }

    /// Parse an Elm module and load only the local imported modules referenced by `Model`.
    pub(super) fn load(file: &Path, source_dirs: &[PathBuf]) -> Result<Self, String> {
        let source = fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let parsed =
            parse_module(&source, Role::Root).map_err(|e| format!("{}: {e}", file.display()))?;
        build_module(parsed, source_dirs)
    }

    /// Return the validated, parameter-free `Model` definition of the root module.
    pub(super) fn model_def(&self) -> &TypeDef {
        &self.modules[&self.name].types["Model"]
    }

    /// Resolve a type name written inside `in_module` to `(defining_module, &TypeDef)`.
    pub(super) fn resolve_type(
        &self,
        in_module: &str,
        qualifier: Option<&str>,
        name: &str,
    ) -> Option<(&str, &TypeDef)> {
        self.modules
            .get(in_module)?
            .candidates(qualifier, name)
            .find_map(|module| {
                let def = self.modules.get(module)?.types.get(name)?;
                Some((module, def))
            })
    }
}

fn build_module(root: ParsedModule, source_dirs: &[PathBuf]) -> Result<Module, String> {
    match root.types.get("Model") {
        Some(TypeDef::Custom { params, .. } | TypeDef::Alias { params, .. })
            if params.is_empty() => {}
        Some(_) => return Err("expected type Model without parameters".into()),
        None => return Err("expected type Model or type alias Model".into()),
    }
    let messages = match root.types.get("Msg") {
        Some(TypeDef::Custom { params, variants }) => {
            if !params.is_empty() {
                return Err("expected type Msg without parameters".into());
            }
            variants
                .iter()
                .map(|v| {
                    if v.fields.is_empty() {
                        Ok(v.name.clone())
                    } else {
                        Err(format!(
                            "Msg.{} carries a payload; use a finite nullary constructor",
                            v.name
                        ))
                    }
                })
                .collect::<Result<Vec<_>, _>>()?
        }
        _ => return Err("expected type Msg with nullary constructors".into()),
    };

    let name = root.name.clone();
    let mut modules = BTreeMap::new();
    modules.insert(name.clone(), root);
    load_referenced_modules(&name, source_dirs, &mut modules)?;
    Ok(Module {
        name,
        messages,
        modules,
    })
}

/// Demand-driven loader: walk only type expressions reachable from `Model` and load the
/// local modules needed to resolve them, skipping unrelated views, decoders, and helpers.
fn load_referenced_modules(
    root_name: &str,
    source_dirs: &[PathBuf],
    modules: &mut BTreeMap<String, ParsedModule>,
) -> Result<(), String> {
    let mut visited_types: BTreeSet<(String, String)> = BTreeSet::new();
    let mut missing_modules: BTreeSet<String> = BTreeSet::new();
    let mut worklist: Vec<(String, String)> = vec![(root_name.to_owned(), "Model".to_owned())];

    while let Some((mod_name, ty_name)) = worklist.pop() {
        if !visited_types.insert((mod_name.clone(), ty_name.clone())) {
            continue;
        }
        let mut refs = Vec::new();
        match modules.get(&mod_name).and_then(|m| m.types.get(&ty_name)) {
            Some(TypeDef::Alias { body, .. }) => collect_type_refs(body, &mut refs),
            Some(TypeDef::Custom { variants, .. }) => {
                for v in variants {
                    for field in &v.fields {
                        collect_type_refs(field, &mut refs);
                    }
                }
            }
            None => continue,
        }
        for (qual, ref_name) in refs {
            let candidates: Vec<String> = modules[&mod_name]
                .candidates(qual.as_deref(), &ref_name)
                .map(str::to_owned)
                .collect();
            for target_mod in candidates {
                if !ensure_loaded(&target_mod, source_dirs, modules, &mut missing_modules)? {
                    continue;
                }
                if modules
                    .get(&target_mod)
                    .is_some_and(|m| m.types.contains_key(&ref_name))
                {
                    worklist.push((target_mod, ref_name.clone()));
                    break;
                }
            }
        }
    }
    Ok(())
}

fn ensure_loaded(
    mod_name: &str,
    source_dirs: &[PathBuf],
    modules: &mut BTreeMap<String, ParsedModule>,
    missing: &mut BTreeSet<String>,
) -> Result<bool, String> {
    if modules.contains_key(mod_name) {
        return Ok(true);
    }
    if missing.contains(mod_name) {
        return Ok(false);
    }
    if let Some(loaded) = load_local_module(mod_name, source_dirs)? {
        modules.insert(mod_name.to_owned(), loaded);
        Ok(true)
    } else {
        missing.insert(mod_name.to_owned());
        Ok(false)
    }
}

fn collect_type_refs(expr: &TypeExpr, out: &mut Vec<(Option<String>, String)>) {
    match expr {
        TypeExpr::Named { module, name, args } => {
            if Builtin::parse(module.as_deref(), name).is_none() {
                out.push((module.clone(), name.clone()));
            }
            for arg in args {
                collect_type_refs(arg, out);
            }
        }
        TypeExpr::Tuple(elems) => {
            for elem in elems {
                collect_type_refs(elem, out);
            }
        }
        TypeExpr::Record(fields) => {
            for (_, ty) in fields {
                collect_type_refs(ty, out);
            }
        }
        TypeExpr::Var(_) | TypeExpr::Unit | TypeExpr::ExtensibleRecord | TypeExpr::Function => {}
    }
}

/// `Ok(None)` means the module is not local, such as a package module like `Dict`.
fn load_local_module(
    mod_name: &str,
    source_dirs: &[PathBuf],
) -> Result<Option<ParsedModule>, String> {
    let relative = format!("{}.elm", mod_name.replace('.', "/"));
    for dir in source_dirs {
        let path = dir.join(&relative);
        match fs::read_to_string(&path) {
            Ok(text) => {
                return parse_module(&text, Role::Dependency)
                    .map(Some)
                    .map_err(|e| format!("{}: {e}", path.display()));
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{}: {e}", path.display())),
        }
    }
    Ok(None)
}

fn parse_module(source: &str, role: Role) -> Result<ParsedModule, String> {
    let mut name = None;
    let mut imports = Vec::new();
    let mut types = BTreeMap::new();
    for decl in declarations(source)? {
        match decl.as_slice() {
            ["module", header @ ..] | ["port", "module", header @ ..] => {
                name = Some(module_name(header)?);
            }
            ["import", body @ ..] => imports.extend(parse_import(body)),
            ["type", "alias", ty, body @ ..] if is_upper(ty) => {
                insert_type(&mut types, ty, parse_type_alias(ty, body), role)?;
            }
            ["type", ty, body @ ..] if is_upper(ty) => {
                insert_type(&mut types, ty, parse_custom_type(ty, body), role)?;
            }
            _ => (),
        }
    }
    Ok(ParsedModule {
        name: name.ok_or("expected an Elm module declaration")?,
        imports,
        types,
    })
}

/// Keep declarations this parser understands; only the checked module's own
/// `Model` and `Msg` must parse, since everything else is the Elm compiler's job.
fn insert_type(
    types: &mut BTreeMap<String, TypeDef>,
    ty: &str,
    parsed: Result<TypeDef, String>,
    role: Role,
) -> Result<(), String> {
    match (parsed, role) {
        (Ok(def), Role::Root | Role::Dependency) => {
            types.insert(ty.to_owned(), def);
            Ok(())
        }
        (Err(err), Role::Root) if matches!(ty, "Model" | "Msg") => Err(err),
        (Err(_), Role::Root | Role::Dependency) => Ok(()),
    }
}

fn module_name(header: &[&str]) -> Result<String, String> {
    let end = header
        .iter()
        .position(|s| *s == "exposing")
        .ok_or("missing module exposing list")?;
    dotted_upper(&header[..end]).ok_or_else(|| "invalid Elm module name".into())
}

fn dotted_upper(parts: &[&str]) -> Option<String> {
    if parts.len() % 2 != 1
        || !parts.iter().step_by(2).all(|s| is_upper(s))
        || !parts.iter().skip(1).step_by(2).all(|s| *s == ".")
    {
        return None;
    }
    Some(parts.concat())
}

fn parse_import(body: &[&str]) -> Option<Import> {
    let mut i = 0;
    let mut mod_parts = Vec::new();
    while i < body.len() && is_upper(body[i]) {
        mod_parts.push(body[i]);
        i += 1;
        if body.get(i) == Some(&".") {
            mod_parts.push(".");
            i += 1;
        } else {
            break;
        }
    }
    let module = dotted_upper(&mod_parts)?;
    let mut alias = None;
    if body.get(i) == Some(&"as")
        && let Some(a) = body.get(i + 1)
        && is_upper(a)
    {
        alias = Some((*a).to_owned());
        i += 2;
    }
    let exposing = if body.get(i) == Some(&"exposing") {
        parse_exposing(&body[i + 1..])
    } else {
        Exposing::Named(BTreeSet::new())
    };
    Some(Import {
        module,
        alias,
        exposing,
    })
}

fn parse_exposing(tokens: &[&str]) -> Exposing {
    if tokens == ["(", ".", ".", ")"] {
        return Exposing::All;
    }
    let names: BTreeSet<String> = tokens
        .iter()
        .copied()
        .filter(|tok| is_upper(tok))
        .map(str::to_owned)
        .collect();
    Exposing::Named(names)
}

fn parse_type_alias(ty: &str, body: &[&str]) -> Result<TypeDef, String> {
    let eq = body
        .iter()
        .position(|t| *t == "=")
        .ok_or_else(|| format!("invalid Elm syntax in type alias {ty}: missing '='"))?;
    let params = parse_params(ty, &body[..eq])?;
    let mut parser = TypeParser::new(&body[eq + 1..]);
    let expr = parser.parse_expr()?;
    if !parser.is_eof() {
        return Err(format!("unexpected tokens in type alias {ty}"));
    }
    Ok(TypeDef::Alias { params, body: expr })
}

fn parse_custom_type(ty: &str, body: &[&str]) -> Result<TypeDef, String> {
    let eq = body
        .iter()
        .position(|t| *t == "=")
        .ok_or_else(|| format!("invalid Elm syntax in type {ty}: missing '='"))?;
    let params = parse_params(ty, &body[..eq])?;
    let mut parser = TypeParser::new(&body[eq + 1..]);
    let variants = parser.parse_variants(ty)?;
    Ok(TypeDef::Custom { params, variants })
}

fn parse_params(ty: &str, slice: &[&str]) -> Result<Vec<String>, String> {
    slice
        .iter()
        .map(|p| {
            if is_lower(p) {
                Ok((*p).to_owned())
            } else {
                Err(format!("invalid type parameter {p:?} in type {ty}"))
            }
        })
        .collect()
}

struct TypeParser<'a> {
    tokens: &'a [&'a str],
    pos: usize,
}

impl<'a> TypeParser<'a> {
    fn new(tokens: &'a [&'a str]) -> Self {
        Self { tokens, pos: 0 }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.tokens.len()
    }

    fn peek(&self) -> Option<&'a str> {
        self.tokens.get(self.pos).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<&'a str> {
        self.tokens.get(self.pos + offset).copied()
    }

    fn bump(&mut self) -> Option<&'a str> {
        let tok = self.peek()?;
        self.pos += 1;
        Some(tok)
    }

    fn expect(&mut self, expected: &str) -> Result<(), String> {
        match self.bump() {
            Some(tok) if tok == expected => Ok(()),
            other => Err(format!("expected {expected:?} in Elm type, got {other:?}")),
        }
    }

    fn parse_variants(&mut self, ty: &str) -> Result<Vec<Variant>, String> {
        let mut variants = Vec::new();
        loop {
            let Some(name) = self.bump().filter(|n| is_upper(n)) else {
                return Err(format!(
                    "invalid Elm syntax in type {ty}: expected a constructor"
                ));
            };
            let mut fields = Vec::new();
            while !self.is_eof() && self.peek() != Some("|") {
                fields.push(self.parse_atom()?);
            }
            variants.push(Variant {
                name: name.to_owned(),
                fields,
            });
            if self.peek() == Some("|") {
                self.pos += 1;
            } else {
                return Ok(variants);
            }
        }
    }

    fn parse_expr(&mut self) -> Result<TypeExpr, String> {
        let first = self.parse_app()?;
        if self.peek() == Some("-") && self.peek_at(1) == Some(">") {
            self.pos += 2;
            let _ = self.parse_expr()?;
            return Ok(TypeExpr::Function);
        }
        Ok(first)
    }

    fn parse_app(&mut self) -> Result<TypeExpr, String> {
        let head = self.parse_atom()?;
        if let TypeExpr::Named { module, name, .. } = head {
            let mut args = Vec::new();
            while self.starts_atom() {
                args.push(self.parse_atom()?);
            }
            return Ok(TypeExpr::Named { module, name, args });
        }
        Ok(head)
    }

    fn starts_atom(&self) -> bool {
        matches!(self.peek(), Some("(" | "{"))
            || self.peek().is_some_and(|t| is_upper(t) || is_lower(t))
    }

    fn parse_atom(&mut self) -> Result<TypeExpr, String> {
        match self.peek() {
            Some("(") => self.parse_paren_or_tuple(),
            Some("{") => self.parse_record(),
            Some(tok) if is_upper(tok) => Ok(self.parse_named()),
            Some(tok) if is_lower(tok) => {
                self.pos += 1;
                Ok(TypeExpr::Var(tok.to_owned()))
            }
            other => Err(format!("unexpected token {other:?} in Elm type")),
        }
    }

    fn parse_named(&mut self) -> TypeExpr {
        let mut segments = Vec::new();
        while let Some(tok) = self.peek()
            && is_upper(tok)
        {
            segments.push(tok);
            self.pos += 1;
            if self.peek() == Some(".") && self.peek_at(1).is_some_and(is_upper) {
                self.pos += 1;
            } else {
                break;
            }
        }
        let name = segments.pop().unwrap_or_default().to_owned();
        let module = if segments.is_empty() {
            None
        } else {
            Some(segments.join("."))
        };
        TypeExpr::Named {
            module,
            name,
            args: Vec::new(),
        }
    }

    fn parse_paren_or_tuple(&mut self) -> Result<TypeExpr, String> {
        self.expect("(")?;
        if self.peek() == Some(")") {
            self.pos += 1;
            return Ok(TypeExpr::Unit);
        }
        let first = self.parse_expr()?;
        if self.peek() == Some(")") {
            self.pos += 1;
            return Ok(first);
        }
        let mut items = vec![first];
        while self.peek() == Some(",") {
            self.pos += 1;
            items.push(self.parse_expr()?);
        }
        self.expect(")")?;
        Ok(TypeExpr::Tuple(items))
    }

    fn parse_record(&mut self) -> Result<TypeExpr, String> {
        self.expect("{")?;
        if self.peek() == Some("}") {
            self.pos += 1;
            return Ok(TypeExpr::Record(Vec::new()));
        }
        let extensible = self.peek().is_some_and(is_lower) && self.peek_at(1) == Some("|");
        if extensible {
            self.pos += 2;
        }
        let mut fields = Vec::new();
        loop {
            let Some(field) = self.bump() else {
                return Err("unterminated Elm record type".into());
            };
            if !is_lower(field) {
                return Err(format!("invalid record field name {field:?}"));
            }
            self.expect(":")?;
            let ty = self.parse_expr()?;
            fields.push((field.to_owned(), ty));
            if self.peek() == Some(",") {
                self.pos += 1;
            } else {
                break;
            }
        }
        self.expect("}")?;
        if extensible {
            Ok(TypeExpr::ExtensibleRecord)
        } else {
            Ok(TypeExpr::Record(fields))
        }
    }
}

fn is_upper(s: &str) -> bool {
    is_ident(s, char::is_uppercase)
}

fn is_lower(s: &str) -> bool {
    is_ident(s, char::is_lowercase)
}

fn is_ident(s: &str, first: fn(char) -> bool) -> bool {
    let mut chars = s.chars();
    chars.next().is_some_and(first) && chars.all(|c| c.is_alphanumeric() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::{Module, TypeDef, TypeExpr};

    #[test]
    fn reads_only_real_declarations() {
        let module = Module::parse_source(
            r#"module Pets.Game exposing (..)
{- type Msg = No | {- nested -} Impossible -}
notes = """dog
 type Msg = StillNotIt
type Msg = Wrong
"""
type Model = Egg
type Msg
    = Tick {- not | Fake -}
    | Feed -- no more
"#,
        )
        .unwrap();
        assert_eq!(module.name, "Pets.Game");
        assert_eq!(module.messages, ["Tick", "Feed"]);
    }

    #[test]
    fn parses_algebraic_data_types_and_record_aliases() {
        let module = Module::parse_source(
            "module Pet exposing (..)
type Hunger = Full | Peckish | Starving
type Speech = Quiet | Thinking
type Model = Egg | Alive Hunger Speech | Gone
type Msg = Tick | Feed
",
        )
        .unwrap();
        let TypeDef::Custom { variants, .. } = module.model_def() else {
            panic!("expected custom type");
        };
        assert_eq!(variants.len(), 3);
        assert_eq!(variants[1].name, "Alive");
        assert_eq!(variants[1].fields.len(), 2);

        let record_mod = Module::parse_source(
            "module Search exposing (..)
type alias Model = { query : String, results : List ( Int, Bool ) }
type Msg = Clear
",
        )
        .unwrap();
        let TypeDef::Alias { body, .. } = record_mod.model_def() else {
            panic!("expected type alias");
        };
        assert!(matches!(body, TypeExpr::Record(fields) if fields.len() == 2));
    }

    #[test]
    fn parses_extensible_record_inside_custom_type_without_splitting_on_bar() {
        let module = Module::parse_source(
            "module Ext exposing (..)
type Helper a = Wrap { a | x : Int } | Empty
type Model = Ok
type Msg = Go
",
        )
        .unwrap();
        let TypeDef::Custom { variants, .. } = &module.modules["Ext"].types["Helper"] else {
            panic!("expected custom type");
        };
        assert_eq!(variants.len(), 2);
        assert_eq!(variants[0].name, "Wrap");
        assert_eq!(variants[0].fields, [TypeExpr::ExtensibleRecord]);
        assert_eq!(variants[1].name, "Empty");
    }

    #[test]
    fn a_payload_cannot_disappear_from_the_input_domain() {
        let module =
            "module Pet exposing (..)\n\ntype Model = Egg\n\ntype Msg = Tick | Reply String\n";
        assert!(
            Module::parse_source(module)
                .unwrap_err()
                .contains("Msg.Reply carries a payload")
        );
    }

    #[test]
    fn an_incomplete_declaration_cannot_supply_the_input_domain() {
        let module = "module Pet exposing (..)\n\ntype Model = Egg\n\ntype Msg = Tick |\n";
        assert!(
            Module::parse_source(module)
                .unwrap_err()
                .contains("invalid Elm syntax")
        );
    }
}
