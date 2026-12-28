//! Règles, blocs et instructions.

use std::rc::Rc;

use super::{Checker, Signature, TypeNames, plural};
use crate::diagnostic::{Code, Diagnostic};
use crate::next::syntax::{self, Place, StatementKind, Unit, Word};
use crate::next::typed::{self, Case, Each, Inspect, Kind, Local, Pattern, Role, Rule, Statement};
use crate::next::types::{self, Ty};

/// Règle en cours de contrôle.
pub(super) struct Body {
    pub file: usize,
    pub locals: Vec<Local>,
    /// Variables visibles ici, avec l'endroit de leur déclaration.
    pub names: Vec<(Rc<str>, usize, Place)>,
    pub types: TypeNames,
    /// Rien pour les instructions du fichier principal.
    pub result: Option<Ty>,
    /// Une par boucle en cours : vrai si un `stop` peut la quitter.
    pub loops: Vec<bool>,
    /// Actions écrites sur place, en cours de contrôle.
    pub lambdas: usize,
}

/// Un bloc contrôlé, et s'il peut arriver à sa fin.
type Block = (Vec<Statement>, bool);

impl<'u> Checker<'u> {
    pub(super) fn script(&mut self, unit: &Unit) -> Rule {
        let mut body = Body {
            file: 0,
            locals: Vec::new(),
            names: Vec::new(),
            types: TypeNames::default(),
            result: None,
            loops: Vec::new(),
            lambdas: 0,
        };
        let (statements, _) = self.block(&mut body, &unit.script);
        let start = crate::diagnostic::Position::START;
        Rule {
            name: Rc::from("programme"),
            place: Place {
                position: start,
                width: 0,
            },
            is_state: false,
            parameters: 0,
            locals: body.locals,
            result: Ty::NOTHING,
            body: statements,
            is_recursive: false,
        }
    }

    pub(super) fn rule(
        &mut self,
        signature: &Signature<'u>,
        rule: &'u syntax::Rule,
        arguments: &[Ty],
    ) -> Rule {
        let names = signature.type_names.iter().cloned();
        let result = self.types.substitute(signature.result, arguments);
        let mut body = Body {
            file: signature.file,
            locals: Vec::new(),
            names: Vec::new(),
            types: TypeNames {
                names: names.zip(arguments.iter().copied()).collect(),
                can_grow: false,
            },
            result: Some(result),
            loops: Vec::new(),
            lambdas: 0,
        };
        let receiver = rule.receiver.iter().map(|one| (&one.name, one.is_state));
        let others = rule.parameters.iter().map(|one| (&one.name, false));
        let kinds = signature.parameters.iter().map(|(_, ty)| *ty);
        let kinds = signature.receiver.into_iter().chain(kinds);
        for ((name, is_state), ty) in receiver.chain(others).zip(kinds) {
            let ty = self.types.substitute(ty, arguments);
            let role = match is_state {
                true => Role::Exclusive,
                false => self.reading_role(ty),
            };
            self.declare_local(&mut body, name, ty, role);
        }
        let parameters = body.locals.len();
        let (statements, continues) = self.block(&mut body, &rule.body);
        if continues && result != Ty::NOTHING && result != Ty::UNKNOWN {
            let name = &signature.name;
            let message = format!("« {name} » peut finir sans donner de résultat");
            let help = "ajoutez give, ou un else à la dernière décision";
            self.fail_with(rule.end, Code::MissingReturn, message, help);
        }
        Rule {
            name: signature.name.clone(),
            place: rule.name.place,
            is_state: signature.is_state,
            parameters,
            locals: body.locals,
            result,
            body: statements,
            is_recursive: false,
        }
    }

    /// Une petite valeur est copiée, une grande est lue où elle se trouve.
    pub(super) fn reading_role(&self, ty: Ty) -> Role {
        match self.types.is_scalar(ty) {
            true => Role::Owned { is_state: false },
            false => Role::View,
        }
    }

