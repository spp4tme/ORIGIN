//! Types de l'édition moderne. Chaque type a un seul numéro : deux types sont le même si leurs
//! numéros le sont.

use std::collections::BTreeMap;
use std::rc::Rc;

use super::syntax::Place;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Ty(u32);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Kind {
    /// Une faute déjà signalée. Il convient partout, pour ne pas en signaler une autre.
    Unknown,
    /// Ce que donne une opération qui ne donne rien.
    Nothing,
    Int,
    Real,
    Bool,
    Text,
    Byte,
    Nat16,
    Nat32,
    Real32,
    /// Entiers qui se suivent, comme `1 to 10`.
    Range,
    List(Ty),
    Set(Ty),
    Queue(Ty),
    Map(Ty, Ty),
    /// Valeurs lues une par une, sans les garder.
    Stream(Ty),
    /// Une forme ou un choix : rang de sa définition, puis ses types.
    Data(usize, Vec<Ty>),
    Action(Vec<Ty>, Ty),
    /// Type au choix de l'appelant, dans une signature seulement.
    Parameter(usize),
}

/// Forme ou choix, tels qu'ils sont déclarés.
#[derive(Clone, Debug)]
pub(crate) struct Definition {
    pub name: Rc<str>,
    /// Endroit de la déclaration. Rien si elle fait partie du langage.
    pub place: Option<Place>,
    pub parameters: usize,
    /// Une forme a une seule variante, qui n'a pas de nom.
    pub is_shape: bool,
    pub variants: Vec<Variant>,
}

#[derive(Clone, Debug)]
pub(crate) struct Variant {
    pub name: Rc<str>,
    pub fields: Vec<Field>,
}

#[derive(Clone, Debug)]
pub(crate) struct Field {
    pub name: Rc<str>,
    pub ty: Ty,
}

#[derive(Clone, Debug)]
pub(crate) struct Types {
    kinds: Vec<Kind>,
    ranks: BTreeMap<Kind, Ty>,
    pub definitions: Vec<Definition>,
}

/// Types différents dans un programme, collections comprises.
const MAX_TYPES: usize = 20_000;

/// Types sans argument, dans l'ordre de leurs numéros.
const SIMPLE: [(&str, Kind); 11] = [
    ("?", Kind::Unknown),
    ("nothing", Kind::Nothing),
    ("int", Kind::Int),
    ("real", Kind::Real),
    ("bool", Kind::Bool),
    ("text", Kind::Text),
    ("byte", Kind::Byte),
    ("nat16", Kind::Nat16),
    ("nat32", Kind::Nat32),
    ("real32", Kind::Real32),
    ("range", Kind::Range),
];

/// Choix qui font partie du langage : leur nom, leurs types, leurs variantes et le type de ce
/// qu'elles portent, 0 désignant le premier type et 1 le second.
type BuiltIn = (
    &'static str,
    usize,
    &'static [(&'static str, &'static [Part])],
);

