//! Noms et types de l'édition moderne. Le résultat ne contient plus rien à deviner.
//!
//! Chaque règle générique est contrôlée une fois par combinaison de types employée. Une faute
//! ne bloque pas les autres : ce qu'elle rend inconnu convient ensuite partout.

mod access;
mod calls;
mod statements;
mod values;

use std::collections::BTreeMap;
use std::rc::Rc;

use super::lexer::MAX_ERRORS;
use super::library::{self, Primitive};
use super::syntax::{self, Place, TypeKind, Unit, Word};
use super::typed::{self, Expression, Program};
use super::types::{Definition, Field, Kind, Ty, Types, Variant};
use crate::diagnostic::{Code, Diagnostic, Position};

/// Un fichier du programme et ce qu'il emploie.
pub(crate) struct File<'u> {
    pub unit: &'u Unit,
    /// Chemin montré dans les messages.
    pub path: String,
    /// Rang du fichier que désigne chaque ligne `bring`.
    pub modules: Vec<usize>,
    /// Contenu de chaque fichier embarqué.
    pub texts: Vec<Rc<str>>,
}

/// Le fichier principal, puis ses modules. `library` contient les règles écrites en NOVA et
/// `primitives` la signature de chaque opération des moteurs, avec son module.
pub(crate) fn check(
    files: Vec<File<'_>>,
    library: &Unit,
    primitives: &[(&'static str, Unit, Primitive)],
) -> Result<Program, Vec<Diagnostic>> {
    let library = File {
        unit: library,
        path: "library.nova".to_string(),
        modules: Vec::new(),
        texts: Vec::new(),
    };
    let script = files[0].unit;
    let mut checker = Checker {
        types: Types::new(),
        scopes: Vec::new(),
        signatures: Vec::new(),
        library: BTreeMap::new(),
        constants: Vec::new(),
        rules: Vec::new(),
        instances: BTreeMap::new(),
        pending: Vec::new(),
        errors: Vec::new(),
    };
    let last = files.len();
    checker.declare(files.into_iter().chain([library]).collect());
    checker.declare_primitives(primitives);
    checker.declare_library(last);
    let script = checker.script(script);
    checker.instantiate_plain_rules(last);
    while let Some(instance) = checker.pending.pop() {
        checker.check_rule(instance);
    }
    checker.finish(script)
}

pub(super) struct Checker<'u> {
    types: Types,
    /// Un par fichier, puis celui de la bibliothèque.
    scopes: Vec<Scope<'u>>,
    signatures: Vec<Signature<'u>>,
    /// Opérations du langage, sous leur nom complet, comme `show` ou `console.lines`.
    library: BTreeMap<String, Vec<usize>>,
    /// Voir `Program::constants`.
    constants: Vec<Expression>,
    /// Une par règle et par combinaison de types.
    rules: Vec<Option<typed::Rule>>,
    instances: BTreeMap<(usize, Vec<Ty>), usize>,
    pending: Vec<Instance>,
    errors: Vec<Diagnostic>,
}

struct Instance {
    rank: usize,
    signature: usize,
    arguments: Vec<Ty>,
}

/// Ce que déclare un fichier.
struct Scope<'u> {
    unit: &'u Unit,
    path: String,
    modules: BTreeMap<Rc<str>, usize>,
    types: BTreeMap<Rc<str>, usize>,
    constants: BTreeMap<Rc<str>, Expression>,
    operations: BTreeMap<Rc<str>, Vec<usize>>,
}

/// Ce qu'il faut savoir d'une opération pour l'appeler.
#[derive(Clone)]
struct Signature<'u> {
    name: Rc<str>,
    file: usize,
    receiver: Option<Ty>,
    /// Vrai si la valeur reçue est changée sur place.
    is_state: bool,
    parameters: Vec<(Rc<str>, Ty)>,
    result: Ty,
    /// Types au choix de l'appelant.
    type_names: Vec<Rc<str>>,
    source: Source<'u>,
}