    /// Rend ce nom visible jusqu'à la fin du bloc, et renvoie le rang de sa variable.
    pub(super) fn declare_local(
        &mut self,
        body: &mut Body,
        name: &Word,
        ty: Ty,
        role: Role,
    ) -> usize {
        let known = body.names.iter().find(|(known, ..)| *known == name.text);
        let scope = &self.scopes[body.file];
        let taken = match known {
            Some((_, _, place)) => Some(format!("existe déjà, ligne {}", place.position.line)),
            None if scope.constants.contains_key(&name.text) => {
                Some("est déjà une constante".to_string())
            }
            None if scope.modules.contains_key(&name.text) => {
                Some("est déjà un module".to_string())
            }
            None => None,
        };
        if let Some(reason) = taken {
            let message = format!("« {} » {reason}", name.text);
            let help = "choisissez un autre nom, ou changez sa valeur avec becomes";
            self.fail_with(name.place, Code::DuplicateName, message, help);
        }
        let local = body.locals.len();
        body.locals.push(Local {
            name: name.text.clone(),
            ty,
            role,
        });
        body.names.push((name.text.clone(), local, name.place));
        local
    }

    fn block(&mut self, body: &mut Body, statements: &[syntax::Statement]) -> Block {
        let visible = body.names.len();
        let mut checked = Vec::with_capacity(statements.len());
        let mut continues = true;
        for statement in statements {
            let (statement, goes_on) = self.statement(body, statement);
            checked.extend(statement);
            continues &= goes_on;
        }
        body.names.truncate(visible);
        (checked, continues)
    }

    /// Une instruction, et si celle qui la suit peut être atteinte.
    fn statement(
        &mut self,
        body: &mut Body,
        statement: &syntax::Statement,
    ) -> (Option<Statement>, bool) {
        let place = statement.place;
        let checked = match &statement.kind {
            StatementKind::Declare {
                is_state,
                name,
                kind,
                value,
            } => {
                let expected = kind.as_ref().map(|kind| {
                    let mut names = std::mem::take(&mut body.types);
                    let ty = self.resolve(body.file, kind, &mut names);
                    body.types = names;
                    ty
                });
                let value = match expected {
                    Some(ty) => self.coerce(body, value, ty),
                    None => self.value(body, value, None),
                };
                self.keep(&value);
                let role = Role::Owned {
                    is_state: *is_state,
                };
                let local = self.declare_local(body, name, value.ty, role);
                Statement::Declare { local, value }
            }
            StatementKind::Change { target, value } => {
                let target = self.value(body, target, None);
                self.require_mutable(body, &target, "changer de valeur");
                let value = self.coerce(body, value, target.ty);
                Statement::Change { target, value }
            }
            StatementKind::Evaluate(value) => {
                let is_comparison = matches!(
                    &value.kind,
                    syntax::ExpressionKind::Operations { rest, .. }
                        if rest[0].operator == syntax::Operator::Equal
                );
                let value = self.value(body, value, None);
                if value.ty != Ty::NOTHING && value.ty != Ty::UNKNOWN {
                    let message = "ce résultat est perdu";
                    let help = if is_comparison {
                        "« = » compare. Pour donner une valeur : x is 5, puis x becomes 6"
                    } else {
                        "nommez-le avec is, affichez-le avec « : show », ou ajoutez « : ignore »"
                    };
                    self.fail_with(place, Code::LostResult, message, help);
                }
                let is_final = matches!(
                    value.kind,
                    Kind::Primitive(primitive, _) if primitive.is_final()
                );
                return (Some(Statement::Evaluate(value)), !is_final);
            }
            StatementKind::Give(value) => {
                let value = self.give(body, place, value.as_ref());
                return (Some(Statement::Give { value }), false);
            }
            StatementKind::When {
                branches,
                otherwise,
            } => {
                let mut continues = otherwise.is_none();
                let mut checked = Vec::new();
                for (condition, block) in branches {
                    let condition = self.coerce(body, condition, Ty::BOOL);
                    let (block, goes_on) = self.block(body, block);
                    continues |= goes_on;
                    checked.push((condition, block));
                }
                let mut last = Vec::new();
                if let Some(otherwise) = otherwise {
                    let (block, goes_on) = self.block(body, otherwise);
                    continues |= goes_on;
                    last = block;
                }
                let checked = Statement::When {
                    branches: checked,
                    otherwise: last,
                };
                return (Some(checked), continues);
            }
            StatementKind::While {
                condition,
                body: block,
            } => {
                let condition = self.coerce(body, condition, Ty::BOOL);
                let is_endless = matches!(condition.kind, Kind::Boolean(true));
                body.loops.push(false);
                let (block, _) = self.block(body, block);
                let can_stop = body.loops.pop().unwrap_or_default();
                let checked = Statement::While {
                    condition,
                    body: block,
                    place,
                };
                return (Some(checked), !is_endless || can_stop);
            }
            StatementKind::Each {
                is_state,
                names,
                source,
                body: block,
            } => {
                let visible = body.names.len();
                let each = self.each(body, place, *is_state, names, source, block);
                body.names.truncate(visible);
                Statement::Each(Box::new(each))
            }
            StatementKind::Inspect {
                subject,
                cases,
                otherwise,
            } => {
                let (inspect, continues) =
                    self.inspect(body, place, subject, cases, otherwise.as_ref());
                return (Some(Statement::Inspect(Box::new(inspect))), continues);
            }
            StatementKind::Stop | StatementKind::Skip => {
                let is_stop = matches!(statement.kind, StatementKind::Stop);
                match body.loops.last_mut() {
                    Some(can_stop) => *can_stop |= is_stop,
                    None => {
                        let word = if is_stop { "stop" } else { "skip" };
                        let message = format!("« {word} » hors de toute boucle");
                        let help = "ce mot agit sur le while ou le each qui l'entoure";
                        self.fail_with(place, Code::MisplacedWord, message, help);
                    }
                }
                let checked = if is_stop {
                    Statement::Stop
                } else {
                    Statement::Skip
                };
                return (Some(checked), false);
            }
        };
        (Some(checked), true)
    }

