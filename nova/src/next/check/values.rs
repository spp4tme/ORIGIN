//! Calculs : le type de chaque valeur, d'après ce qui l'entoure si elle n'en a pas seule.

use std::rc::Rc;

use super::statements::Body;
use super::{Checker, TypeNames, closest, plural};
use crate::diagnostic::Code;
use crate::next::syntax::{self, ExpressionKind, Operation, Operator, Piece, Place, Sign, Word};
use crate::next::typed::{Expression, Kind, Measure, Role};
use crate::next::types::{self, Field, Ty, Types};

/// Plus grand entier dont tous les précédents ont un réel exact.
const MAX_EXACT_REAL: u64 = 1 << 53;
/// De même sur 32 bits.
const MAX_EXACT_REAL32: u64 = 1 << 24;

/// Nom, type et valeur d'un champ à remplir.
type Given<'e> = (&'e Field, &'e syntax::Expression);

impl Checker<'_> {
    /// Une valeur de ce type exactement.
    pub(super) fn coerce(
        &mut self,
        body: &mut Body,
        expression: &syntax::Expression,
        expected: Ty,
    ) -> Expression {
        let mut value = self.value(body, expression, Some(expected));
        if value.ty != expected && value.ty != Ty::UNKNOWN && expected != Ty::UNKNOWN {
            self.mismatch(expression.place, expected, value.ty);
            value.ty = expected;
        }
        value
    }

    pub(super) fn mismatch(&mut self, place: Place, expected: Ty, found: Ty) {
        let types = &self.types;
        let (wanted, name) = (types.name(expected), types.name(found));
        let holds = |ty: Ty, inner: Ty| {
            types
                .data(ty)
                .is_some_and(|(_, _, of)| of.first() == Some(&inner))
        };
        let help = if found == Ty::NOTHING {
            Some("cette opération ne donne aucune valeur".to_string())
        } else if types.is_number(expected) && types.is_number(found) {
            let is_whole = types.is_real(found) && !types.is_real(expected);
            Some(match is_whole {
                true => "choisissez l'arrondi : floor, ceiling, round ou truncate".to_string(),
                false => format!("convertissez avec « : {wanted} »"),
            })
        } else if expected == Ty::TEXT {
            Some("écrivez cette valeur dans un texte, comme \"total : {n}\"".to_string())
        } else if holds(found, expected) {
            Some(
                "examinez chaque cas avec inspect, ou donnez une autre valeur avec otherwise"
                    .into(),
            )
        } else if holds(expected, found) {
            Some("mettez cette valeur dans son cas, comme (some x) ou (ok x)".to_string())
        } else {
            None
        };
        let message = format!("« {wanted} » attendu, « {name} » trouvé");
        match help {
            Some(help) => self.fail_with(place, Code::WrongType, message, &help),
            None => self.fail(place, Code::WrongType, message),
        }
    }

    /// Valeur connue avant l'exécution.
    pub(super) fn constant(
        &mut self,
        file: usize,
        value: &syntax::Expression,
        expected: Option<Ty>,
    ) -> Expression {
        let mut body = Body {
            file,
            locals: Vec::new(),
            names: Vec::new(),
            types: TypeNames::default(),
            result: None,
            loops: Vec::new(),
            lambdas: 0,
        };
        let errors = self.errors.len();
        let folded = known_in_advance(value).then(|| {
            let typed = match expected {
                Some(ty) => self.coerce(&mut body, value, ty),
                None => self.value(&mut body, value, None),
            };
            let mut kind = fold(&typed, &self.constants)?;
            if matches!(kind, Kind::List(_) | Kind::Record(_) | Kind::Variant(..)) {
                self.constants.push(Expression { kind, ..typed });
                kind = Kind::Constant(self.constants.len() - 1);
            }
            Some(Expression { kind, ..typed })
        });
        folded.flatten().unwrap_or_else(|| {
            if self.errors.len() == errors {
                let message = "valeur connue à l'avance attendue";
                let help = "une constante est un nombre, un booléen, un texte, leur calcul, une forme, un \
                            cas, ou une liste qui n'en contient pas d'autre";
                self.fail_with(value.place, Code::NotConstant, message, help);
            }
            Expression {
                kind: Kind::Integer(0),
                ty: Ty::UNKNOWN,
                place: value.place,
            }
        })
    }

    /// Une valeur. `expected` précise le type de celles qui n'en ont pas seules, comme `[]`,
    /// `none` ou `5`.
    pub(super) fn value(
        &mut self,
        body: &mut Body,
        expression: &syntax::Expression,
        expected: Option<Ty>,
    ) -> Expression {
        let place = expression.place;
        let make = |kind, ty| Expression { kind, ty, place };
        let unknown = make(Kind::Boolean(false), Ty::UNKNOWN);
        match &expression.kind {
            ExpressionKind::Integer(value) => self.integer(place, *value, false, expected),
            ExpressionKind::Real(value) => {
                let is_short =
                    expected.is_some_and(|ty| *self.types.kind(ty) == types::Kind::Real32);
                match (is_short, expected) {
                    (true, Some(ty)) => make(Kind::Real(f64::from(*value as f32)), ty),
                    _ => make(Kind::Real(*value), Ty::REAL),
                }
            }
            ExpressionKind::Boolean(value) => make(Kind::Boolean(*value), Ty::BOOL),
            ExpressionKind::Text(pieces) => self.text(body, place, pieces),
            ExpressionKind::Name(name) => self.name(body, name, expected),
            ExpressionKind::Field { base, name } => self.field(body, place, base, name),
            ExpressionKind::Index {
                base,
                bracket,
                index,
            } => {
                let base = self.value(body, base, None);
                let (index, ty) = match *self.types.kind(base.ty) {
                    types::Kind::List(one) => (self.coerce(body, index, Ty::INT), one),
                    types::Kind::Map(key, value) => (self.coerce(body, index, key), value),
                    types::Kind::Unknown => return unknown,
                    _ => {
                        let name = self.types.name(base.ty);
                        let message = format!("« {name} » n'a pas de cases");
                        let help = match base.ty {
                            Ty::TEXT => "prenez une partie d'un texte avec « : slice 0, 3 »",
                            _ => "seuls une liste et un dictionnaire se lisent avec [ ]",
                        };
                        self.fail_with(*bracket, Code::WrongType, message, help);
                        return unknown;
                    }
                };
                Expression {
                    kind: Kind::Index(Box::new(base), Box::new(index)),
                    ty,
                    place: *bracket,
                }
            }
            ExpressionKind::Signed {
                sign: Sign::Not,
                operand,
                ..
            } => {
                let operand = self.coerce(body, operand, Ty::BOOL);
                make(Kind::Not(Box::new(operand)), Ty::BOOL)
            }
            ExpressionKind::Signed {
                sign: Sign::Minus,
                place: sign,
                operand,
            } => {
                if let ExpressionKind::Integer(value) = operand.kind {
                    return self.integer(place, value, true, expected);
                }
                let operand = self.value(body, operand, expected);
                let ty = operand.ty;
                let has_opposite = matches!(ty, Ty::INT | Ty::UNKNOWN) || self.types.is_real(ty);
                if !has_opposite {
                    let message = format!("« - » ne s'applique pas à « {} »", self.types.name(ty));
                    self.fail(*sign, Code::WrongType, message);
                    return unknown;
                }
                if let Kind::Real(value) = operand.kind {
                    return make(Kind::Real(-value), ty);
                }
                Expression {
                    kind: Kind::Negate(Box::new(operand)),
                    ty,
                    place: *sign,
                }
            }
            ExpressionKind::Operations { first, rest } => {
                self.operations(body, first, rest, expected)
            }
            ExpressionKind::Choose {
                condition,
                value,
                other,
            } => {
                let condition = self.coerce(body, condition, Ty::BOOL);
                let is_reversed = expected.is_none()
                    && self.needs_context(body, value)
                    && !self.needs_context(body, other);
                let (value, other) = if is_reversed {
                    let other = self.value(body, other, None);
                    (self.coerce(body, value, other.ty), other)
                } else {
                    let value = self.value(body, value, expected);
                    let other = self.coerce(body, other, value.ty);
                    (value, other)
                };
                let ty = value.ty;
                make(Kind::Choose(Box::new([condition, value, other])), ty)
            }
            ExpressionKind::Range {
                start,
                end,
                is_inclusive,
            } => {
                let start = self.coerce(body, start, Ty::INT);
                let end = self.coerce(body, end, Ty::INT);
                let kind = Kind::Range(Box::new(start), Box::new(end), *is_inclusive);
                make(kind, Ty::RANGE)
            }
            ExpressionKind::Chain { first, stages } => {
                self.chain(body, first.as_deref(), stages, expected)
            }
            ExpressionKind::Variant { name, values } => {
                self.variant(body, place, name, values, expected)
            }
            ExpressionKind::Build {
                module,
                name,
                fields,
            } => self.build(body, place, module.as_ref(), name, fields, expected),
            ExpressionKind::With { base, fields } => {
                let base = self.value(body, base, expected);
                let Some(known) = self.types.fields(base.ty) else {
                    if base.ty != Ty::UNKNOWN {
                        let name = self.types.name(base.ty);
                        let message = format!("« {name} » n'a pas de champs à changer");
                        self.fail(place, Code::WrongType, message);
                    }
                    return unknown;
                };
                let mut changed: Vec<(usize, Expression)> = Vec::new();
                for (name, value) in fields {
                    let Some(rank) = self.find_field(base.ty, &known, name) else {
                        self.value(body, value, None);
                        continue;
                    };
                    let value = self.coerce(body, value, known[rank].ty);
                    if changed.iter().any(|(changed, _)| *changed == rank) {
                        self.repeated_field(name);
                    }
                    changed.push((rank, value));
                }
                let ty = base.ty;
                make(Kind::With(Box::new(base), changed), ty)
            }
            ExpressionKind::List(values) => self.list(body, place, values, expected),
            ExpressionKind::Filled {
                kind,
                members,
                values,
            } => self.filled(body, place, (kind, members, values), expected),
            ExpressionKind::Empty(kind) => {
                let mut names = std::mem::take(&mut body.types);
                let ty = self.resolve(body.file, kind, &mut names);
                body.types = names;
                make(Kind::Empty, ty)
            }
            ExpressionKind::Action { .. } => {
                let message = "une action ne se donne qu'à une opération qui en attend une";
                let help = "par exemple : values : keep (n gives n > 0)";
                self.fail_with(place, Code::WrongType, message, help);
                unknown
            }
        }
    }

    /// Entier écrit, du type attendu si c'en est un qui le contient.
    fn integer(
        &mut self,
        place: Place,
        magnitude: u64,
        is_negative: bool,
        expected: Option<Ty>,
    ) -> Expression {
        let ty = expected.filter(|ty| self.types.is_number(*ty));
        let ty = ty.unwrap_or(Ty::INT);
        let make = |kind| Expression { kind, ty, place };
        let sign = if is_negative { "-" } else { "" };
        if self.types.is_real(ty) {
            let limit = match ty {
                Ty::REAL => MAX_EXACT_REAL,
                _ => MAX_EXACT_REAL32,
            };
            if magnitude > limit {
                let message = format!("{sign}{magnitude} n'a pas de réel exact assuré");
                let help = "écrivez-le avec un point pour accepter son arrondi, comme 1e20 ou 5.0";
                self.fail_with(place, Code::IntegerOutOfRange, message, help);
            }
            let value = magnitude as f64;
            return make(Kind::Real(if is_negative { -value } else { value }));
        }
        let (low, high) = self.types.bounds(ty).unwrap_or((i64::MIN, i64::MAX));
        let value = if is_negative {
            0_i64.checked_sub_unsigned(magnitude)
        } else {
            i64::try_from(magnitude).ok()
        };
        let value = value.filter(|value| (low..=high).contains(value));
        let Some(value) = value else {
            let name = self.types.name(ty);
            let message = format!("{sign}{magnitude} ne tient pas dans « {name} »");
            let help = format!("ce type va de {low} à {high}");
            self.fail_with(place, Code::IntegerOutOfRange, message, &help);
            return make(Kind::Integer(0));
        };
        make(Kind::Integer(value))
    }

    fn text(&mut self, body: &mut Body, place: Place, pieces: &[Piece]) -> Expression {
        let make = |kind| Expression {
            kind,
            ty: Ty::TEXT,
            place,
        };
        match pieces {
            [] => return make(Kind::Text(Rc::from(""))),
            [Piece::Written(text)] => return make(Kind::Text(text.clone())),
            _ => {}
        }
        let mut parts = Vec::with_capacity(pieces.len());
        for piece in pieces {
            parts.push(match piece {
                Piece::Written(text) => make(Kind::Text(text.clone())),
                Piece::Value(value) => {
                    let place = value.place;
                    let value = self.value(body, value, None);
                    self.require_shown(&value, place);
                    value
                }
            });
        }
        make(Kind::Join(parts))
    }

    /// Refuse d'écrire dans un texte ce qui n'est pas une valeur.
    fn require_shown(&mut self, value: &Expression, place: Place) {
        let is_shown = self.types.is_data(value.ty) || matches!(value.ty, Ty::RANGE | Ty::UNKNOWN);
        if !is_shown {
            let message = format!("« {} » ne s'écrit pas", self.types.name(value.ty));
            self.fail(place, Code::WrongType, message);
        }
    }

    pub(super) fn find_local(&self, body: &Body, name: &str) -> Option<usize> {
        let known = body.names.iter().find(|(known, ..)| &**known == name);
        known.map(|(_, local, _)| *local)
    }

    /// Variable, constante ou variante sans valeur.
    fn name(&mut self, body: &mut Body, name: &Word, expected: Option<Ty>) -> Expression {
        let place = name.place;
        if let Some(local) = self.find_local(body, &name.text) {
            let ty = body.locals[local].ty;
            if matches!(self.types.kind(ty), types::Kind::Action(..)) {
                let message = format!("« {} » est une action, pas une valeur", name.text);
                let help = format!("appliquez-la à une valeur : x : {}", name.text);
                self.fail_with(place, Code::WrongKindOfName, message, &help);
                return Expression {
                    kind: Kind::Boolean(false),
                    ty: Ty::UNKNOWN,
                    place,
                };
            }
            return Expression {
                kind: Kind::Local(local),
                ty,
                place,
            };
        }
        if let Some(constant) = self.scopes[body.file].constants.get(&name.text) {
            return Expression {
                place,
                ..constant.clone()
            };
        }
        if self.choice_of(body.file, &name.text, expected).is_ok() {
            return self.variant(body, place, name, &[], expected);
        }
        self.unknown_name(body, name);
        Expression {
            kind: Kind::Boolean(false),
            ty: Ty::UNKNOWN,
            place,
        }
    }

    fn unknown_name(&mut self, body: &Body, name: &Word) {
        let scope = &self.scopes[body.file];
        let text = &*name.text;
        let is_operation =
            scope.operations.contains_key(&name.text) || self.library.contains_key(text);
        if is_operation {
            let message = format!("« {text} » est une opération, pas une valeur");
            let help = format!("elle suit sa valeur : x : {text}");
            self.fail_with(name.place, Code::WrongKindOfName, message, &help);
            return;
        }
        let locals = body.names.iter().map(|(name, ..)| name.to_string());
        let constants = scope.constants.keys().map(|name| name.to_string());
        let help = match closest(text, locals.chain(constants)) {
            Some(near) => format!("« {near} » existe"),
            None => format!("donnez-lui une valeur avant : {text} is 5"),
        };
        let message = format!("nom « {text} » inconnu");
        self.fail_with(name.place, Code::UnknownName, message, &help);
    }

    /// Champ d'une forme, mesure d'une collection ou constante d'un module.
    fn field(
        &mut self,
        body: &mut Body,
        place: Place,
        base: &syntax::Expression,
        name: &Word,
    ) -> Expression {
        if let ExpressionKind::Name(module) = &base.kind {
            let is_module = self.scopes[body.file].modules.get(&module.text).copied();
            if let Some(file) = is_module.filter(|_| self.find_local(body, &module.text).is_none())
            {
                if let Some(constant) = self.scopes[file].constants.get(&name.text) {
                    return Expression {
                        place,
                        ..constant.clone()
                    };
                }
                let message = format!("constante « {} » inconnue", name.text);
                let mut types = self.scopes[file].types.values();
                let is_case = types.any(|rank| {
                    let mut variants = self.types.definitions[*rank].variants.iter();
                    variants.any(|variant| variant.name == name.text)
                });
                let help = match is_case {
                    true => format!("un cas s'écrit sans son module : {}", name.text),
                    false => format!(
                        "une opération de ce module s'emploie ainsi : x : {}.{}",
                        module.text, name.text
                    ),
                };
                self.fail_with(name.place, Code::UnknownName, message, &help);
                return Expression {
                    kind: Kind::Boolean(false),
                    ty: Ty::UNKNOWN,
                    place,
                };
            }
        }
        let base = self.value(body, base, None);
        let place = name.place;
        let measure = match (self.types.kind(base.ty), &*name.text) {
            (types::Kind::Text, "bytes") => Some(Measure::Bytes),
            (types::Kind::Text, "chars") => Some(Measure::Characters),
            (
                types::Kind::List(_)
                | types::Kind::Map(..)
                | types::Kind::Set(_)
                | types::Kind::Queue(_),
                "length",
            ) => Some(Measure::Length),
            _ => None,
        };
        if let Some(measure) = measure {
            return Expression {
                kind: Kind::Measure(measure, Box::new(base)),
                ty: Ty::INT,
                place,
            };
        }
        let unknown = Expression {
            kind: Kind::Boolean(false),
            ty: Ty::UNKNOWN,
            place,
        };
        if base.ty == Ty::UNKNOWN {
            return unknown;
        }
        let Some(fields) = self.types.fields(base.ty) else {
            let owner = self.types.name(base.ty);
            let message = format!("« {owner} » n'a pas de champ « {} »", name.text);
            let help = match self.types.kind(base.ty) {
                types::Kind::Text => "un texte a deux mesures : .bytes et .chars",
                types::Kind::Data(..) => "examinez chaque cas avec inspect",
                types::Kind::List(_) => "une liste a une mesure : .length",
                _ => "seule une forme, déclarée avec shape, a des champs",
            };
            self.fail_with(place, Code::UnknownField, message, help);
            return unknown;
        };
        match self.find_field(base.ty, &fields, name) {
            Some(rank) => Expression {
                kind: Kind::Field(Box::new(base), rank),
                ty: fields[rank].ty,
                place,
            },
            None => unknown,
        }
    }

    fn find_field(&mut self, owner: Ty, fields: &[Field], name: &Word) -> Option<usize> {
        let rank = fields.iter().position(|field| field.name == name.text);
        if rank.is_none() {
            let owner = self.types.name(owner);
            let message = format!("« {owner} » n'a pas de champ « {} »", name.text);
            let names = fields.iter().map(|field| field.name.to_string());
            let help = match closest(&name.text, names.clone()) {
                Some(near) => format!("« {near} » existe"),
                None => format!("ses champs sont : {}", names.collect::<Vec<_>>().join(", ")),
            };
            self.fail_with(name.place, Code::UnknownField, message, &help);
        }
        rank
    }

    fn repeated_field(&mut self, name: &Word) {
        let message = format!("le champ « {} » est rempli deux fois", name.text);
        self.fail(name.place, Code::WrongFields, message);
    }

    /// Vrai si cette valeur n'a pas de type à elle seule.
    pub(super) fn needs_context(&self, body: &Body, expression: &syntax::Expression) -> bool {
        let is_built_in = |name: &Word| {
            let known = self.types.definitions[..=Types::READING].iter();
            let mut variants = known.flat_map(|one| &one.variants);
            variants.any(|variant| variant.name == name.text)
        };
        match &expression.kind {
            ExpressionKind::Integer(_) => true,
            ExpressionKind::Signed {
                sign: Sign::Minus,
                operand,
                ..
            } => self.needs_context(body, operand),
            ExpressionKind::Operations { first, rest } => {
                matches!(
                    rest[0].operator,
                    Operator::Add
                        | Operator::Subtract
                        | Operator::Multiply
                        | Operator::Divide
                        | Operator::Remainder
                ) && self.needs_context(body, first)
                    && rest
                        .iter()
                        .all(|one| self.needs_context(body, &one.operand))
            }
            ExpressionKind::List(values) => {
                values.iter().all(|value| self.needs_context(body, value))
            }
            ExpressionKind::Choose { value, other, .. } => {
                self.needs_context(body, value) && self.needs_context(body, other)
            }
            ExpressionKind::Name(name) => {
                self.find_local(body, &name.text).is_none()
                    && !self.scopes[body.file].constants.contains_key(&name.text)
                    && is_built_in(name)
            }
            ExpressionKind::Variant { name, .. } => is_built_in(name),
            _ => false,
        }
    }

    /// Parmi des valeurs du même type, la première qui en a un seule. À défaut, la première qui
    /// en a un par défaut, comme 5 ou [5].
    fn anchor<'e>(
        &self,
        body: &Body,
        values: impl Iterator<Item = &'e syntax::Expression> + Clone,
    ) -> Option<usize> {
        let mut again = values.clone();
        let typed = again.position(|one| !self.needs_context(body, one));
        typed.or_else(|| values.clone().position(|one| self.has_default(body, one)))
    }

    /// Vrai si cette valeur trouve un type sans aide, même s'il pourrait en être un autre.
    fn has_default(&self, body: &Body, expression: &syntax::Expression) -> bool {
        if !self.needs_context(body, expression) {
            return true;
        }
        match &expression.kind {
            ExpressionKind::List(values) => values.iter().any(|one| self.has_default(body, one)),
            ExpressionKind::Choose { value, other, .. } => {
                self.has_default(body, value) || self.has_default(body, other)
            }
            ExpressionKind::Name(name) => self.is_complete(body, name, &[]),
            ExpressionKind::Variant { name, values } => self.is_complete(body, name, values),
            _ => true,
        }
    }

    /// Vrai si ces valeurs suffisent à trouver le type de ce cas : `some 5`, mais pas `ok 5`.
    fn is_complete(&self, body: &Body, name: &Word, values: &[syntax::Expression]) -> bool {
        let Ok((_, _, bound)) = self.choice_of(body.file, &name.text, None) else {
            return true;
        };
        bound.len() <= values.len() && values.iter().all(|one| self.has_default(body, one))
    }

    /// Type que partagent des valeurs, d'après la première qui en a un. Des entiers écrits avant
    /// un texte annoncent des entiers : c'est le texte qui est de trop.
    fn settled_by<'e>(
        &mut self,
        before: impl IntoIterator<Item = &'e syntax::Expression>,
        first: &syntax::Expression,
        ty: Ty,
    ) -> Ty {
        let is_integer = |one: &syntax::Expression| match &one.kind {
            ExpressionKind::Integer(_) => true,
            ExpressionKind::Signed { operand, .. } => {
                matches!(operand.kind, ExpressionKind::Integer(_))
            }
            _ => false,
        };
        if ty == Ty::UNKNOWN || self.types.is_number(ty) || !before.into_iter().any(is_integer) {
            return ty;
        }
        self.mismatch(first.place, Ty::INT, ty);
        Ty::INT
    }

    /// Opérations de même priorité. La première valeur qui a un type le donne aux autres.
    fn operations(
        &mut self,
        body: &mut Body,
        first: &syntax::Expression,
        rest: &[Operation],
        expected: Option<Ty>,
    ) -> Expression {
        let operands: Vec<&syntax::Expression> = [first]
            .into_iter()
            .chain(rest.iter().map(|one| &one.operand))
            .collect();
        if let (Operator::Subtract, ExpressionKind::Name(name)) = (rest[0].operator, &first.kind) {
            if self.is_case_with_values(body, name, expected) {
                let message = format!("« - » soustrait, et « {} » n'est pas un nombre", name.text);
                let help = format!("donnez-lui un nombre négatif ainsi : {} (-3)", name.text);
                self.fail_with(rest[0].place, Code::WrongType, message, &help);
                return Expression {
                    kind: Kind::Boolean(false),
                    ty: Ty::UNKNOWN,
                    place: first.place,
                };
            }
        }
        let is_logic = matches!(rest[0].operator, Operator::Or | Operator::And);
        let is_comparison = matches!(
            rest[0].operator,
            Operator::Equal
                | Operator::Different
                | Operator::Less
                | Operator::AtMost
                | Operator::More
                | Operator::AtLeast
        );
        let mut shared = match () {
            () if is_logic => Some(Ty::BOOL),
            () if is_comparison => None,
            () => expected.filter(|ty| *ty != Ty::UNKNOWN),
        };
        let mut values: Vec<Option<Expression>> = operands.iter().map(|_| None).collect();
        let anchor = self.anchor(body, operands.iter().copied());
        if let Some(rank) = anchor.filter(|_| !is_logic) {
            let value = self.value(body, operands[rank], shared);
            let before = operands[..rank].iter().copied();
            shared = Some(match shared {
                None => self.settled_by(before, operands[rank], value.ty),
                Some(_) => value.ty,
            });
            values[rank] = Some(value);
        }
        for (rank, operand) in operands.iter().enumerate() {
            if values[rank].is_some() {
                continue;
            }
            let value = match shared {
                Some(ty) => self.coerce(body, operand, ty),
                None => self.value(body, operand, None),
            };
            shared = Some(value.ty);
            values[rank] = Some(value);
        }
        let ty = shared.unwrap_or(Ty::UNKNOWN);
        let mut values = values.into_iter().flatten();
        let Some(mut result) = values.next() else {
            unreachable!("une opération a toujours une première valeur")
        };
        let known = self.errors.len();
        for (operation, value) in rest.iter().zip(values) {
            let is_allowed = ty == Ty::UNKNOWN || self.allows(operation.operator, ty);
            if !is_allowed && self.errors.len() == known {
                let symbol = operation.operator.symbol();
                let message = format!(
                    "« {symbol} » ne s'applique pas à « {} »",
                    self.types.name(ty)
                );
                let help = match operation.operator {
                    Operator::Equal | Operator::Different => "ces valeurs ne se comparent pas",
                    _ if is_comparison => "l'ordre vaut pour les nombres et les textes",
                    Operator::Add => "« + » vaut pour les nombres, les textes et les listes",
                    _ => "ce calcul demande des nombres",
                };
                self.fail_with(operation.place, Code::WrongType, message, help);
            }
            result = Expression {
                kind: Kind::Calculate(operation.operator, Box::new(result), Box::new(value)),
                ty: if is_comparison { Ty::BOOL } else { ty },
                place: operation.place,
            };
        }
        result
    }

    fn allows(&self, operator: Operator, ty: Ty) -> bool {
        match operator {
            Operator::Or | Operator::And => ty == Ty::BOOL,
            Operator::Equal | Operator::Different => self.types.is_data(ty) || ty == Ty::RANGE,
            Operator::Less | Operator::AtMost | Operator::More | Operator::AtLeast => {
                self.types.is_ordered(ty)
            }
            Operator::Add => {
                let is_list = matches!(self.types.kind(ty), types::Kind::List(_));
                self.types.is_number(ty) || ty == Ty::TEXT || is_list
            }
            Operator::Remainder => self.types.bounds(ty).is_some(),
            Operator::Subtract | Operator::Multiply | Operator::Divide => self.types.is_number(ty),
        }
    }

    fn list(
        &mut self,
        body: &mut Body,
        place: Place,
        values: &[syntax::Expression],
        expected: Option<Ty>,
    ) -> Expression {
        let mut shared = expected.and_then(|ty| match self.types.kind(ty) {
            types::Kind::List(one) => Some(*one),
            _ => None,
        });
        let mut checked: Vec<Option<Expression>> = values.iter().map(|_| None).collect();
        let anchor = self.anchor(body, values.iter());
        if let (None, Some(rank)) = (shared, anchor) {
            let value = self.value(body, &values[rank], None);
            shared = Some(self.settled_by(&values[..rank], &values[rank], value.ty));
            checked[rank] = Some(value);
        }
        for (rank, value) in values.iter().enumerate() {
            if checked[rank].is_some() {
                continue;
            }
            let value = match shared {
                Some(ty) => self.coerce(body, value, ty),
                None => self.value(body, value, None),
            };
            shared = Some(value.ty);
            checked[rank] = Some(value);
        }
        let Some(one) = shared else {
            let message = "type des valeurs de cette liste inconnu";
            let help = "écrivez-le, comme : items is list of int";
            self.fail_with(place, Code::UnknownKind, message, help);
            return Expression {
                kind: Kind::Empty,
                ty: Ty::UNKNOWN,
                place,
            };
        };
        if !self.types.is_data(one) && one != Ty::UNKNOWN {
            let message = format!("une liste ne garde pas « {} »", self.types.name(one));
            self.fail(place, Code::WrongType, message);
        }
        Expression {
            kind: Kind::List(checked.into_iter().flatten().collect()),
            ty: self.types.list(one),
            place,
        }
    }

    /// Dictionnaire, ensemble ou file écrits avec leurs valeurs.
    fn filled(
        &mut self,
        body: &mut Body,
        place: Place,
        (kind, members, values): (&Word, &[syntax::Expression], &[syntax::Expression]),
        expected: Option<Ty>,
    ) -> Expression {
        let (first, second) = match expected.map(|ty| self.types.kind(ty)) {
            Some(types::Kind::Map(key, value)) if &*kind.text == "map" => {
                (Some(*key), Some(*value))
            }
            Some(types::Kind::Set(one)) if &*kind.text == "set" => (Some(*one), None),
            Some(types::Kind::Queue(one)) if &*kind.text == "queue" => (Some(*one), None),
            _ => (None, None),
        };
        let unknown = Expression {
            kind: Kind::Empty,
            ty: Ty::UNKNOWN,
            place,
        };
        if members.is_empty() && first.is_none() {
            let message = "type de cette collection vide inconnu";
            let help = match &*kind.text {
                "map" => "écrivez-le, comme : map of text, int",
                "set" => "écrivez-le, comme : set of int",
                _ => "écrivez-le, comme : queue of int",
            };
            self.fail_with(place, Code::UnknownKind, message, help);
            return unknown;
        }
        // Chaque côté se contrôle comme une liste : ses valeurs ont toutes le même type.
        let mut listed = |checker: &mut Self, values: &[syntax::Expression], one: Option<Ty>| {
            let expected = one.map(|one| checker.types.list(one));
            let list = checker.list(body, place, values, expected);
            let one = match checker.types.kind(list.ty) {
                types::Kind::List(one) => *one,
                _ => Ty::UNKNOWN,
            };
            match list.kind {
                Kind::List(values) => (one, values),
                _ => (one, Vec::new()),
            }
        };
        let (key, members) = listed(self, members, first);
        if &*kind.text != "queue" && !self.allows_key(place, key) {
            return unknown;
        }
        let (ty, filled) = match &*kind.text {
            "map" => {
                let (value, values) = listed(self, values, second);
                let pairs = members.into_iter().zip(values);
                let filled = pairs.flat_map(|(key, value)| [key, value]).collect();
                (self.types.intern(types::Kind::Map(key, value)), filled)
            }
            "set" => (self.types.intern(types::Kind::Set(key)), members),
            _ => (self.types.intern(types::Kind::Queue(key)), members),
        };
        Expression {
            kind: Kind::Filled(filled),
            ty,
            place,
        }
    }

    // --- Formes et choix ---

    /// Choix auquel appartient cette variante, son rang, et les types déjà connus. Une erreur
    /// donne le nombre de choix possibles.
    fn choice_of(
        &self,
        file: usize,
        name: &str,
        expected: Option<Ty>,
    ) -> Result<(usize, usize, Vec<Option<Ty>>), usize> {
        let rank_in = |choice: usize| {
            let choice = &self.types.definitions[choice];
            let mut variants = choice.variants.iter();
            let rank = variants.position(|variant| &*variant.name == name);
            rank.filter(|_| !choice.is_shape)
        };
        if let Some((choice, _, arguments)) = expected.and_then(|ty| self.types.data(ty)) {
            if let Some(rank) = rank_in(choice) {
                let known = arguments.iter().map(|ty| Some(*ty)).collect();
                return Ok((choice, rank, known));
            }
        }
        let own = [&self.scopes[file]].into_iter();
        let modules = self.scopes[file].modules.values();
        let modules = modules.map(|module| &self.scopes[*module]);
        for scopes in [own.collect::<Vec<_>>(), modules.collect()] {
            let choices = scopes.into_iter().flat_map(|scope| scope.types.values());
            let mut found: Vec<(usize, usize)> = choices
                .filter_map(|choice| Some((*choice, rank_in(*choice)?)))
                .collect();
            found.dedup();
            match found[..] {
                [] => {}
                [(choice, rank)] => {
                    let parameters = self.types.definitions[choice].parameters;
                    return Ok((choice, rank, vec![None; parameters]));
                }
                _ => return Err(found.len()),
            }
        }
        let built_in = (0..=Types::ROW).find_map(|choice| Some((choice, rank_in(choice)?)));
        let (choice, rank) = built_in.ok_or(0_usize)?;
        let parameters = self.types.definitions[choice].parameters;
        Ok((choice, rank, vec![None; parameters]))
    }

    /// Vrai si ce nom est celui d'un cas qui porte des valeurs, et de rien d'autre.
    fn is_case_with_values(&self, body: &Body, name: &Word, expected: Option<Ty>) -> bool {
        self.find_local(body, &name.text).is_none()
            && !self.scopes[body.file].constants.contains_key(&name.text)
            && self
                .choice_of(body.file, &name.text, expected)
                .is_ok_and(|(choice, rank, _)| {
                    !self.types.definitions[choice].variants[rank]
                        .fields
                        .is_empty()
                })
    }

    fn variant(
        &mut self,
        body: &mut Body,
        place: Place,
        name: &Word,
        values: &[syntax::Expression],
        expected: Option<Ty>,
    ) -> Expression {
        let unknown = Expression {
            kind: Kind::Boolean(false),
            ty: Ty::UNKNOWN,
            place,
        };
        let (choice, rank, mut bound) = match self.choice_of(body.file, &name.text, expected) {
            Ok(found) => found,
            Err(count) => {
                for value in values {
                    self.value(body, value, None);
                }
                if count > 0 {
                    let message = format!("« {} » appartient à {count} choix", name.text);
                    let help = "annoncez lequel, comme : event Event is quit";
                    self.fail_with(name.place, Code::UnknownKind, message, help);
                    return unknown;
                }
                let scope = &self.scopes[body.file];
                let is_operation = scope.operations.contains_key(&name.text)
                    || self.library.contains_key(&*name.text);
                if is_operation {
                    let message = format!("« {} » suit sa valeur", name.text);
                    let help = format!("écrivez : valeur : {}", name.text);
                    self.fail_with(name.place, Code::WrongKindOfName, message, &help);
                } else {
                    let message = format!("cas « {} » inconnu", name.text);
                    let help = "un nom suivi d'une valeur désigne un cas, comme : ok 5";
                    self.fail_with(name.place, Code::UnknownName, message, help);
                }
                return unknown;
            }
        };
        let fields = self.types.definitions[choice].variants[rank].fields.clone();
        if values.len() != fields.len() {
            let message = format!(
                "« {} » porte {} valeur{}, {} donnée{}",
                name.text,
                fields.len(),
                plural(fields.len()),
                values.len(),
                plural(values.len())
            );
            let help = match fields.len() {
                0 | 1 => "",
                _ => "entre deux virgules, mettez-le entre parenthèses, comme (moved 3, 4)",
            };
            match help {
                "" => self.fail(name.place, Code::WrongArgumentCount, message),
                help => self.fail_with(name.place, Code::WrongArgumentCount, message, help),
            }
            return unknown;
        }
        let given: Vec<Given> = fields.iter().zip(values).collect();
        let values = self.fill(body, &given, &mut bound);
        let ty = self.settle(place, choice, &bound);
        Expression {
            kind: Kind::Variant(rank, values),
            ty,
            place,
        }
    }

    /// Valeur de chaque champ. Un type au choix est fixé par la première qui l'emploie.
    fn fill(
        &mut self,
        body: &mut Body,
        given: &[Given<'_>],
        bound: &mut [Option<Ty>],
    ) -> Vec<Expression> {
        let mut values = Vec::with_capacity(given.len());
        for (field, value) in given {
            if self.types.is_known(field.ty, bound) {
                let known: Vec<Ty> = bound.iter().map(|ty| ty.unwrap_or(Ty::UNKNOWN)).collect();
                let expected = self.types.substitute(field.ty, &known);
                values.push(self.coerce(body, value, expected));
                continue;
            }
            let place = value.place;
            let value = self.value(body, value, None);
            if !self.types.is_data(value.ty) && value.ty != Ty::UNKNOWN {
                let message = format!("« {} » ne se garde pas", self.types.name(value.ty));
                self.fail(place, Code::WrongType, message);
            } else if !self.types.unify(field.ty, value.ty, bound) {
                self.mismatch(place, field.ty, value.ty);
            }
            values.push(value);
        }
        values
    }

    /// Type d'une forme ou d'un choix, une fois ses types trouvés.
    fn settle(&mut self, place: Place, definition: usize, bound: &[Option<Ty>]) -> Ty {
        let Some(arguments) = bound.iter().copied().collect::<Option<Vec<Ty>>>() else {
            let name = self.types.definitions[definition].name.clone();
            let message = format!("type complet de « {name} » inconnu ici");
            let help = match &*name {
                "maybe" => "annoncez-le, comme : found maybe of int is none",
                "outcome" => "annoncez-le, comme : result outcome of int, text is ok 5",
                _ => "annoncez-le entre le nom et is",
            };
            self.fail_with(place, Code::UnknownKind, message, help);
            return Ty::UNKNOWN;
        };
        self.types.intern(types::Kind::Data(definition, arguments))
    }

    fn build(
        &mut self,
        body: &mut Body,
        place: Place,
        module: Option<&Word>,
        name: &Word,
        fields: &[(Word, syntax::Expression)],
        expected: Option<Ty>,
    ) -> Expression {
        let unknown = Expression {
            kind: Kind::Boolean(false),
            ty: Ty::UNKNOWN,
            place,
        };
        let file = match module {
            Some(module) => self.module(body.file, module),
            None => Some(body.file),
        };
        let known = file.map(|file| self.scopes[file].types.get(&name.text).copied());
        let Some(Some(shape)) = known else {
            if known.is_some() {
                let message = format!("forme « {} » inconnue", name.text);
                let names = self.scopes[body.file].types.keys();
                let help = match closest(&name.text, names.map(|name| name.to_string())) {
                    Some(near) => format!("« {near} » existe"),
                    None => format!("déclarez-la avec : shape {}", name.text),
                };
                self.fail_with(name.place, Code::UnknownName, message, &help);
            }
            for (_, value) in fields {
                self.value(body, value, None);
            }
            return unknown;
        };
        if !self.types.definitions[shape].is_shape {
            let message = format!("« {} » est un choix, pas une forme", name.text);
            let help = "écrivez directement l'un de ses cas";
            self.fail_with(name.place, Code::WrongKindOfName, message, help);
            return unknown;
        }
        let mut bound = match expected.and_then(|ty| self.types.data(ty)) {
            Some((rank, _, arguments)) if rank == shape => {
                arguments.iter().map(|ty| Some(*ty)).collect()
            }
            _ => vec![None; self.types.definitions[shape].parameters],
        };
        // Vide si la déclaration est déjà refusée.
        let Some(known) = self.types.definitions[shape].variants.first() else {
            return unknown;
        };
        let known = known.fields.clone();
        let owner = self.types.intern(types::Kind::Data(shape, Vec::new()));
        let mut ranks: Vec<usize> = Vec::new();
        let mut given: Vec<Given> = Vec::new();
        for (name, value) in fields {
            let Some(rank) = self.find_field(owner, &known, name) else {
                self.value(body, value, None);
                continue;
            };
            if ranks.contains(&rank) {
                self.repeated_field(name);
                continue;
            }
            ranks.push(rank);
            given.push((&known[rank], value));
        }
        let missing = (0..known.len()).filter(|rank| !ranks.contains(rank));
        let missing: Vec<&str> = missing.map(|rank| &*known[rank].name).collect();
        if !missing.is_empty() {
            let count = missing.len();
            let message = format!(
                "champ{} manquant{} : {}",
                plural(count),
                plural(count),
                missing.join(", ")
            );
            let help = "chaque champ reçoit une valeur à la construction";
            self.fail_with(name.place, Code::WrongFields, message, help);
        }
        let values = self.fill(body, &given, &mut bound);
        let ty = self.settle(place, shape, &bound);
        Expression {
            kind: Kind::Record(ranks.into_iter().zip(values).collect()),
            ty,
            place,
        }
    }

    // --- Endroits modifiables ---

    /// Refuse de changer ce qui n'est pas déclaré avec `state`.
    pub(super) fn require_mutable(&mut self, body: &Body, target: &Expression, action: &str) {
        if target.ty == Ty::UNKNOWN {
            return;
        }
        let Some((local, _)) = target.path() else {
            let message = format!("seule une variable peut {action}");
            self.fail(target.place, Code::ImmutableVariable, message);
            return;
        };
        let local = &body.locals[local];
        let is_mutable = matches!(local.role, Role::Owned { is_state: true } | Role::Exclusive);
        if !is_mutable {
            let name = &local.name;
            let message = format!("« {name} » est fixe, elle ne peut pas {action}");
            let help = format!("déclarez-la avec state : state {name} is …");
            self.fail_with(target.place, Code::ImmutableVariable, message, &help);
        }
    }
}