#[derive(Clone, Copy)]
enum Source<'u> {
    Rule(&'u syntax::Rule),
    Primitive(Primitive),
}

/// Noms de types connus à un endroit, en plus de ceux du fichier.
#[derive(Default)]
struct TypeNames {
    names: Vec<(Rc<str>, Ty)>,
    /// Vrai si `any T` peut en ajouter un.
    can_grow: bool,
}

/// Exemplaires d'une même règle générique.
const MAX_INSTANCES: usize = 1000;

impl<'u> Checker<'u> {
    fn fail(&mut self, place: Place, code: Code, message: impl Into<String>) {
        self.errors.push(place.error(code, message));
    }

    fn fail_with(&mut self, place: Place, code: Code, message: impl Into<String>, help: &str) {
        self.errors.push(place.error(code, message).with_help(help));
    }

    // --- Déclarations ---

    fn declare(&mut self, files: Vec<File<'u>>) {
        for file in files {
            let mut scope = Scope {
                unit: file.unit,
                path: file.path,
                modules: BTreeMap::new(),
                types: BTreeMap::new(),
                constants: BTreeMap::new(),
                operations: BTreeMap::new(),
            };
            for (bring, rank) in file.unit.brings.iter().zip(file.modules) {
                let name = bring.name();
                if scope.modules.insert(name.text.clone(), rank).is_some() {
                    let message = format!("deux modules se nomment « {} »", name.text);
                    self.fail(name.place, Code::DuplicateName, message);
                }
            }
            let shapes = file.unit.shapes.iter();
            let shapes = shapes.map(|one| (&one.name, one.parameters.len(), true));
            let choices = file.unit.choices.iter();
            let choices = choices.map(|one| (&one.name, one.parameters.len(), false));
            for (name, parameters, is_shape) in shapes.chain(choices) {
                let rank = self.types.definitions.len();
                self.types.definitions.push(Definition {
                    name: name.text.clone(),
                    place: Some(name.place),
                    parameters,
                    is_shape,
                    variants: Vec::new(),
                });
                if let Some(first) = scope.types.insert(name.text.clone(), rank) {
                    let first = self.types.definitions[first].place;
                    self.duplicate(name, first);
                }
            }
            for (embed, text) in file.unit.embeds.iter().zip(file.texts) {
                let content = Expression {
                    kind: typed::Kind::Text(text),
                    ty: Ty::TEXT,
                    place: embed.place,
                };
                let name = &embed.name;
                if scope.constants.insert(name.text.clone(), content).is_some() {
                    let message = format!("la constante « {} » existe déjà", name.text);
                    self.fail(name.place, Code::DuplicateName, message);
                }
            }
            self.scopes.push(scope);
        }
        for file in 0..self.scopes.len() {
            self.declare_types(file);
        }
        self.refuse_infinite_types();
        for file in self.leaves_first() {
            self.declare_constants(file);
        }
        for file in 0..self.scopes.len() {
            for rule in &self.scopes[file].unit.rules {
                self.declare_rule(file, rule);
            }
        }
    }

