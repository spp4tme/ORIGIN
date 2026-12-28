//! Valeurs de l'interpréteur moderne. Une grande valeur est partagée tant que personne ne la
//! change : la copier ne coûte rien, la changer ne touche jamais une autre variable.

use std::cmp::Ordering;
use std::collections::VecDeque;
use std::rc::Rc;

use super::runtime::{self as rt, Key, Shown, Table};
use super::syntax::Place;
use super::typed::{Expression, Program};
use super::types::{Kind, Ty, Variant};

#[derive(Clone, Debug)]
pub(super) enum Value<'p> {
    Nothing,
    /// Entier de n'importe quelle largeur.
    Int(i64),
    /// Réel, arrondi à 32 bits si son type le demande.
    Real(f64),
    Bool(bool),
    Text(Rc<str>),
    List(Rc<Vec<Value<'p>>>),
    Queue(Rc<VecDeque<Value<'p>>>),
    Map(Rc<Table<Value<'p>, Value<'p>>>),
    Set(Rc<Table<Value<'p>, ()>>),
    /// Rang de la variante, puis ses valeurs. Une forme n'a que la variante 0.
    Data(u32, Option<Rc<Vec<Value<'p>>>>),
    /// Premier entier, dernier, et si ce dernier est compris.
    Range(i64, i64, bool),
    Stream(Stream),
    Action(Action<'p>),
}

/// Valeurs lues une par une.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stream {
    /// Lignes de l'entrée, qui doivent toutes être correctes.
    Lines,
    /// Lignes de l'entrée ou raison de leur refus, avec leurs octets permis.
    Rows(usize),
    /// De même pour un fichier, désigné par son rang.
    File(usize),
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Action<'p> {
    /// Rang de la règle, et endroit où elle est donnée.
    Rule(usize, Place),
    /// Calcul écrit dans la règle dont les variables commencent à ce rang.
    Lambda {
        parameters: &'p [usize],
        body: &'p Expression,
        base: usize,
    },
}

impl<'p> Value<'p> {
    pub(super) fn text(text: &str) -> Self {
        Value::Text(Rc::from(text))
    }

    pub(super) fn list(values: Vec<Value<'p>>) -> Self {
        Value::List(Rc::new(values))
    }

    pub(super) fn data(variant: usize, values: Vec<Value<'p>>) -> Self {
        let values = (!values.is_empty()).then(|| Rc::new(values));
        Value::Data(variant as u32, values)
    }

    /// Une valeur dans la première variante, ou la seconde, vide : `some x` ou `none`.
    pub(super) fn maybe(value: Option<Value<'p>>) -> Self {
        match value {
            Some(value) => Value::data(0, vec![value]),
            None => Value::Data(1, None),
        }
    }

    pub(super) fn as_int(&self) -> i64 {
        match self {
            Value::Int(value) => *value,
            other => unreachable!("entier attendu, {other:?} trouvé"),
        }
    }

    pub(super) fn as_real(&self) -> f64 {
        match self {
            Value::Real(value) => *value,
            other => unreachable!("réel attendu, {other:?} trouvé"),
        }
    }

    pub(super) fn as_bool(&self) -> bool {
        match self {
            Value::Bool(value) => *value,
            other => unreachable!("booléen attendu, {other:?} trouvé"),
        }
    }

    pub(super) fn as_text(&self) -> &str {
        match self {
            Value::Text(value) => value,
            other => unreachable!("texte attendu, {other:?} trouvé"),
        }
    }

    pub(super) fn as_list(&self) -> &Rc<Vec<Value<'p>>> {
        match self {
            Value::List(values) => values,
            other => unreachable!("liste attendue, {other:?} trouvée"),
        }
    }

    pub(super) fn as_action(&self) -> Action<'p> {
        match self {
            Value::Action(action) => *action,
            other => unreachable!("action attendue, {other:?} trouvée"),
        }
    }

    /// Valeurs d'une variante ou champs d'une forme.
    pub(super) fn parts(&self) -> &[Value<'p>] {
        match self {
            Value::Data(_, Some(values)) => values,
            _ => &[],
        }
    }
}

/// Égalité de `=`. Deux réels suivent IEEE 754 : `nan` n'est égal à rien.
impl PartialEq for Value<'_> {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Value::Int(left), Value::Int(right)) => left == right,
            (Value::Real(left), Value::Real(right)) => left == right,
            (Value::Bool(left), Value::Bool(right)) => left == right,
            (Value::Text(left), Value::Text(right)) => left == right,
            (Value::List(left), Value::List(right)) => left == right,
            (Value::Queue(left), Value::Queue(right)) => left == right,
            (Value::Map(left), Value::Map(right)) => left == right,
            (Value::Set(left), Value::Set(right)) => left == right,
            (Value::Data(left, _), Value::Data(right, _)) => {
                left == right && self.parts() == other.parts()
            }
            (Value::Range(..), Value::Range(..)) => {
                let bounds = |value: &Self| match value {
                    Value::Range(first, last, is_inclusive) => (*first, *last, *is_inclusive),
                    _ => (0, 0, false),
                };
                bounds(self) == bounds(other)
            }
            _ => false,
        }
    }
}

/// Seuls les types sans réel servent de clé : l'égalité y est complète.
impl Eq for Value<'_> {}

impl Key for Value<'_> {
    fn hash(&self) -> u64 {
        match self {
            Value::Int(value) => Key::hash(value),
            Value::Bool(value) => Key::hash(&i64::from(*value)),
            Value::Text(value) => rt::hash_bytes(value.as_bytes()),
            Value::List(values) => {
                let start = rt::mix(1, values.len() as u64);
                values
                    .iter()
                    .fold(start, |hash, value| rt::mix(hash, value.hash()))
            }
            Value::Data(variant, _) => {
                let start = rt::mix(2, u64::from(*variant));
                let parts = self.parts().iter();
                parts.fold(start, |hash, value| rt::mix(hash, value.hash()))
            }
            other => unreachable!("clé impossible : {other:?}"),
        }
    }
}

