//! Traduction d'un programme moderne contrôlé en Rust, que `rustc` transforme en exécutable.
//!
//! Une règle devient une fonction, une forme une structure, un choix une énumération. Le Rust
//! produit n'a aucun code `unsafe` : si la traduction se trompait sur une possession ou un
//! emprunt, `rustc` refuserait le programme au lieu de produire un exécutable faux. Les
//! contrôles de NOVA (débordement, case absente, division) restent tous dans le programme.

mod body;
mod operations;
mod values;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use super::fusion::Events;
use super::syntax::Place;
use super::typed::{Kind as Value, Program, Role, Rule, Statement};
use super::types::{Kind, Ty, Types, Variant};
use body::Body;

/// Un fichier du programme produit.
pub struct Produced {
    pub name: &'static str,
    pub text: String,
}

/// Façon de traduire un programme. Aucune ne change ses réponses.
#[derive(Clone, Copy, Debug, Default)]
pub struct Manner {
    /// Garde un parcours pour chaque étape d'une chaîne, au lieu de les réunir.
    pub is_simple: bool,
    /// Compte ce que coûtent les textes, et le montre à la fin sur la sortie d'erreur.
    pub is_counted: bool,
}

const SUPPORT: [(&str, &str); 7] = [
    ("counts.rs", include_str!("../counts.rs")),
    ("host.rs", include_str!("../host.rs")),
    ("platform.rs", include_str!("../platform.rs")),
    ("runtime.rs", include_str!("../runtime.rs")),
    ("services.rs", include_str!("../services.rs")),
    ("support.rs", include_str!("../support.rs")),
    ("texts.rs", include_str!("../texts.rs")),
];

/// Rust équivalent à ce programme. `main` est le nom du fichier principal, tel que ses fautes
/// le montreront.
pub fn translate(program: &Program, main: &str, manner: Manner) -> Vec<Produced> {
    let events = (!manner.is_simple).then(|| Events::new(program));
    let mut emitter = Emitter::new(program, consumed(program, events.as_ref()), events.as_ref());
    let mut rules = Body::informed(&mut emitter, None, 0).script();
    // Chaque partie peut en demander d'autres. Une règle que rien n'appelle n'est pas produite.
    while let Some(work) = emitter.waiting.pop() {
        match work {
            Work::Rule(rank, owned) => {
                rules += &Body::informed(&mut emitter, Some(rank), owned).function();
            }
            Work::Define(ty) => emitter.define(ty),
            Work::Write(ty) => emitter.write_function(ty),
            Work::Constant(rank) => {
                let text = Body::informed(&mut emitter, None, 0).constant(rank);
                emitter.definitions += &text;
            }
        }
    }

    let mut text = format!("//! Produit par « nova build » depuis {main}.\n");
    text += "#![forbid(unsafe_code)]\n#![allow(warnings)]\n\n";
    for (name, _) in SUPPORT {
        let _ = writeln!(text, "mod {};", name.trim_end_matches(".rs"));
    }
    text += "\nuse std::collections::VecDeque;\n\n";
    text += "use crate::runtime::{self as rt, Key, Table, mix};\n";
    text += "use crate::support::*;\nuse crate::texts::*;\n\n";
    let _ = write!(
        text,
        "static FILES: [&str; {}] = [",
        program.files.len() + 1
    );
    for (rank, path) in program.files.iter().enumerate() {
        let _ = write!(text, "{:?}, ", if rank == 0 { main } else { path });
    }
    text += "\"library.nova\"];\n";
    let _ = write!(text, "static SITES: [Site; {}] = [", emitter.sites.len());
    for (file, line, column) in &emitter.sites {
        let _ = write!(text, "({file}, {line}, {column}), ");
    }
    text += "];\n\n";
    text += &emitter.definitions;
    text += &rules;
    text += "pub fn main() {\n    crate::platform::run(script);\n}\n";

    let mut sources = vec![Produced {
        name: "main.rs",
        text,
    }];
    sources.extend(SUPPORT.map(|(name, text)| Produced {
        name,
        text: match manner.is_counted {
            true => text.replace("IS_ON: bool = false", "IS_ON: bool = true"),
            false => text.to_string(),
        },
    }));
    sources
}