    /// Refuse de nommer ce qu'une variable ne peut pas garder.
    fn keep(&mut self, value: &typed::Expression) {
        if value.ty == Ty::NOTHING {
            let message = "cette opération ne donne aucune valeur";
            self.fail(value.place, Code::WrongType, message);
        } else if !self.types.is_data(value.ty) && value.ty != Ty::RANGE {
            let message = format!("« {} » ne se garde pas", self.types.name(value.ty));
            let help = "employez cette valeur là où elle est donnée, par exemple dans each";
            self.fail_with(value.place, Code::WrongType, message, help);
        }
    }

    fn give(
        &mut self,
        body: &mut Body,
        place: Place,
        value: Option<&syntax::Expression>,
    ) -> Option<typed::Expression> {
        let Some(result) = body.result else {
            let help = "affichez une valeur avec « : show », ou écrivez une règle";
            let message = "« give » hors d'une règle";
            self.fail_with(place, Code::MisplacedWord, message, help);
            return None;
        };
        match value {
            Some(value) if result == Ty::NOTHING => {
                let message = "cette règle ne donne rien";
                let help = "après gives, remplacez nothing par le type du résultat";
                self.fail_with(value.place, Code::WrongType, message, help);
                None
            }
            Some(value) => Some(self.coerce(body, value, result)),
            None => {
                if result != Ty::NOTHING && result != Ty::UNKNOWN {
                    let message = format!("« {} » attendu après give", self.types.name(result));
                    self.fail(place, Code::WrongType, message);
                }
                None
            }
        }
    }