/// Ordre de `<`. Rien si l'un des deux réels est `nan`.
pub(super) fn compare(left: &Value<'_>, right: &Value<'_>) -> Option<Ordering> {
    match (left, right) {
        (Value::Real(left), Value::Real(right)) => left.partial_cmp(right),
        (Value::Text(left), Value::Text(right)) => Some(left.as_bytes().cmp(right.as_bytes())),
        (left, right) => Some(left.as_int().cmp(&right.as_int())),
    }
}

/// Ordre d'un tri : comme `<`, avec `nan` après tous les autres.
pub(super) fn sort_order(left: &Value<'_>, right: &Value<'_>) -> Ordering {
    compare(left, right).unwrap_or_else(|| {
        let is_nan = |value: &Value<'_>| matches!(value, Value::Real(value) if value.is_nan());
        is_nan(left).cmp(&is_nan(right))
    })
}

/// Ce qui entoure une valeur écrite. Un texte y est entre guillemets, et une construction entre
/// parenthèses si ce qui la suit pouvait lui appartenir.
#[derive(Clone, Copy)]
enum Within {
    Nothing,
    /// Des crochets, où une virgule sépare les valeurs.
    List,
    /// Un cas ou une forme.
    Data,
}

impl Program {
    fn variant(&self, ty: Ty, rank: u32) -> &Variant {
        &self.members[ty.rank()][rank as usize]
    }

    /// Ajoute une valeur telle que `show` l'écrit.
    pub(super) fn write(&self, value: &Value<'_>, ty: Ty, target: &mut String) {
        match value {
            Value::Text(text) => target.push_str(text),
            _ => self.write_part(value, ty, Within::Nothing, target),
        }
    }

    /// Ajoute une valeur telle qu'elle s'écrit dans une autre.
    pub(super) fn write_nested(&self, value: &Value<'_>, ty: Ty, target: &mut String) {
        self.write_part(value, ty, Within::List, target);
    }

    fn write_part(&self, value: &Value<'_>, ty: Ty, within: Within, target: &mut String) {
        use std::fmt::Write as _;
        let one = |ty: Ty| self.types.parts(ty).first().copied().unwrap_or(Ty::UNKNOWN);
        // Écrire dans un texte n'échoue jamais.
        let _ = match value {
            Value::Nothing | Value::Stream(_) | Value::Action(_) => Ok(()),
            Value::Int(value) => write!(target, "{value}"),
            Value::Real(value) if *self.types.kind(ty) == Kind::Real32 => {
                write!(target, "{}", Shown(*value as f32))
            }
            Value::Real(value) => write!(target, "{}", Shown(*value)),
            Value::Bool(value) => write!(target, "{value}"),
            Value::Range(first, last, is_inclusive) => {
                let word = if *is_inclusive { "to" } else { "until" };
                write!(target, "{first} {word} {last}")
            }
            Value::Text(text) => {
                rt::write_quoted(text, target);
                Ok(())
            }
            Value::List(values) => {
                self.write_series("[", values.iter(), one(ty), target);
                Ok(())
            }
            Value::Queue(values) => {
                self.write_series("queue [", values.iter(), one(ty), target);
                Ok(())
            }
            Value::Set(values) => {
                let values = values.iter().map(|(value, ())| value);
                self.write_series("set [", values, one(ty), target);
                Ok(())
            }
            Value::Map(pairs) => {
                let types = self.types.parts(ty);
                target.push_str("map [");
                for (rank, (key, value)) in pairs.iter().enumerate() {
                    if rank > 0 {
                        target.push_str(", ");
                    }
                    self.write_part(key, types[0], Within::List, target);
                    target.push_str(" = ");
                    self.write_part(value, types[1], Within::List, target);
                }
                target.push(']');
                Ok(())
            }
            Value::Data(rank, _) => {
                self.write_data(value, ty, *rank, within, target);
                Ok(())
            }
        };
    }

    fn write_series<'v, 'p: 'v>(
        &self,
        opening: &str,
        values: impl Iterator<Item = &'v Value<'p>>,
        ty: Ty,
        target: &mut String,
    ) {
        target.push_str(opening);
        for (rank, value) in values.enumerate() {
            if rank > 0 {
                target.push_str(", ");
            }
            self.write_part(value, ty, Within::List, target);
        }
        target.push(']');
    }

    fn write_data(
        &self,
        value: &Value<'_>,
        ty: Ty,
        rank: u32,
        within: Within,
        target: &mut String,
    ) {
        let variant = self.variant(ty, rank);
        let is_shape = self.types.data(ty).is_some_and(|(_, one, _)| one.is_shape);
        let has_parentheses = match within {
            Within::Nothing => false,
            Within::List => variant.fields.len() > 1 || is_shape && !variant.fields.is_empty(),
            Within::Data => !variant.fields.is_empty(),
        };
        if has_parentheses {
            target.push('(');
        }
        target.push_str(&variant.name);
        for (rank, (field, value)) in variant.fields.iter().zip(value.parts()).enumerate() {
            target.push_str(match (rank, is_shape) {
                (0, true) => " at ",
                (0, false) => " ",
                _ => ", ",
            });
            if is_shape {
                target.push_str(&field.name);
                target.push_str(" = ");
            }
            self.write_part(value, field.ty, Within::Data, target);
        }
        if has_parentheses {
            target.push(')');
        }
    }
}