/// Vrai si ce calcul s'écrit sans opération, sans collection et sans cas.
fn known_in_advance(value: &syntax::Expression) -> bool {
    match &value.kind {
        ExpressionKind::Integer(_)
        | ExpressionKind::Real(_)
        | ExpressionKind::Boolean(_)
        | ExpressionKind::Name(_) => true,
        ExpressionKind::Text(pieces) => {
            let mut pieces = pieces.iter();
            pieces.all(|piece| matches!(piece, Piece::Written(_)))
        }
        ExpressionKind::Field { base, .. } => matches!(base.kind, ExpressionKind::Name(_)),
        ExpressionKind::Empty(_) => true,
        ExpressionKind::List(values) | ExpressionKind::Variant { values, .. } => {
            values.iter().all(known_in_advance)
        }
        ExpressionKind::Build { fields, .. } => {
            fields.iter().all(|(_, value)| known_in_advance(value))
        }
        ExpressionKind::Signed { operand, .. } => known_in_advance(operand),
        ExpressionKind::Operations { first, rest } => {
            known_in_advance(first) && rest.iter().all(|one| known_in_advance(&one.operand))
        }
        _ => false,
    }
}

/// Valeur d'un calcul qui n'emploie que des constantes. `known` contient celles qui sont composées.
fn fold(value: &Expression, known: &[Expression]) -> Option<Kind> {
    // Une valeur rangée dans une autre. Une liste ne s'y trouve jamais.
    let part = |one: &Expression| {
        let kind = fold(one, known).filter(|kind| !matches!(kind, Kind::List(_)))?;
        Some(Expression {
            kind,
            ..one.clone()
        })
    };
    Some(match &value.kind {
        Kind::Integer(_) | Kind::Real(_) | Kind::Boolean(_) | Kind::Text(_) => value.kind.clone(),
        Kind::Constant(rank) => known[*rank].kind.clone(),
        Kind::Empty => Kind::List(Vec::new()),
        Kind::List(values) => Kind::List(values.iter().map(part).collect::<Option<_>>()?),
        Kind::Variant(rank, values) => {
            Kind::Variant(*rank, values.iter().map(part).collect::<Option<_>>()?)
        }
        Kind::Record(fields) => {
            let fields = fields.iter().map(|(rank, one)| Some((*rank, part(one)?)));
            Kind::Record(fields.collect::<Option<_>>()?)
        }
        Kind::Negate(operand) => match fold(operand, known)? {
            Kind::Integer(value) => Kind::Integer(value.checked_neg()?),
            Kind::Real(value) => Kind::Real(-value),
            _ => return None,
        },
        Kind::Calculate(operator, left, right) => match (fold(left, known)?, fold(right, known)?) {
            (Kind::Integer(left), Kind::Integer(right)) if value.ty == Ty::INT => {
                Kind::Integer(match operator {
                    Operator::Add => left.checked_add(right)?,
                    Operator::Subtract => left.checked_sub(right)?,
                    Operator::Multiply => left.checked_mul(right)?,
                    Operator::Divide => left.checked_div(right)?,
                    Operator::Remainder => left.checked_rem(right)?,
                    _ => return None,
                })
            }
            (Kind::Real(left), Kind::Real(right)) if value.ty == Ty::REAL => {
                Kind::Real(match operator {
                    Operator::Add => left + right,
                    Operator::Subtract => left - right,
                    Operator::Multiply => left * right,
                    Operator::Divide => left / right,
                    _ => return None,
                })
            }
            (Kind::Text(left), Kind::Text(right)) if *operator == Operator::Add => {
                Kind::Text(Rc::from(format!("{left}{right}")))
            }
            _ => return None,
        },
        _ => return None,
    })
}