    fn each(
        &mut self,
        body: &mut Body,
        place: Place,
        is_state: bool,
        names: &[Option<Word>],
        source: &syntax::Expression,
        block: &[syntax::Statement],
    ) -> Each {
        let source = self.value(body, source, None);
        let (first, second) = match self.types.kind(source.ty) {
            types::Kind::Unknown => (Ty::UNKNOWN, Ty::UNKNOWN),
            types::Kind::Range => (Ty::INT, Ty::INT),
            types::Kind::Map(key, value) => (*key, *value),
            types::Kind::List(one)
            | types::Kind::Set(one)
            | types::Kind::Queue(one)
            | types::Kind::Stream(one) => (*one, Ty::INT),
            _ => {
                let message = format!("« {} » ne se parcourt pas", self.types.name(source.ty));
                let help = match source.ty {
                    Ty::TEXT => "un texte se parcourt avec « (name : characters) »",
                    Ty::INT => "pour compter, écrivez : each i in 1 to 10",
                    _ => "each parcourt une liste, un dictionnaire, un intervalle ou un flux",
                };
                self.fail_with(source.place, Code::WrongType, message, help);
                (Ty::UNKNOWN, Ty::UNKNOWN)
            }
        };
        let is_list = matches!(self.types.kind(source.ty), types::Kind::List(_));
        if is_state && source.ty != Ty::UNKNOWN {
            if is_list {
                self.require_mutable(body, &source, "changer pendant ce parcours");
            } else {
                let message = "seuls les éléments d'une liste changent sur place";
                self.fail(source.place, Code::WrongType, message);
            }
        }
        if names.len() > 2 {
            let message = "un parcours nomme deux valeurs au plus";
            let help = "la valeur, puis son rang. Pour un dictionnaire, la clé, puis la valeur";
            self.fail_with(place, Code::WrongArgumentCount, message, help);
        }
        let mut locals = [None, None];
        for (rank, (name, ty)) in names.iter().zip([first, second]).enumerate() {
            let role = match (rank, is_state) {
                (0, true) => Role::Exclusive,
                _ => self.reading_role(ty),
            };
            let name = name.as_ref();
            locals[rank] = name.map(|name| self.declare_local(body, name, ty, role));
        }
        body.loops.push(false);
        let (block, _) = self.block(body, block);
        body.loops.pop();
        Each {
            source,
            is_state,
            is_snapshot: false,
            locals,
            body: block,
            place,
        }
    }