#[derive(Clone, Copy)]
enum Part {
    Parameter(&'static str, usize),
    Text(&'static str),
}

const BUILT_IN: [BuiltIn; 4] = [
    (
        "maybe",
        1,
        &[("some", &[Part::Parameter("value", 0)]), ("none", &[])],
    ),
    (
        "outcome",
        2,
        &[
            ("ok", &[Part::Parameter("value", 0)]),
            ("fail", &[Part::Parameter("reason", 1)]),
        ],
    ),
    (
        "reading",
        1,
        &[("number", &[Part::Parameter("value", 0)]), ("invalid", &[])],
    ),
    (
        "row",
        0,
        &[
            ("line", &[Part::Text("content")]),
            ("broken", &[Part::Text("reason")]),
        ],
    ),
];

impl Ty {
    pub(crate) const UNKNOWN: Ty = Ty(0);
    pub(crate) const NOTHING: Ty = Ty(1);
    pub(crate) const INT: Ty = Ty(2);
    pub(crate) const REAL: Ty = Ty(3);
    pub(crate) const BOOL: Ty = Ty(4);
    pub(crate) const TEXT: Ty = Ty(5);
    pub(crate) const BYTE: Ty = Ty(6);
    pub(crate) const NAT16: Ty = Ty(7);
    pub(crate) const NAT32: Ty = Ty(8);
    pub(crate) const RANGE: Ty = Ty(10);

    pub(crate) fn rank(self) -> usize {
        self.0 as usize
    }
}

impl Types {
    pub(crate) const MAYBE: usize = 0;
    pub(crate) const OUTCOME: usize = 1;
    pub(crate) const READING: usize = 2;
    pub(crate) const ROW: usize = 3;

    pub(crate) fn new() -> Self {
        let mut types = Types {
            kinds: Vec::new(),
            ranks: BTreeMap::new(),
            definitions: Vec::new(),
        };
        for (_, kind) in SIMPLE {
            types.intern(kind);
        }
        for (name, parameters, variants) in BUILT_IN {
            let variants = variants.iter().map(|(name, parts)| {
                let fields = parts.iter().map(|part| match *part {
                    Part::Parameter(name, rank) => Field {
                        name: name.into(),
                        ty: types.intern(Kind::Parameter(rank)),
                    },
                    Part::Text(name) => Field {
                        name: name.into(),
                        ty: Ty::TEXT,
                    },
                });
                Variant {
                    name: (*name).into(),
                    fields: fields.collect(),
                }
            });
            let variants = variants.collect();
            types.definitions.push(Definition {
                name: name.into(),
                place: None,
                parameters,
                is_shape: false,
                variants,
            });
        }
        types
    }

    pub(crate) fn intern(&mut self, kind: Kind) -> Ty {
        if let Some(known) = self.ranks.get(&kind) {
            return *known;
        }
        let ty = Ty(self.kinds.len() as u32);
        self.kinds.push(kind.clone());
        self.ranks.insert(kind, ty);
        ty
    }

    pub(crate) fn kind(&self, ty: Ty) -> &Kind {
        &self.kinds[ty.rank()]
    }

    pub(crate) fn len(&self) -> usize {
        self.kinds.len()
    }

    pub(crate) fn list(&mut self, element: Ty) -> Ty {
        self.intern(Kind::List(element))
    }

    pub(crate) fn maybe(&mut self, value: Ty) -> Ty {
        self.intern(Kind::Data(Types::MAYBE, vec![value]))
    }

    /// Type sans argument de ce nom.
    pub(crate) fn simple(name: &str) -> Option<Ty> {
        let rank = SIMPLE.iter().skip(2).position(|(known, _)| *known == name);
        rank.map(|rank| Ty(rank as u32 + 2))
    }

    /// Rang du choix de ce nom qui fait partie du langage.
    pub(crate) fn built_in(name: &str) -> Option<usize> {
        BUILT_IN.iter().position(|(known, ..)| *known == name)
    }

    /// Définition d'une forme ou d'un choix, et ses types.
    pub(crate) fn data(&self, ty: Ty) -> Option<(usize, &Definition, &[Ty])> {
        match self.kind(ty) {
            Kind::Data(rank, arguments) => Some((*rank, &self.definitions[*rank], arguments)),
            _ => None,
        }
    }

    /// Variantes d'une forme ou d'un choix, avec le type de chaque valeur.
    pub(crate) fn variants(&mut self, ty: Ty) -> Vec<Variant> {
        let Some((_, definition, arguments)) = self.data(ty) else {
            return Vec::new();
        };
        let (mut variants, arguments) = (definition.variants.clone(), arguments.to_vec());
        for variant in &mut variants {
            for field in &mut variant.fields {
                field.ty = self.substitute(field.ty, &arguments);
            }
        }
        variants
    }

    /// Variantes de chaque forme et de chaque choix, rangées par numéro de type. Rien si un type
    /// en contient sans cesse un plus long.
    pub(crate) fn members(&mut self) -> Option<Vec<Vec<Variant>>> {
        let mut members = Vec::new();
        while members.len() < self.kinds.len() {
            if members.len() > MAX_TYPES {
                return None;
            }
            let is_pattern = !self.is_concrete(Ty(members.len() as u32));
            members.push(match is_pattern {
                true => Vec::new(),
                false => self.variants(Ty(members.len() as u32)),
            });
        }
        Some(members)
    }

    /// Vrai si ce type ne dépend d'aucun type au choix.
    fn is_concrete(&self, ty: Ty) -> bool {
        !matches!(self.kind(ty), Kind::Parameter(_))
            && self
                .parts(ty)
                .into_iter()
                .all(|part| self.is_concrete(part))
    }

    /// Champs d'une forme. Rien pour un autre type.
    pub(crate) fn fields(&mut self, ty: Ty) -> Option<Vec<Field>> {
        let is_shape = self.data(ty).is_some_and(|(_, one, _)| one.is_shape);
        let shape = is_shape.then(|| self.variants(ty).swap_remove(0));
        shape.map(|shape| shape.fields)
    }

    /// Types qui composent directement celui-ci.
    pub(crate) fn parts(&self, ty: Ty) -> Vec<Ty> {
        match self.kind(ty) {
            Kind::List(one) | Kind::Set(one) | Kind::Queue(one) | Kind::Stream(one) => vec![*one],
            Kind::Map(key, value) => vec![*key, *value],
            Kind::Data(_, arguments) => arguments.clone(),
            Kind::Action(parameters, result) => {
                parameters.iter().chain([result]).copied().collect()
            }
            _ => Vec::new(),
        }
    }

    /// Le même type, une fois chaque type au choix remplacé.
    pub(crate) fn substitute(&mut self, ty: Ty, arguments: &[Ty]) -> Ty {
        let kind = match self.kind(ty).clone() {
            Kind::Parameter(rank) => {
                return arguments.get(rank).copied().unwrap_or(Ty::UNKNOWN);
            }
            Kind::List(one) => Kind::List(self.substitute(one, arguments)),
            Kind::Set(one) => Kind::Set(self.substitute(one, arguments)),
            Kind::Queue(one) => Kind::Queue(self.substitute(one, arguments)),
            Kind::Stream(one) => Kind::Stream(self.substitute(one, arguments)),
            Kind::Map(key, value) => Kind::Map(
                self.substitute(key, arguments),
                self.substitute(value, arguments),
            ),
            Kind::Data(rank, parts) => {
                let parts = parts.into_iter();
                Kind::Data(
                    rank,
                    parts.map(|one| self.substitute(one, arguments)).collect(),
                )
            }
            Kind::Action(parameters, result) => {
                let parameters = parameters.into_iter();
                let parameters = parameters.map(|one| self.substitute(one, arguments));
                Kind::Action(parameters.collect(), self.substitute(result, arguments))
            }
            _ => return ty,
        };
        self.intern(kind)
    }

    /// Vrai si chaque type au choix de ce modèle est déjà connu.
    pub(crate) fn is_known(&self, pattern: Ty, bound: &[Option<Ty>]) -> bool {
        match self.kind(pattern) {
            Kind::Parameter(rank) => bound.get(*rank).is_some_and(Option::is_some),
            _ => self
                .parts(pattern)
                .into_iter()
                .all(|part| self.is_known(part, bound)),
        }
    }

    /// Vrai si ce type suit ce modèle. Retient alors chaque type au choix rencontré.
    pub(crate) fn unify(&self, pattern: Ty, ty: Ty, bound: &mut [Option<Ty>]) -> bool {
        if pattern == ty || ty == Ty::UNKNOWN || pattern == Ty::UNKNOWN {
            return true;
        }
        let (expected, found) = (self.kind(pattern), self.kind(ty));
        let is_same_kind = match (expected, found) {
            (Kind::Parameter(rank), _) => {
                return match bound.get_mut(*rank) {
                    Some(Some(known)) => *known == ty,
                    Some(unbound) => {
                        *unbound = Some(ty);
                        true
                    }
                    None => false,
                };
            }
            (Kind::List(_), Kind::List(_))
            | (Kind::Set(_), Kind::Set(_))
            | (Kind::Queue(_), Kind::Queue(_))
            | (Kind::Stream(_), Kind::Stream(_))
            | (Kind::Map(..), Kind::Map(..)) => true,
            (Kind::Data(left, _), Kind::Data(right, _)) => left == right,
            (Kind::Action(left, _), Kind::Action(right, _)) => left.len() == right.len(),
            _ => false,
        };
        let mut parts = self.parts(pattern).into_iter().zip(self.parts(ty));
        is_same_kind && parts.all(|(left, right)| self.unify(left, right, bound))
    }

    /// Écriture de ce type dans un source.
    pub(crate) fn name(&self, ty: Ty) -> String {
        let names = |parts: &[Ty]| -> String {
            let names: Vec<String> = parts.iter().map(|part| self.name(*part)).collect();
            names.join(", ")
        };
        match self.kind(ty) {
            Kind::List(one) => format!("list of {}", self.name(*one)),
            Kind::Set(one) => format!("set of {}", self.name(*one)),
            Kind::Queue(one) => format!("queue of {}", self.name(*one)),
            Kind::Stream(one) => format!("stream of {}", self.name(*one)),
            Kind::Map(key, value) => format!("map of {}, {}", self.name(*key), self.name(*value)),
            Kind::Data(rank, arguments) => {
                let name = &self.definitions[*rank].name;
                match arguments.len() {
                    0 => name.to_string(),
                    _ => format!("{name} of {}", names(arguments)),
                }
            }
            Kind::Action(parameters, result) if parameters.is_empty() => {
                format!("(gives {})", self.name(*result))
            }
            Kind::Action(parameters, result) => {
                format!("({} gives {})", names(parameters), self.name(*result))
            }
            Kind::Parameter(rank) => char::from(b'T' + (*rank).min(6) as u8).to_string(),
            simple => {
                let known = SIMPLE.iter().find(|(_, kind)| kind == simple);
                known.map_or("?", |(name, _)| name).to_string()
            }
        }
    }

    /// Entier de l'une des largeurs, et ses bornes.
    pub(crate) fn bounds(&self, ty: Ty) -> Option<(i64, i64)> {
        match self.kind(ty) {
            Kind::Int => Some((i64::MIN, i64::MAX)),
            Kind::Byte => Some((0, i64::from(u8::MAX))),
            Kind::Nat16 => Some((0, i64::from(u16::MAX))),
            Kind::Nat32 => Some((0, i64::from(u32::MAX))),
            _ => None,
        }
    }

    pub(crate) fn is_real(&self, ty: Ty) -> bool {
        matches!(self.kind(ty), Kind::Real | Kind::Real32)
    }

    pub(crate) fn is_number(&self, ty: Ty) -> bool {
        self.bounds(ty).is_some() || self.is_real(ty)
    }

    /// Vrai si la valeur tient dans un registre : la copier ne coûte rien.
    pub(crate) fn is_scalar(&self, ty: Ty) -> bool {
        self.is_number(ty) || matches!(self.kind(ty), Kind::Bool | Kind::Range | Kind::Nothing)
    }

    /// Vrai si une variable, un champ ou une liste peut garder cette valeur.
    pub(crate) fn is_data(&self, ty: Ty) -> bool {
        match self.kind(ty) {
            Kind::Nothing | Kind::Action(..) | Kind::Stream(_) | Kind::Parameter(_) => false,
            _ => self.parts(ty).into_iter().all(|part| self.is_data(part)),
        }
    }

    /// Vrai si deux valeurs de ce type ont un ordre.
    pub(crate) fn is_ordered(&self, ty: Ty) -> bool {
        self.is_number(ty) || matches!(self.kind(ty), Kind::Text | Kind::Unknown)
    }

    /// Vrai si ce type peut servir de clé : deux clés égales le restent toujours.
    pub(crate) fn is_key(&mut self, ty: Ty) -> bool {
        self.is_key_within(ty, &mut Vec::new())
    }

    fn is_key_within(&mut self, ty: Ty, open: &mut Vec<Ty>) -> bool {
        if open.contains(&ty) {
            return true;
        }
        open.push(ty);
        let is_key = match self.kind(ty).clone() {
            Kind::Unknown | Kind::Bool | Kind::Text => true,
            Kind::List(one) => self.is_key_within(one, open),
            Kind::Data(..) => {
                let variants = self.variants(ty).into_iter();
                let mut fields = variants.flat_map(|variant| variant.fields);
                fields.all(|field| self.is_key_within(field.ty, open))
            }
            _ => self.bounds(ty).is_some(),
        };
        open.pop();
        is_key
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_type_has_one_number_and_one_name() {
        let mut types = Types::new();
        for (rank, (name, kind)) in SIMPLE.into_iter().enumerate() {
            assert_eq!(types.intern(kind), Ty(rank as u32));
            assert_eq!(types.name(Ty(rank as u32)), name);
            let is_written = rank >= 2;
            assert_eq!(Types::simple(name), is_written.then_some(Ty(rank as u32)));
        }
        let list = types.list(Ty::INT);
        assert_eq!(types.list(Ty::INT), list);
        let outcome = types.intern(Kind::Data(Types::OUTCOME, vec![list, Ty::TEXT]));
        assert_eq!(types.name(outcome), "outcome of list of int, text");
        let action = types.intern(Kind::Action(vec![Ty::INT, Ty::TEXT], Ty::BOOL));
        assert_eq!(types.name(action), "(int, text gives bool)");
        assert_eq!(types.variants(outcome)[0].fields[0].ty, list);
        assert_eq!(types.variants(outcome)[1].fields[0].ty, Ty::TEXT);
    }

    #[test]
    fn a_pattern_keeps_the_same_type_everywhere() {
        let mut types = Types::new();
        let parameter = types.intern(Kind::Parameter(0));
        let pattern = types.intern(Kind::Map(parameter, parameter));
        let same = types.intern(Kind::Map(Ty::INT, Ty::INT));
        let mixed = types.intern(Kind::Map(Ty::INT, Ty::TEXT));
        let mut bound = [None];
        assert!(!types.is_known(pattern, &bound));
        assert!(types.unify(pattern, same, &mut bound));
        assert_eq!(bound, [Some(Ty::INT)]);
        assert!(types.is_known(pattern, &bound));
        assert!(!types.unify(pattern, mixed, &mut [None]));
        assert!(!types.unify(pattern, Ty::INT, &mut [None]));
        assert_eq!(types.substitute(pattern, &[Ty::INT]), same);
    }

    #[test]
    fn reals_and_actions_are_not_keys() {
        let mut types = Types::new();
        let list = types.list(Ty::TEXT);
        let action = types.intern(Kind::Action(vec![Ty::INT], Ty::INT));
        let reals = types.maybe(Ty::REAL);
        assert!(types.is_key(list) && types.is_key(Ty::BYTE));
        assert!(!types.is_key(Ty::REAL) && !types.is_key(reals) && !types.is_key(action));
        assert!(types.is_data(reals) && !types.is_data(action));
    }
}