/// Règles qui peuvent mener à une règle récursive : elles transmettent la profondeur.
fn with_depth(program: &Program) -> Vec<bool> {
    let rules = &program.rules;
    let mut has_depth: Vec<bool> = rules.iter().map(|rule| rule.is_recursive).collect();
    loop {
        let reaches = |rank: usize| rules[rank].called().iter().any(|one| has_depth[*one]);
        let found: Vec<usize> = (0..rules.len())
            .filter(|rank| !has_depth[*rank] && reaches(*rank))
            .collect();
        if found.is_empty() {
            return has_depth;
        }
        for rank in found {
            has_depth[rank] = true;
        }
    }
}

/// Règles dont le corps prend la place de l'appel : celles de la bibliothèque, toutes petites, et
/// celles qui ne sont appelées qu'à un endroit. Une règle récursive garde sa propre place sur la pile.
fn placed_inside(program: &Program, has_depth: &[bool]) -> Vec<bool> {
    let mut calls = vec![0; program.rules.len()];
    for rule in program.rules.iter().chain([&program.script]) {
        for called in rule.called() {
            calls[called] += 1;
        }
    }
    let rules = program.rules.iter().enumerate();
    let is_placed = |(rank, rule): (usize, &Rule)| {
        !has_depth[rank] && (calls[rank] == 1 || program.is_common(rule.place))
    };
    rules.map(is_placed).collect()
}

/// Pour chaque règle, les valeurs qu'elle garde ou rend : mieux vaut les lui donner que les lui
/// prêter. Une règle peut en transmettre à une autre, d'où plusieurs passages.
fn consumed(program: &Program, events: Option<&Events<'_>>) -> Vec<u32> {
    let mut consumed = vec![0; program.rules.len()];
    for _ in 0..8 {
        let mut emitter = Emitter::new(program, consumed.clone(), events);
        let ranks = 0..program.rules.len();
        let next: Vec<u32> = ranks
            .map(|rank| Body::consumed(&mut emitter, rank))
            .collect();
        if next == consumed {
            break;
        }
        consumed = next;
    }
    consumed
}

/// Partie du programme demandée par une autre.
#[derive(Clone, Copy)]
enum Work {
    /// Une règle, et les valeurs qu'elle reçoit en propre.
    Rule(usize, u32),
    Define(Ty),
    Write(Ty),
    Constant(usize),
}

struct Emitter<'p> {
    program: &'p Program,
    /// Vrai pour une règle qui reçoit la profondeur des règles récursives en cours.
    has_depth: Vec<bool>,
    /// Vrai pour une règle dont le corps prend la place de l'appel.
    is_inside: Vec<bool>,
    /// Voir la fonction du même nom.
    consumed: Vec<u32>,
    /// Ce que chaque règle fait de visible, pour réunir des parcours. Rien si ce n'est pas demandé.
    events: Option<&'p Events<'p>>,
    /// Règles déjà produites ou demandées, avec les valeurs qu'elles reçoivent en propre.
    called: BTreeSet<(usize, u32)>,
    sites: Vec<(u16, u32, u32)>,
    ranks: BTreeMap<(u16, u32, u32), usize>,
    /// Types déjà définis, ou demandés.
    used: BTreeSet<Ty>,
    /// Types dont la fonction d'écriture est produite, ou demandée.
    written: BTreeSet<Ty>,
    /// Constantes déjà produites, ou demandées.
    constants: BTreeSet<usize>,
    waiting: Vec<Work>,
    definitions: String,
}

impl<'p> Emitter<'p> {
    fn new(program: &'p Program, consumed: Vec<u32>, events: Option<&'p Events<'p>>) -> Self {
        let has_depth = with_depth(program);
        Emitter {
            program,
            is_inside: placed_inside(program, &has_depth),
            has_depth,
            consumed,
            events,
            called: BTreeSet::new(),
            sites: Vec::new(),
            ranks: BTreeMap::new(),
            used: BTreeSet::new(),
            waiting: Vec::new(),
            written: BTreeSet::new(),
            constants: BTreeSet::new(),
            definitions: String::new(),
        }
    }