    fn inspect(
        &mut self,
        body: &mut Body,
        place: Place,
        subject: &syntax::Expression,
        cases: &[syntax::Case],
        otherwise: Option<&(Place, Vec<syntax::Statement>)>,
    ) -> (Inspect, bool) {
        let subject = self.value(body, subject, None);
        let is_choice = self.types.data(subject.ty).map(|(_, one, _)| !one.is_shape);
        let variants = self.types.variants(subject.ty);
        let is_value = self.types.bounds(subject.ty).is_some()
            || matches!(subject.ty, Ty::TEXT | Ty::BOOL | Ty::UNKNOWN);
        if is_choice != Some(true) && !is_value {
            let message = format!("« {} » n'a pas de cas", self.types.name(subject.ty));
            let help = "inspect attend un choix, un entier, un texte ou un booléen";
            self.fail_with(subject.place, Code::WrongType, message, help);
        }

        let mut checked = Vec::new();
        let mut covered = vec![false; variants.len()];
        let mut values: Vec<(typed::Expression, typed::Expression)> = Vec::new();
        let mut continues = false;
        for (case, pattern) in cases
            .iter()
            .flat_map(|case| case.patterns.iter().map(move |pattern| (case, pattern)))
        {
            let known_errors = self.errors.len();
            self.same_names(&case.patterns[0], pattern);
            let visible = body.names.len();
            let pattern = match pattern {
                syntax::Pattern::Variant { name, names } if is_choice == Some(true) => {
                    self.variant_pattern(body, subject.ty, &variants, &mut covered, name, names)
                }
                pattern => {
                    let known = self.value_pattern(body, subject.ty, pattern, &values);
                    values.extend(known.iter().cloned());
                    Some(Pattern::Values(known))
                }
            };
            // Un bloc que plusieurs cas partagent est contrôlé avec le type de chacun.
            let (block, goes_on) = self.block(body, &case.body);
            body.names.truncate(visible);
            self.forget_repeated(known_errors);
            continues |= goes_on;
            checked.extend(pattern.map(|pattern| Case {
                pattern,
                body: block,
            }));
        }

        let both = [false, true].map(|value| {
            let is_same = |known: &typed::Expression| matches!(known.kind, Kind::Boolean(found) if found == value);
            values.iter().any(|(first, _)| is_same(first))
        });
        let missing: Vec<&str> = match is_choice {
            Some(true) => {
                let missing = variants
                    .iter()
                    .zip(&covered)
                    .filter(|(_, covered)| !**covered);
                missing.map(|(variant, _)| &*variant.name).collect()
            }
            _ if subject.ty == Ty::BOOL => {
                let missing = ["false", "true"].into_iter().zip(both);
                missing
                    .filter(|(_, covered)| !covered)
                    .map(|(name, _)| name)
                    .collect()
            }
            _ => vec!["les autres valeurs"],
        };
        if subject.ty != Ty::UNKNOWN && otherwise.is_none() && !missing.is_empty() {
            let message = format!(
                "cas manquant{} : {}",
                plural(missing.len()),
                missing.join(", ")
            );
            let help = "écrivez une ligne case pour chacun, ou une ligne else";
            self.fail_with(place, Code::MissingCase, message, help);
        }
        let otherwise = otherwise.map(|(word, block)| {
            if missing.is_empty() && !checked.is_empty() {
                let message = "« else » ne sert jamais, chaque cas est déjà écrit";
                self.fail(*word, Code::UselessCase, message);
            }
            let (block, goes_on) = self.block(body, block);
            continues |= goes_on;
            block
        });
        let inspect = Inspect {
            subject,
            is_snapshot: false,
            cases: checked,
            otherwise,
        };
        (inspect, continues)
    }

    /// Des cas réunis par `or` nomment les mêmes valeurs : leur bloc est le même.
    fn same_names(&mut self, first: &syntax::Pattern, pattern: &syntax::Pattern) {
        let names_of = |pattern: &syntax::Pattern| match pattern {
            syntax::Pattern::Variant { names, .. } => {
                let names = names.iter().flatten();
                let mut names: Vec<_> = names.map(|name| name.text.clone()).collect();
                names.sort();
                names
            }
            syntax::Pattern::Values(_) => Vec::new(),
        };
        let expected = names_of(first);
        if names_of(pattern) == expected {
            return;
        }
        if let syntax::Pattern::Variant { name, .. } = pattern {
            let message = format!("« {} » ne nomme pas les mêmes valeurs", name.text);
            let help = match expected.len() {
                0 => "le premier cas de cette ligne ne nomme rien : employez « _ »".to_string(),
                _ => format!(
                    "le premier cas de cette ligne nomme : {}",
                    expected.join(", ")
                ),
            };
            self.fail_with(name.place, Code::UnknownName, message, &help);
        }
    }

    /// Retire les fautes déjà notées au même endroit, depuis ce rang.
    fn forget_repeated(&mut self, start: usize) {
        let mut rank = start;
        while rank < self.errors.len() {
            let one = &self.errors[rank];
            let is_same =
                |known: &Diagnostic| known.position == one.position && known.message == one.message;
            match self.errors[..rank].iter().any(is_same) {
                true => drop(self.errors.remove(rank)),
                false => rank += 1,
            }
        }
    }