    /// Chaque fichier après ceux qu'il amène : ses constantes peuvent employer les leurs.
    fn leaves_first(&self) -> Vec<usize> {
        fn visit(scopes: &[Scope<'_>], file: usize, order: &mut Vec<usize>) {
            for module in scopes[file].modules.values() {
                if !order.contains(module) {
                    visit(scopes, *module, order);
                }
            }
            order.push(file);
        }
        let mut order = Vec::new();
        for file in 0..self.scopes.len() {
            if !order.contains(&file) {
                visit(&self.scopes, file, &mut order);
            }
        }
        order
    }

    fn duplicate(&mut self, name: &Word, first: Option<Place>) {
        let line = first.map_or(0, |place| place.position.line);
        let message = format!("« {} » existe déjà, ligne {line}", name.text);
        self.fail(name.place, Code::DuplicateName, message);
    }

    /// Champs de chaque forme et de chaque choix.
    fn declare_types(&mut self, file: usize) {
        let unit = self.scopes[file].unit;
        let own = |checker: &Self, name: &Word| checker.scopes[file].types.get(&name.text).copied();
        for shape in &unit.shapes {
            let variant = Variant {
                name: shape.name.text.clone(),
                fields: self.declare_fields(file, &shape.parameters, &shape.fields),
            };
            if let Some(rank) = own(self, &shape.name) {
                self.types.definitions[rank].variants = vec![variant];
            }
        }
        for choice in &unit.choices {
            let mut variants: Vec<Variant> = Vec::new();
            for variant in &choice.variants {
                let name = &variant.name;
                if variants.iter().any(|known| known.name == name.text) {
                    let message = format!("la variante « {} » est écrite deux fois", name.text);
                    self.fail(name.place, Code::DuplicateName, message);
                }
                variants.push(Variant {
                    name: name.text.clone(),
                    fields: self.declare_fields(file, &choice.parameters, &variant.fields),
                });
            }
            if let Some(rank) = own(self, &choice.name) {
                self.types.definitions[rank].variants = variants;
            }
        }
    }

    fn declare_fields(
        &mut self,
        file: usize,
        parameters: &[Word],
        fields: &[syntax::Field],
    ) -> Vec<Field> {
        let mut names = TypeNames::default();
        for (rank, name) in parameters.iter().enumerate() {
            let ty = self.types.intern(Kind::Parameter(rank));
            names.names.push((name.text.clone(), ty));
        }
        let mut declared: Vec<Field> = Vec::new();
        for field in fields {
            let ty = self.resolve(file, &field.kind, &mut names);
            let is_data = match self.types.kind(ty) {
                Kind::Parameter(_) => true,
                _ => !self.contains_action(ty) && ty != Ty::RANGE,
            };
            if !is_data {
                let message = format!("un champ ne garde pas « {} »", self.types.name(ty));
                self.fail(field.kind.place, Code::WrongType, message);
            }
            if declared.iter().any(|known| known.name == field.name.text) {
                let message = format!("le champ « {} » est écrit deux fois", field.name.text);
                self.fail(field.name.place, Code::DuplicateName, message);
            }
            declared.push(Field {
                name: field.name.text.clone(),
                ty,
            });
        }
        declared
    }

    fn contains_action(&self, ty: Ty) -> bool {
        matches!(
            self.types.kind(ty),
            Kind::Action(..) | Kind::Stream(_) | Kind::Nothing
        ) || self
            .types
            .parts(ty)
            .into_iter()
            .any(|part| self.contains_action(part))
    }

    /// Une forme qui se contient elle-même, sauf dans une liste, n'aurait pas de fin.
    fn refuse_infinite_types(&mut self) {
        for rank in 0..self.types.definitions.len() {
            let Some(place) = self.types.definitions[rank].place else {
                continue;
            };
            if self.contains_itself(rank) {
                let name = self.types.definitions[rank].name.clone();
                let message = format!("« {name} » se contient elle-même");
                let help = "placez-la dans une liste, comme : children list of Node";
                self.fail_with(place, Code::InfiniteType, message, help);
                // Plus aucune valeur n'en a : la suite du contrôle peut la parcourir.
                self.types.definitions[rank].variants.clear();
            }
        }
    }

    fn contains_itself(&mut self, rank: usize) -> bool {
        let parameters = 0..self.types.definitions[rank].parameters;
        let parameters = parameters.map(|one| self.types.intern(Kind::Parameter(one)));
        let parameters = parameters.collect();
        let start = self.types.intern(Kind::Data(rank, parameters));
        let (mut seen, mut open) = (vec![start], vec![start]);
        while let Some(ty) = open.pop() {
            for field in self.types.variants(ty).iter().flat_map(|one| &one.fields) {
                let Kind::Data(other, _) = self.types.kind(field.ty) else {
                    continue;
                };
                // Un type qui grandit à chaque tour n'a pas de fin non plus.
                if *other == rank || seen.len() > MAX_INSTANCES {
                    return true;
                }
                if !seen.contains(&field.ty) {
                    seen.push(field.ty);
                    open.push(field.ty);
                }
            }
        }
        false
    }

    fn declare_constants(&mut self, file: usize) {
        for constant in &self.scopes[file].unit.constants {
            let expected = constant.kind.as_ref();
            let expected = expected.map(|kind| self.resolve(file, kind, &mut TypeNames::default()));
            let value = self.constant(file, &constant.value, expected);
            let name = &constant.name;
            if self.scopes[file].constants.contains_key(&name.text) {
                let message = format!("la constante « {} » existe déjà", name.text);
                self.fail(name.place, Code::DuplicateName, message);
            }
            let constants = &mut self.scopes[file].constants;
            constants.insert(name.text.clone(), value);
        }
    }

    fn declare_rule(&mut self, file: usize, rule: &'u syntax::Rule) {
        let signature = self.signature(file, rule, Source::Rule(rule));
        let rank = self.signatures.len();
        let known = self.scopes[file].operations.get(&signature.name);
        let mut known = known.into_iter().flatten();
        if known.any(|known| self.signatures[*known].receiver == signature.receiver) {
            let message = match signature.receiver {
                Some(ty) => format!(
                    "« {} » existe déjà pour « {} »",
                    signature.name,
                    self.types.name(ty)
                ),
                None => format!("« {} » existe déjà", signature.name),
            };
            let help = "deux opérations de même nom reçoivent des types différents avant « : »";
            self.fail_with(rule.name.place, Code::DuplicateName, message, help);
        }
        let operations = &mut self.scopes[file].operations;
        let known = operations.entry(signature.name.clone()).or_default();
        // Une opération pour un type précis passe avant celle qui convient à tous.
        if signature.type_names.is_empty() {
            known.insert(0, rank);
        } else {
            known.push(rank);
        }
        self.signatures.push(signature);
    }

    fn signature(&mut self, file: usize, rule: &syntax::Rule, source: Source<'u>) -> Signature<'u> {
        let mut names = TypeNames {
            can_grow: true,
            ..TypeNames::default()
        };
        let mut seen: Vec<Rc<str>> = Vec::new();
        let mut read = |checker: &mut Self, parameter: &syntax::Parameter| {
            let ty = checker.resolve(file, &parameter.kind, &mut names);
            if seen.contains(&parameter.name.text) {
                let message = format!("la valeur « {} » est écrite deux fois", parameter.name.text);
                checker.fail(parameter.name.place, Code::DuplicateName, message);
            }
            seen.push(parameter.name.text.clone());
            (parameter.name.text.clone(), ty)
        };
        let receiver = rule.receiver.as_ref().map(|one| read(self, one).1);
        let parameters = rule.parameters.iter().map(|one| read(self, one)).collect();
        names.can_grow = false;
        let result = match &rule.result {
            Some(result) => {
                let ty = self.resolve(file, result, &mut names);
                let is_user = matches!(source, Source::Rule(_));
                let is_stream = matches!(self.types.kind(ty), Kind::Stream(_));
                if is_user && !is_stream && self.contains_action(ty) {
                    let message = format!("une règle ne donne pas « {} »", self.types.name(ty));
                    self.fail(result.place, Code::WrongType, message);
                }
                ty
            }
            None => Ty::NOTHING,
        };
        Signature {
            name: rule.name.text.clone(),
            file,
            receiver,
            is_state: rule.receiver.as_ref().is_some_and(|one| one.is_state),
            parameters,
            result,
            type_names: names.names.into_iter().map(|(name, _)| name).collect(),
            source,
        }
    }

    fn declare_primitives(&mut self, primitives: &[(&'static str, Unit, Primitive)]) {
        for (module, unit, primitive) in primitives {
            let source = Source::Primitive(*primitive);
            let signature = self.signature(0, &unit.rules[0], source);
            let name = match module.is_empty() {
                true => signature.name.to_string(),
                false => format!("{module}.{}", signature.name),
            };
            let known = self.library.entry(name).or_default();
            known.push(self.signatures.len());
            self.signatures.push(signature);
        }
    }

    /// Les règles de la bibliothèque s'emploient comme les autres opérations du langage.
    fn declare_library(&mut self, file: usize) {
        for (name, ranks) in &self.scopes[file].operations {
            let known = self.library.entry(name.to_string()).or_default();
            known.extend(ranks);
        }
    }

    // --- Types écrits ---

    fn resolve(&mut self, file: usize, ty: &syntax::Type, names: &mut TypeNames) -> Ty {
        match &ty.kind {
            TypeKind::Any(name) => {
                if !names.can_grow {
                    let message = "« any » n'a de sens que pour une valeur reçue";
                    self.fail(ty.place, Code::MisplacedWord, message);
                    return Ty::UNKNOWN;
                }
                if names.names.iter().any(|(known, _)| *known == name.text) {
                    let message = format!("« {} » est déjà un type de cette règle", name.text);
                    let help = format!("ensuite, écrivez seulement {}", name.text);
                    self.fail_with(name.place, Code::DuplicateName, message, &help);
                }
                let parameter = self.types.intern(Kind::Parameter(names.names.len()));
                names.names.push((name.text.clone(), parameter));
                parameter
            }
            TypeKind::Action { parameters, result } => {
                let parameters = parameters.iter();
                let parameters = parameters.map(|one| self.resolve(file, one, names));
                let parameters = parameters.collect();
                let result = match result {
                    Some(result) => self.resolve(file, result, names),
                    None => Ty::NOTHING,
                };
                self.types.intern(Kind::Action(parameters, result))
            }
            TypeKind::Named {
                module,
                name,
                arguments,
            } => {
                let given = arguments.iter();
                let given: Vec<Ty> = given.map(|one| self.resolve(file, one, names)).collect();
                self.named_type(file, module.as_ref(), name, given, names)
            }
        }
    }

    fn named_type(
        &mut self,
        file: usize,
        module: Option<&Word>,
        name: &Word,
        arguments: Vec<Ty>,
        names: &TypeNames,
    ) -> Ty {
        let text = &*name.text;
        let collections = ["list", "set", "queue", "map", "stream"];
        let definition = match module {
            Some(module) => {
                let Some(other) = self.module(file, module) else {
                    return Ty::UNKNOWN;
                };
                self.scopes[other].types.get(&name.text).copied()
            }
            None => {
                if let Some((_, ty)) = names.names.iter().find(|(known, _)| **known == *text) {
                    return *ty;
                }
                if let Some(simple) = Types::simple(text).filter(|_| arguments.is_empty()) {
                    return simple;
                }
                let own = self.scopes[file].types.get(&name.text).copied();
                own.or_else(|| Types::built_in(text))
            }
        };
        let expected = match definition {
            Some(rank) => self.types.definitions[rank].parameters,
            None if module.is_none() && collections.contains(&text) => {
                1 + usize::from(text == "map")
            }
            None => {
                let message = format!("type « {text} » inconnu");
                let known = self.scopes[file].types.keys().map(|name| name.to_string());
                let simple = ["int", "real", "bool", "text", "byte", "list", "map"];
                let known = known.chain(simple.map(String::from));
                let help = match closest(text, known) {
                    Some(name) => format!("« {name} » existe"),
                    None => "une forme se déclare avec shape, un choix avec choice".to_string(),
                };
                self.fail_with(name.place, Code::UnknownName, message, &help);
                return Ty::UNKNOWN;
            }
        };
        if arguments.len() != expected {
            let message = format!(
                "« {text} » demande {expected} type{}, {} trouvé{}",
                plural(expected),
                arguments.len(),
                plural(arguments.len())
            );
            let help = format!("écrivez-le après of, comme : {text} of int");
            self.fail_with(name.place, Code::WrongArgumentCount, message, &help);
            return Ty::UNKNOWN;
        }
        let kind = match (definition, text) {
            (Some(rank), _) => Kind::Data(rank, arguments),
            (None, "list") => Kind::List(arguments[0]),
            (None, "queue") => Kind::Queue(arguments[0]),
            (None, "stream") => Kind::Stream(arguments[0]),
            (None, _) => {
                let key = arguments[0];
                self.allows_key(name.place, key);
                match text {
                    "set" => Kind::Set(key),
                    _ => Kind::Map(key, arguments[1]),
                }
            }
        };
        self.types.intern(kind)
    }

    /// Vrai si ce type sert de clé. Sinon, le dit.
    fn allows_key(&mut self, place: Place, key: Ty) -> bool {
        let is_open = matches!(self.types.kind(key), Kind::Parameter(_)) || key == Ty::UNKNOWN;
        let is_allowed = is_open || self.types.is_key(key);
        if !is_allowed {
            let message = format!("« {} » ne peut pas servir de clé", self.types.name(key));
            let help = "une clé est un entier, un booléen, un texte ou une forme sans réel";
            self.fail_with(place, Code::WrongType, message, help);
        }
        is_allowed
    }

    /// Rang du fichier que désigne ce nom.
    fn module(&mut self, file: usize, name: &Word) -> Option<usize> {
        let known = self.scopes[file].modules.get(&name.text).copied();
        if known.is_none() {
            let message = format!("module « {} » inconnu", name.text);
            let help = format!("annoncez-le au début du fichier : bring {}", name.text);
            self.fail_with(name.place, Code::UnknownName, message, &help);
        }
        known
    }

    // --- Règles ---

    /// Contrôle les règles qui n'ont pas de type au choix, même si rien ne les emploie.
    fn instantiate_plain_rules(&mut self, library: usize) {
        for rank in 0..self.signatures.len() {
            let signature = &self.signatures[rank];
            let is_plain = signature.type_names.is_empty() && signature.file != library;
            if is_plain && matches!(signature.source, Source::Rule(_)) {
                self.instantiate(rank, Vec::new());
            }
        }
        // La dernière demandée est contrôlée la première : garde l'ordre du source.
        self.pending.reverse();
    }

    /// Rang de l'exemplaire de cette règle pour ces types.
    fn instantiate(&mut self, signature: usize, arguments: Vec<Ty>) -> usize {
        let key = (signature, arguments.clone());
        if let Some(known) = self.instances.get(&key) {
            return *known;
        }
        let rank = self.rules.len();
        self.rules.push(None);
        self.instances.insert(key, rank);
        self.pending.push(Instance {
            rank,
            signature,
            arguments,
        });
        rank
    }

    fn check_rule(&mut self, instance: Instance) {
        let signature = self.signatures[instance.signature].clone();
        let Source::Rule(rule) = signature.source else {
            return;
        };
        let count = self.instances.keys();
        let count = count.filter(|(known, _)| *known == instance.signature);
        if count.count() > MAX_INSTANCES {
            let message = format!("« {} » demande trop de types différents", signature.name);
            let help = "cette règle s'appelle elle-même avec un type toujours plus long";
            self.fail_with(rule.name.place, Code::TooManyCalls, message, help);
            self.pending.clear();
            return;
        }
        let checked = self.rule(&signature, rule, &instance.arguments);
        self.rules[instance.rank] = Some(checked);
    }

    /// Le programme, si aucune faute n'a été trouvée.
    fn finish(mut self, script: typed::Rule) -> Result<Program, Vec<Diagnostic>> {
        let place = |error: &Diagnostic| {
            let Position { file, line, column } = error.position;
            (file, line, column)
        };
        self.errors.sort_by_key(place);
        self.errors.dedup();
        self.errors.truncate(MAX_ERRORS);
        if !self.errors.is_empty() {
            return Err(self.errors);
        }
        let mut rules: Vec<typed::Rule> = self.rules.into_iter().flatten().collect();
        let mut script = script;
        let mut errors = Vec::new();
        let changes: Vec<bool> = rules.iter().map(|rule| rule.is_state).collect();
        for rule in rules.iter_mut().chain([&mut script]) {
            errors.extend(access::check(rule, &self.types, &changes));
        }
        errors.sort_by_key(place);
        errors.truncate(MAX_ERRORS);
        if !errors.is_empty() {
            return Err(errors);
        }
        mark_recursive(&mut rules);
        let Some(members) = self.types.members() else {
            let message = "un type en contient sans cesse un plus long";
            let help = "une forme générique se contient avec d'autres types qu'elle-même";
            return Err(vec![
                script
                    .place
                    .error(Code::InfiniteType, message)
                    .with_help(help),
            ]);
        };
        // Le dernier est la bibliothèque du langage.
        self.scopes.pop();
        Ok(Program {
            types: self.types,
            members,
            files: self.scopes.into_iter().map(|scope| scope.path).collect(),
            constants: self.constants,
            rules,
            script,
        })
    }
}

/// Repère les règles qui peuvent finir par s'appeler elles-mêmes.
fn mark_recursive(rules: &mut [typed::Rule]) {
    let called: Vec<Vec<usize>> = rules.iter().map(typed::Rule::called).collect();
    for rank in 0..rules.len() {
        let mut seen = vec![false; rules.len()];
        let mut open = called[rank].clone();
        while let Some(next) = open.pop() {
            if !std::mem::replace(&mut seen[next], true) {
                open.extend(&called[next]);
            }
        }
        rules[rank].is_recursive = seen[rank];
    }
}

/// Nom connu le plus proche, s'il ne diffère que de deux lettres au plus. Un nom d'une lettre ne
/// ressemble à aucun autre.
fn closest(text: &str, known: impl Iterator<Item = String>) -> Option<String> {
    let limit = match text.len() {
        0..=1 => 0,
        2..=5 => 1,
        _ => 2,
    };
    let named = known.map(|name| (distance(text, &name), name));
    let near = named.filter(|(distance, _)| *distance <= limit);
    near.min().map(|(_, name)| name)
}

/// Nom d'opération à proposer : celui qui dit la même chose qu'un mot d'un
/// autre langage, sinon le plus proche, sinon le plus court qui commence pareil.
fn suggested(text: &str, known: &[String]) -> Option<String> {
    let translated = || {
        let mut pairs = library::FAMILIAR.iter();
        let (_, name) = pairs.find(|(word, _)| word.eq_ignore_ascii_case(text))?;
        known.iter().find(|known| known == name).cloned()
    };
    let longer = || {
        let mut names = known.iter().filter(|name| name.starts_with(text));
        let first = names.next()?;
        let shortest = names.fold(first, |best, name| match name.len() < best.len() {
            true => name,
            false => best,
        });
        (text.len() > 2).then(|| shortest.clone())
    };
    translated()
        .or_else(|| closest(text, known.iter().cloned()))
        .or_else(longer)
}

/// Lettres à ajouter, à retirer, à remplacer ou à échanger pour passer d'un mot à l'autre.
fn distance(left: &str, right: &str) -> usize {
    let (left, right) = (left.as_bytes(), right.as_bytes());
    if left.len().abs_diff(right.len()) > 2 {
        return usize::MAX;
    }
    let mut rows = vec![vec![0; right.len() + 1]; left.len() + 1];
    for i in 0..=left.len() {
        for j in 0..=right.len() {
            rows[i][j] = if i == 0 || j == 0 {
                i + j
            } else {
                let replaced = rows[i - 1][j - 1] + usize::from(left[i - 1] != right[j - 1]);
                let mut best = replaced.min(rows[i - 1][j] + 1).min(rows[i][j - 1] + 1);
                let is_swapped =
                    i > 1 && j > 1 && left[i - 1] == right[j - 2] && left[i - 2] == right[j - 1];
                if is_swapped {
                    best = best.min(rows[i - 2][j - 2] + 1);
                }
                best
            };
        }
    }
    rows[left.len()][right.len()]
}

fn plural(count: usize) -> &'static str {
    if count > 1 { "s" } else { "" }
}