    fn types(&self) -> &'p Types {
        &self.program.types
    }

    /// Vrai pour une règle du langage : ses fautes se montrent là où le programme l'appelle.
    fn is_library(&self, rank: usize) -> bool {
        self.program.is_library(self.program.rules[rank].place)
    }

    /// Rang d'un endroit où une faute peut arriver.
    fn site(&mut self, place: Place) -> usize {
        let position = place.position;
        let key = (position.file, position.line, position.column);
        *self.ranks.entry(key).or_insert_with(|| {
            self.sites.push(key);
            self.sites.len() - 1
        })
    }

    /// Nom de la fonction Rust d'une règle. Il finit par « _r » et un rang, celui d'une variable
    /// par « _ » et un rang : aucun ne peut être confondu avec l'autre, avec un mot de Rust ou avec
    /// un nom de la traduction.
    fn rule_name(&self, rank: usize, owned: u32) -> String {
        let name = &self.program.rules[rank].name;
        match owned {
            0 => format!("{name}_r{rank}"),
            _ => format!("{name}_r{rank}m{owned}"),
        }
    }

    /// De même, et demande sa production.
    fn rule(&mut self, rank: usize, owned: u32) -> String {
        if self.called.insert((rank, owned)) {
            self.waiting.push(Work::Rule(rank, owned));
        }
        self.rule_name(rank, owned)
    }

    /// Nom d'une constante composée, qui est produite.
    fn constant(&mut self, rank: usize) -> String {
        if self.constants.insert(rank) {
            self.waiting.push(Work::Constant(rank));
        }
        format!("C{rank}")
    }

    /// Vrai si ce type se copie sans rien coûter. Il se transmet alors par valeur.
    fn is_scalar(&self, ty: Ty) -> bool {
        self.types().is_scalar(ty)
    }

    // --- Types ---

    /// Type Rust d'une valeur gardée.
    fn type_name(&mut self, ty: Ty) -> String {
        match self.types().kind(ty) {
            Kind::Int => "i64".to_string(),
            Kind::Real => "f64".to_string(),
            Kind::Bool => "bool".to_string(),
            Kind::Text => "Text<'static>".to_string(),
            Kind::Byte => "u8".to_string(),
            Kind::Nat16 => "u16".to_string(),
            Kind::Nat32 => "u32".to_string(),
            Kind::Real32 => "f32".to_string(),
            Kind::Range => "Span".to_string(),
            Kind::Nothing | Kind::Unknown => "()".to_string(),
            Kind::Stream(_) => "Stream".to_string(),
            Kind::List(one) => format!("Vec<{}>", self.type_name(*one)),
            Kind::Queue(one) => format!("VecDeque<{}>", self.type_name(*one)),
            Kind::Set(one) => format!("Table<{}, ()>", self.type_name(*one)),
            Kind::Map(key, value) => {
                format!(
                    "Table<{}, {}>",
                    self.type_name(*key),
                    self.type_name(*value)
                )
            }
            Kind::Data(Types::OUTCOME, parts) => {
                let (value, reason) = (self.type_name(parts[0]), self.type_name(parts[1]));
                format!("Result<{value}, {reason}>")
            }
            Kind::Data(Types::ROW, _) => "Read<'static>".to_string(),
            Kind::Data(0 | Types::READING, parts) => {
                format!("Option<{}>", self.type_name(parts[0]))
            }
            Kind::Data(..) => {
                if self.used.insert(ty) {
                    self.waiting.push(Work::Define(ty));
                }
                format!("D{}", ty.rank())
            }
            Kind::Action(..) | Kind::Parameter(_) => {
                unreachable!("une action n'est jamais gardée")
            }
        }
    }

    /// Type Rust d'une valeur reçue.
    fn received(&mut self, ty: Ty, role: Role, is_recursive: bool) -> String {
        if let Kind::Action(parameters, result) = self.types().kind(ty) {
            let parameters: Vec<String> = parameters
                .iter()
                .map(|one| self.received(*one, Role::View, false))
                .collect();
            // Une règle récursive a une seule version : son action y passe par une référence.
            let kind = if is_recursive { "dyn" } else { "impl" };
            let result = self.type_name(*result);
            return format!("&{kind} Fn({}) -> {result}", parameters.join(", "));
        }
        let name = self.type_name(ty);
        match role {
            Role::Exclusive => format!("&mut {name}"),
            Role::Owned { .. } => name,
            _ if self.is_scalar(ty) => name,
            _ => format!("&{name}"),
        }
    }

    fn variants(&self, ty: Ty) -> &'p [Variant] {
        &self.program.members[ty.rank()]
    }

    /// Motif ou construction d'un cas, avec ces valeurs.
    fn case(&self, ty: Ty, rank: usize, values: &[String]) -> String {
        let name = match (self.types().kind(ty), rank) {
            (Kind::Data(Types::OUTCOME, _), 0) => "Ok".to_string(),
            (Kind::Data(Types::OUTCOME, _), _) => "Err".to_string(),
            (Kind::Data(Types::ROW, _), 0) => "Read::Line".to_string(),
            (Kind::Data(Types::ROW, _), 1) => "Read::Broken".to_string(),
            (Kind::Data(Types::ROW, _), _) => "Read::Unreadable".to_string(),
            (Kind::Data(0 | Types::READING, _), 0) => "Some".to_string(),
            (Kind::Data(0 | Types::READING, _), _) => "None".to_string(),
            _ => format!("D{}::V{rank}", ty.rank()),
        };
        match values {
            [] => name,
            values => format!("{name}({})", values.join(", ")),
        }
    }

    fn is_shape(&self, ty: Ty) -> bool {
        self.types()
            .data(ty)
            .is_some_and(|(_, one, _)| one.is_shape)
    }

    /// Vrai si une valeur de ce type peut servir de clé : elle ne contient aucun réel.
    fn is_key(&self, ty: Ty, open: &mut Vec<Ty>) -> bool {
        if open.contains(&ty) {
            return true;
        }
        open.push(ty);
        let is_key = match self.types().kind(ty) {
            Kind::Real | Kind::Real32 | Kind::Map(..) | Kind::Set(_) | Kind::Action(..) => false,
            Kind::Data(..) => {
                let mut fields = self.variants(ty).iter().flat_map(|one| &one.fields);
                fields.all(|one| self.is_key(one.ty, open))
            }
            _ => {
                let mut parts = self.types().parts(ty).into_iter();
                parts.all(|one| self.is_key(one, open))
            }
        };
        open.pop();
        is_key
    }

    /// Structure d'une forme ou énumération d'un choix.
    fn define(&mut self, ty: Ty) {
        let name = format!("D{}", ty.rank());
        let variants = self.variants(ty);
        let fields = |variant: &Variant| variant.fields.iter().map(|one| one.ty).collect();
        let types: Vec<Vec<Ty>> = variants.iter().map(fields).collect();
        let is_small = types.iter().flatten().all(|one| self.is_scalar(*one));
        let is_key = self.is_key(ty, &mut Vec::new());
        let mut text = "#[derive(Clone, Debug, PartialEq".to_string();
        text += if is_small { ", Copy" } else { "" };
        text += if is_key { ", Eq" } else { "" };
        text += ")]\n";
        if self.is_shape(ty) {
            let _ = writeln!(text, "struct {name} {{");
            for (rank, field) in types[0].iter().enumerate() {
                let _ = writeln!(text, "    f{rank}: {},", self.type_name(*field));
            }
        } else {
            let _ = writeln!(text, "enum {name} {{");
            for (rank, fields) in types.iter().enumerate() {
                let fields: Vec<String> = fields.iter().map(|one| self.type_name(*one)).collect();
                let _ = match fields[..] {
                    [] => writeln!(text, "    V{rank},"),
                    _ => writeln!(text, "    V{rank}({}),", fields.join(", ")),
                };
            }
        }
        text += "}\n\n";
        if is_key {
            let _ = write!(
                text,
                "impl Key for {name} {{\n    fn hash(&self) -> u64 {{\n"
            );
            if self.is_shape(ty) {
                text += "        let mut hash = 7;\n";
                for rank in 0..types[0].len() {
                    let _ = writeln!(text, "        hash = mix(hash, self.f{rank}.hash());");
                }
                text += "        hash\n";
            } else {
                text += "        match self {\n";
                for (rank, fields) in types.iter().enumerate() {
                    let names: Vec<String> =
                        (0..fields.len()).map(|one| format!("a{one}")).collect();
                    let mut hash = format!("{}", rank + 8);
                    for name in &names {
                        hash = format!("mix({hash}, {name}.hash())");
                    }
                    let _ = writeln!(
                        text,
                        "            {} => {hash},",
                        self.case(ty, rank, &names)
                    );
                }
                text += "        }\n";
            }
            text += "    }\n}\n\n";
        }
        self.definitions += &text;
    }

    // --- Écriture des valeurs ---

    /// Nom de la fonction qui écrit une valeur de ce type : `fn(&T, u8, &mut String)`.
    fn writer(&mut self, ty: Ty) -> String {
        let known = match self.types().kind(ty) {
            Kind::Int => "write_int",
            Kind::Real => "write_real",
            Kind::Bool => "write_bool",
            Kind::Text => "write_text",
            Kind::Byte => "write_byte",
            Kind::Nat16 => "write_nat16",
            Kind::Nat32 => "write_nat32",
            Kind::Real32 => "write_real32",
            Kind::Range => "write_span",
            _ => {
                if self.written.insert(ty) {
                    self.waiting.push(Work::Write(ty));
                }
                return format!("write{}", ty.rank());
            }
        };
        known.to_string()
    }

    fn write_function(&mut self, ty: Ty) {
        let kind = self.type_name(ty);
        let mut text = format!(
            "fn write{}(value: &{kind}, within: u8, target: &mut String) {{\n",
            ty.rank()
        );
        match self.types().kind(ty) {
            Kind::List(one) => {
                let one = self.writer(*one);
                let _ = writeln!(
                    text,
                    "    write_series(\"[\", value.iter(), {one}, target);"
                );
            }
            Kind::Queue(one) => {
                let one = self.writer(*one);
                let _ = writeln!(
                    text,
                    "    write_series(\"queue [\", value.iter(), {one}, target);"
                );
            }
            Kind::Set(one) => {
                let one = self.writer(*one);
                let values = "value.iter().map(|(one, _)| one)";
                let _ = writeln!(
                    text,
                    "    write_series(\"set [\", {values}, {one}, target);"
                );
            }
            Kind::Map(key, one) => {
                let (key, one) = (self.writer(*key), self.writer(*one));
                let _ = writeln!(text, "    write_pairs(value, {key}, {one}, target);");
            }
            _ => self.write_data(ty, &mut text),
        }
        text += "}\n\n";
        self.definitions += &text;
    }

    /// Une forme s'écrit `Body at x = 1.0, speed = 2.0`, un cas `received 1, 40`.
    fn write_data(&mut self, ty: Ty, text: &mut String) {
        let is_shape = self.is_shape(ty);
        *text += "    match value {\n";
        for (rank, variant) in self.variants(ty).iter().enumerate() {
            let names: Vec<String> = (0..variant.fields.len())
                .map(|one| format!("a{one}"))
                .collect();
            let pattern = match is_shape {
                true => {
                    let fields = names.iter().enumerate();
                    let fields: Vec<String> = fields
                        .map(|(rank, name)| format!("f{rank}: {name}"))
                        .collect();
                    format!("D{} {{ {} }}", ty.rank(), fields.join(", "))
                }
                false => self.case(ty, rank, &names),
            };
            let _ = writeln!(text, "        {pattern} => {{");
            if names.is_empty() {
                let _ = writeln!(text, "            target.push_str({:?});", &*variant.name);
            } else {
                // Voir `Within` dans `value.rs`.
                let least = if names.len() > 1 || is_shape { 1 } else { 2 };
                let _ = writeln!(
                    text,
                    "            if within >= {least} {{ target.push('('); }}"
                );
                let mut before = variant.name.to_string();
                for (rank, (name, field)) in names.iter().zip(&variant.fields).enumerate() {
                    before += match (rank, is_shape) {
                        (0, true) => " at ",
                        (0, false) => " ",
                        _ => ", ",
                    };
                    if is_shape {
                        before += &format!("{} = ", field.name);
                    }
                    let writer = self.writer(field.ty);
                    let _ = writeln!(text, "            target.push_str({before:?});");
                    let _ = writeln!(text, "            {writer}({name}, 2, target);");
                    before.clear();
                }
                let _ = writeln!(
                    text,
                    "            if within >= {least} {{ target.push(')'); }}"
                );
            }
            *text += "        }\n";
        }
        *text += "    }\n";
    }
}

/// Nombre de fois où une variable apparaît dans un calcul.
fn occurrences(value: &super::typed::Expression, local: usize) -> usize {
    let mut count = 0;
    value.visit(&mut |one| {
        let is_same = match one.kind {
            Value::Local(found) | Value::Action(found) | Value::Invoke(found, _) => found == local,
            _ => false,
        };
        count += usize::from(is_same);
    });
    count
}

/// Vrai si ce calcul peut finir la règle avant d'avoir donné sa valeur.
fn can_leave(value: &super::typed::Expression) -> bool {
    let mut can = false;
    value.visit(&mut |one| can |= matches!(one.kind, Value::Try(_)));
    can
}

/// De même pour chaque variable d'une règle.
fn count_uses(body: &[Statement], locals: usize) -> Vec<usize> {
    let mut uses = vec![0; locals];
    for statement in body {
        statement.visit(&mut |one| {
            if let Value::Local(local) | Value::Action(local) | Value::Invoke(local, _) = one.kind {
                uses[local] += 1;
            }
        });
    }
    uses
}