    fn variant_pattern(
        &mut self,
        body: &mut Body,
        subject: Ty,
        variants: &[types::Variant],
        covered: &mut [bool],
        name: &Word,
        names: &[Option<Word>],
    ) -> Option<Pattern> {
        let Some(rank) = variants.iter().position(|one| one.name == name.text) else {
            let known: Vec<&str> = variants.iter().map(|one| &*one.name).collect();
            let message = format!(
                "« {} » n'est pas un cas de « {} »",
                name.text,
                self.types.name(subject)
            );
            let help = format!("les cas sont : {}", known.join(", "));
            self.fail_with(name.place, Code::UnknownName, message, &help);
            for name in names.iter().flatten() {
                self.declare_local(body, name, Ty::UNKNOWN, Role::View);
            }
            return None;
        };
        if std::mem::replace(&mut covered[rank], true) {
            let message = format!("le cas « {} » est déjà écrit plus haut", name.text);
            self.fail(name.place, Code::UselessCase, message);
        }
        let fields = &variants[rank].fields;
        if names.len() != fields.len() {
            let expected: Vec<&str> = fields.iter().map(|field| &*field.name).collect();
            let message = format!(
                "« {} » porte {} valeur{}, {} nommée{}",
                name.text,
                fields.len(),
                plural(fields.len()),
                names.len(),
                plural(names.len())
            );
            let help = match expected.len() {
                0 => format!("écrivez seulement : case {}", name.text),
                _ => {
                    let expected = expected.join(", ");
                    format!(
                        "écrivez : case {} {expected}. « _ » en passe une",
                        name.text
                    )
                }
            };
            self.fail_with(name.place, Code::WrongArgumentCount, message, &help);
        }
        let mut locals = Vec::new();
        for (rank, name) in names.iter().enumerate() {
            let ty = fields.get(rank).map_or(Ty::UNKNOWN, |field| field.ty);
            let role = self.reading_role(ty);
            let name = name.as_ref();
            locals.push(name.map(|name| self.declare_local(body, name, ty, role)));
        }
        Some(Pattern::Variant(rank, locals))
    }

    fn value_pattern(
        &mut self,
        body: &mut Body,
        subject: Ty,
        pattern: &syntax::Pattern,
        known: &[(typed::Expression, typed::Expression)],
    ) -> Vec<(typed::Expression, typed::Expression)> {
        let mut values = Vec::new();
        match pattern {
            syntax::Pattern::Variant { name, names } => {
                let constant = self.scopes[body.file].constants.get(&name.text).cloned();
                match constant {
                    Some(value) if names.is_empty() => {
                        if value.ty != subject && subject != Ty::UNKNOWN {
                            self.mismatch(name.place, subject, value.ty);
                        }
                        values.push((value.clone(), value));
                    }
                    _ => {
                        let message = format!("constante « {} » inconnue", name.text);
                        let help = "ici, un cas est une valeur, comme : case 1, 2, 5 to 9";
                        self.fail_with(name.place, Code::UnknownName, message, help);
                    }
                }
            }
            syntax::Pattern::Values(list) => {
                for value in list {
                    let pair = match &value.kind {
                        syntax::ExpressionKind::Range {
                            start,
                            end,
                            is_inclusive,
                        } => {
                            let first = self.constant(body.file, start, Some(subject));
                            let mut last = self.constant(body.file, end, Some(subject));
                            if let (Kind::Integer(end), false) = (&mut last.kind, is_inclusive) {
                                *end = end.saturating_sub(1);
                            }
                            (first, last)
                        }
                        _ => {
                            let value = self.constant(body.file, value, Some(subject));
                            (value.clone(), value)
                        }
                    };
                    let is_covered = |known: &(typed::Expression, typed::Expression)| match (
                        &known.0.kind,
                        &known.1.kind,
                        &pair.0.kind,
                        &pair.1.kind,
                    ) {
                        (
                            Kind::Integer(from),
                            Kind::Integer(to),
                            Kind::Integer(first),
                            Kind::Integer(last),
                        ) => from <= first && last <= to,
                        (Kind::Text(known), _, Kind::Text(value), _) => known == value,
                        (Kind::Boolean(known), _, Kind::Boolean(value), _) => known == value,
                        _ => false,
                    };
                    if known.iter().chain(&values).any(is_covered) {
                        let message = "cette valeur est déjà traitée plus haut";
                        self.fail(value.place, Code::UselessCase, message);
                    }
                    values.push(pair);
                }
            }
        }
        values
    }
}
