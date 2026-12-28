//! Étapes d'un calcul : quelle opération convient, et ce qu'elle reçoit.

use super::statements::Body;
use super::{Checker, Signature, Source, plural, suggested};
use crate::diagnostic::Code;
use crate::next::library::{FOLDER, HOST, Need, Primitive, reads_as_list};
use crate::next::syntax::{self, ExpressionKind, Operator, Place, Stage, StageKind, Word};
use crate::next::typed::{Expression, Kind, Local};
use crate::next::types::{self, Ty, Types};

/// Valeur qui arrive à une étape.
struct Received {
    value: Expression,
    /// Du début du calcul à la fin de l'étape précédente.
    place: Place,
}

/// Opération écrite après « : », ou donnée comme action.
struct Operation<'e> {
    module: Option<&'e Word>,
    name: &'e Word,
    place: Place,
    /// Vrai si sa ligne continue la précédente.
    starts_line: bool,
}

impl Checker<'_> {
    pub(super) fn chain(
        &mut self,
        body: &mut Body,
        first: Option<&syntax::Expression>,
        stages: &[Stage],
        expected: Option<Ty>,
    ) -> Expression {
        let mut current = first.map(|first| {
            let hint = match &stages[0].kind {
                StageKind::Operation { module, name, .. } if self.needs_context(body, first) => {
                    self.receiver_hint(body.file, module.as_ref(), name, first)
                }
                _ => None,
            };
            Received {
                value: self.value(body, first, hint),
                place: first.place,
            }
        });
        let start = first.map_or(stages[0].place, |first| first.place);
        for (rank, stage) in stages.iter().enumerate() {
            let expected = expected.filter(|_| rank == stages.len() - 1);
            let value = match &stage.kind {
                StageKind::Try => self.attempt(body, stage.place, current),
                StageKind::Operation {
                    module,
                    name,
                    arguments,
                } => {
                    let operation = Operation {
                        module: module.as_ref(),
                        name,
                        place: stage.place,
                        starts_line: stage.starts_line,
                    };
                    self.call(body, &operation, current, arguments, expected)
                }
            };
            let last = match &stage.kind {
                StageKind::Operation { arguments, .. } => {
                    arguments.last().map_or(stage.place, |last| last.place)
                }
                StageKind::Try => stage.place,
            };
            let mut place = start;
            if last.position.line == start.position.line {
                place.width = last.position.column + last.width - start.position.column;
            }
            current = Some(Received { value, place });
        }
        match current {
            Some(received) => received.value,
            None => unreachable!("une chaîne a au moins une étape"),
        }
    }

    /// Type attendu avant « : » par une opération, pour une valeur qui n'en a pas seule.
    fn receiver_hint(
        &self,
        file: usize,
        module: Option<&Word>,
        name: &Word,
        first: &syntax::Expression,
    ) -> Option<Ty> {
        let candidates = self.candidates(file, module, name);
        let receivers = candidates
            .iter()
            .filter_map(|one| self.signatures[*one].receiver);
        let receivers: Vec<Ty> = receivers.collect();
        let is_integer = matches!(
            first.kind,
            ExpressionKind::Integer(_)
                | ExpressionKind::Signed { .. }
                | ExpressionKind::Operations { .. }
        );
        let accepts_int = |ty: &Ty| self.types.unify(*ty, Ty::INT, &mut [None; 4]);
        if is_integer && receivers.iter().any(accepts_int) {
            return Some(Ty::INT);
        }
        let mut concrete = receivers.into_iter();
        concrete
            .find(|ty| self.types.is_known(*ty, &[]) && (!is_integer || self.types.is_number(*ty)))
    }

    /// Opérations de ce nom, celles du programme avant celles du langage.
    fn candidates(&self, file: usize, module: Option<&Word>, name: &Word) -> Vec<usize> {
        let scope = &self.scopes[file];
        let in_scope = |scope: usize| {
            let known = self.scopes[scope].operations.get(&name.text);
            known.cloned().unwrap_or_default()
        };
        match module {
            None => {
                let mut known = in_scope(file);
                known.extend(self.library.get(&*name.text).into_iter().flatten());
                known
            }
            Some(module) => match scope.modules.get(&module.text) {
                Some(other) => in_scope(*other),
                // Le programme passe par les modules du langage, jamais dessous.
                None if *module.text == *HOST && !scope.path.starts_with(FOLDER) => Vec::new(),
                None => {
                    let name = format!("{}.{}", module.text, name.text);
                    self.library.get(&name).cloned().unwrap_or_default()
                }
            },
        }
    }

    fn unknown_operation(&mut self, file: usize, operation: &Operation<'_>) {
        let text = &*operation.name.text;
        let Some(module) = operation.module else {
            let own = self.scopes[file].operations.keys();
            let own = own.map(|name| name.to_string());
            let library = self.library.keys().filter(|name| !name.contains('.'));
            let known: Vec<String> = own.chain(library.cloned()).collect();
            let message = format!("opération « {text} » inconnue");
            let help = match suggested(text, &known) {
                Some(near) => format!("« {near} » existe"),
                None => format!("déclarez-la, comme : value int : {text} gives int"),
            };
            self.fail_with(operation.place, Code::UnknownOperation, message, &help);
            return;
        };
        let other = self.scopes[file].modules.get(&module.text).copied();
        let prefix = format!("{}.", module.text);
        let known: Vec<String> = match other {
            Some(other) => {
                let names = self.scopes[other].operations.keys();
                names.map(|name| name.to_string()).collect()
            }
            None => {
                let names = self.library.keys();
                let names = names.filter_map(|name| name.strip_prefix(&prefix));
                names.map(String::from).collect()
            }
        };
        let is_hidden = *module.text == *HOST && !self.scopes[file].path.starts_with(FOLDER);
        if other.is_none() && (known.is_empty() || is_hidden) {
            self.module(file, module);
            return;
        }
        let message = format!("« {} » n'a pas d'opération « {text} »", module.text);
        let help = match suggested(text, &known) {
            Some(near) => format!("« {near} » existe"),
            None => format!("ce module a : {}", known.join(", ")),
        };
        self.fail_with(operation.name.place, Code::UnknownOperation, message, &help);
    }

    fn call(
        &mut self,
        body: &mut Body,
        operation: &Operation<'_>,
        received: Option<Received>,
        arguments: &[syntax::Expression],
        expected: Option<Ty>,
    ) -> Expression {
        let place = operation.place;
        let unknown = Expression {
            kind: Kind::Boolean(false),
            ty: Ty::UNKNOWN,
            place,
        };
        if operation.module.is_none() {
            if let Some(local) = self.find_local(body, &operation.name.text) {
                let kind = self.types.kind(body.locals[local].ty).clone();
                if let types::Kind::Action(parameters, result) = kind {
                    let action = (local, &parameters[..], result);
                    return self.invoke(body, operation, action, received, arguments);
                }
            }
        }
        let candidates = self.candidates(body.file, operation.module, operation.name);
        if candidates.is_empty() {
            self.unknown_operation(body.file, operation);
            return unknown;
        }
        if received
            .as_ref()
            .is_some_and(|one| one.value.ty == Ty::UNKNOWN)
        {
            return unknown;
        }
        let Some((rank, mut bound, received)) = self.choose(operation, &candidates, received)
        else {
            return unknown;
        };
        let signature = self.signatures[rank].clone();
        if arguments.len() != signature.parameters.len() {
            let expected = signature.parameters.len();
            let message = format!(
                "« {} » attend {expected} valeur{} après son nom, {} donnée{}",
                signature.name,
                plural(expected),
                arguments.len(),
                plural(arguments.len())
            );
            let help = format!("elle s'écrit : {}", self.describe(&signature));
            self.fail_with(place, Code::WrongArgumentCount, message, &help);
            return unknown;
        }
        if let (true, Some(received)) = (signature.is_state, &received) {
            let action = format!("être changée par « {} »", signature.name);
            self.require_mutable(body, &received.value, &action);
        }
        let receiver_place = received.as_ref().map_or(place, |one| one.place);
        let errors = self.errors.len();
        let mut values: Vec<Expression> = received.into_iter().map(|one| one.value).collect();
        for (argument, (_, pattern)) in arguments.iter().zip(&signature.parameters) {
            let before = self.errors.len();
            values.push(self.argument(body, argument, *pattern, &mut bound));
            self.explain_reach(before, argument, &signature.name);
        }
        if let (Some(expected), false) = (expected, self.types.is_known(signature.result, &bound)) {
            self.types.unify(signature.result, expected, &mut bound);
        }
        if self.errors.len() > errors && bound.contains(&None) {
            return unknown; // ce qui manque vient d'une faute déjà signalée
        }
        self.finish_call(operation, rank, &signature, &bound, values, receiver_place)
    }

    /// La dernière valeur d'une étape va jusqu'au bout du calcul. Quand elle en prend trop, son
    /// type ne convient plus : le conseil dit alors où fermer l'étape.
    fn explain_reach(&mut self, before: usize, argument: &syntax::Expression, name: &str) {
        let word = match &argument.kind {
            ExpressionKind::Choose { .. } => "when",
            ExpressionKind::Operations { rest, .. } => match rest[0].operator {
                Operator::Add
                | Operator::Subtract
                | Operator::Multiply
                | Operator::Divide
                | Operator::Remainder => return,
                other => other.symbol(),
            },
            _ => return,
        };
        if let Some(error) = self.errors.get_mut(before) {
            if error.code == Code::WrongType && error.help.is_none() {
                error.help = Some(format!(
                    "« {word} » fait partie de la valeur donnée à « {name} ». Fermez l'étape avant \
                     lui : (x : {name} …) {word} …"
                ));
                // Les fautes suivantes ne diraient que la même chose.
                self.errors.truncate(before + 1);
            }
        }
    }

    /// Choisit la première opération qui accepte la valeur reçue.
    fn choose(
        &mut self,
        operation: &Operation<'_>,
        candidates: &[usize],
        received: Option<Received>,
    ) -> Option<(usize, Vec<Option<Ty>>, Option<Received>)> {
        let ty = received.as_ref().map(|received| received.value.ty);
        if let Some((rank, bound)) = self.accepting(candidates, ty) {
            return Some((rank, bound, received));
        }
        // Un intervalle s'emploie comme la liste de ses entiers.
        if let (Some(received), Some(ty)) = (&received, ty) {
            let list = reads_as_list(&mut self.types, ty);
            if let Some((list, (rank, bound))) =
                list.and_then(|list| Some((list, self.accepting(candidates, Some(list))?)))
            {
                let value = Expression {
                    kind: Kind::Primitive(Primitive::RangeList, vec![received.value.clone()]),
                    ty: list,
                    place: received.value.place,
                };
                let place = received.place;
                return Some((rank, bound, Some(Received { value, place })));
            }
        }
        let name = &operation.name.text;
        let receivers = candidates.iter().map(|one| self.signatures[*one].receiver);
        let receivers: Vec<Option<Ty>> = receivers.collect();
        let accepted = receivers
            .iter()
            .flatten()
            .map(|ty| format!("« {} »", self.types.name(*ty)));
        let mut accepted: Vec<String> = accepted.collect();
        accepted.dedup();
        let first = self.signatures[candidates[0]].clone();
        let written = format!("elle s'écrit : {}", self.describe(&first));
        let continued =
            format!("une ligne qui commence par « : » continue la précédente. Écrivez (: {name})");
        match received {
            Some(received) if received.value.ty == Ty::NOTHING => {
                let message = format!("aucune valeur n'arrive à « {name} »");
                let help = match operation.starts_line {
                    true => continued,
                    false => {
                        "l'étape précédente ne donne rien, terminez la ligne après elle".into()
                    }
                };
                self.fail_with(operation.place, Code::WrongType, message, &help);
            }
            Some(received) if !accepted.is_empty() => {
                let found = self.types.name(received.value.ty);
                let message = format!(
                    "« {name} » attend {} avant « : », « {found} » trouvé",
                    accepted.join(" ou ")
                );
                self.fail_with(received.place, Code::WrongType, message, &written);
            }
            Some(_) => {
                let message = format!("« {name} » ne reçoit aucune valeur avant « : »");
                let help = match operation.starts_line {
                    true => continued,
                    false => format!("écrivez (: {name}) là où sa valeur est attendue"),
                };
                self.fail_with(operation.place, Code::WrongArgumentCount, message, &help);
            }
            None => {
                let message = format!("« {name} » attend une valeur avant « : »");
                self.fail_with(operation.place, Code::WrongArgumentCount, message, &written);
            }
        }
        None
    }

    /// Première opération qui reçoit ce type, avec les types au choix qu'il fixe.
    fn accepting(
        &self,
        candidates: &[usize],
        received: Option<Ty>,
    ) -> Option<(usize, Vec<Option<Ty>>)> {
        candidates.iter().find_map(|&rank| {
            let signature = &self.signatures[rank];
            let mut bound = vec![None; signature.type_names.len()];
            let fits = match (signature.receiver, received) {
                (None, None) => true,
                (Some(pattern), Some(ty)) if ty != Ty::NOTHING => {
                    self.types.unify(pattern, ty, &mut bound)
                }
                _ => false,
            };
            fits.then_some((rank, bound))
        })
    }

    /// Une valeur écrite après le nom de l'opération.
    fn argument(
        &mut self,
        body: &mut Body,
        argument: &syntax::Expression,
        pattern: Ty,
        bound: &mut [Option<Ty>],
    ) -> Expression {
        if let types::Kind::Action(parameters, result) = self.types.kind(pattern).clone() {
            return self.action(body, argument, pattern, &parameters, result, bound);
        }
        if self.types.is_known(pattern, bound) {
            let expected = self.substitute_known(pattern, bound);
            return self.coerce(body, argument, expected);
        }
        let value = self.value(body, argument, None);
        if !self.types.unify(pattern, value.ty, bound) {
            self.mismatch(argument.place, pattern, value.ty);
        }
        value
    }

    fn substitute_known(&mut self, pattern: Ty, bound: &[Option<Ty>]) -> Ty {
        let known: Vec<Ty> = bound.iter().map(|ty| ty.unwrap_or(Ty::UNKNOWN)).collect();
        self.types.substitute(pattern, &known)
    }

    fn finish_call(
        &mut self,
        operation: &Operation<'_>,
        rank: usize,
        signature: &Signature<'_>,
        bound: &[Option<Ty>],
        values: Vec<Expression>,
        receiver_place: Place,
    ) -> Expression {
        let place = operation.place;
        let Some(types) = bound.iter().copied().collect::<Option<Vec<Ty>>>() else {
            let message = format!("type choisi pour « {} » inconnu", signature.name);
            let help = "annoncez le type du résultat, comme : found list of int is …";
            self.fail_with(place, Code::UnknownKind, message, help);
            return Expression {
                kind: Kind::Boolean(false),
                ty: Ty::UNKNOWN,
                place,
            };
        };
        let ty = self.types.substitute(signature.result, &types);
        let kind = match signature.source {
            Source::Primitive(primitive) => {
                self.require_need(primitive, &types, receiver_place, &signature.name);
                Kind::Primitive(primitive, values)
            }
            Source::Rule(_) => Kind::Call(self.instantiate(rank, types), values),
        };
        Expression { kind, ty, place }
    }

    /// Contrôle ce que la signature d'une primitive ne dit pas de son type.
    fn require_need(&mut self, primitive: Primitive, types: &[Ty], place: Place, name: &str) {
        let Some((rank, need)) = primitive.need() else {
            return;
        };
        let ty = types.get(rank).copied().unwrap_or(Ty::UNKNOWN);
        if !need.is_met(&mut self.types, ty) {
            let found = self.types.name(ty);
            let message = format!("« {name} » attend {}, « {found} » trouvé", need.describe());
            if need == Need::Integer && self.types.is_real(ty) {
                let help = "choisissez l'arrondi : floor, ceiling, round ou truncate";
                self.fail_with(place, Code::WrongType, message, help);
            } else {
                self.fail(place, Code::WrongType, message);
            }
        }
    }

    // --- Actions ---

    /// Applique une action reçue par la règle.
    fn invoke(
        &mut self,
        body: &mut Body,
        operation: &Operation<'_>,
        (local, parameters, result): (usize, &[Ty], Ty),
        received: Option<Received>,
        arguments: &[syntax::Expression],
    ) -> Expression {
        let place = operation.place;
        let given = usize::from(received.is_some()) + arguments.len();
        if given != parameters.len() {
            let name = &operation.name.text;
            let expected = parameters.len();
            let message = format!(
                "« {name} » attend {expected} valeur{}, {given} donnée{}",
                plural(expected),
                plural(given)
            );
            self.fail(place, Code::WrongArgumentCount, message);
            return Expression {
                kind: Kind::Boolean(false),
                ty: Ty::UNKNOWN,
                place,
            };
        }
        let mut values = Vec::new();
        if let Some(received) = received {
            let found = received.value.ty;
            if found != parameters[0] && found != Ty::UNKNOWN {
                self.mismatch(received.place, parameters[0], found);
            }
            values.push(received.value);
        }
        let rest = &parameters[values.len()..];
        for (argument, ty) in arguments.iter().zip(rest) {
            values.push(self.coerce(body, argument, *ty));
        }
        Expression {
            kind: Kind::Invoke(local, values),
            ty: result,
            place,
        }
    }

    /// Une action donnée à une opération : son nom, ou un calcul comme `(n gives n > 10)`.
    fn action(
        &mut self,
        body: &mut Body,
        argument: &syntax::Expression,
        pattern: Ty,
        parameters: &[Ty],
        result: Ty,
        bound: &mut [Option<Ty>],
    ) -> Expression {
        let place = argument.place;
        let unknown = Expression {
            kind: Kind::Boolean(false),
            ty: Ty::UNKNOWN,
            place,
        };
        let parameters = parameters.iter();
        let parameters: Vec<Ty> = parameters
            .map(|one| self.substitute_known(*one, bound))
            .collect();
        match &argument.kind {
            ExpressionKind::Action {
                parameters: names,
                body: calculation,
            } => {
                if names.len() != parameters.len() {
                    let message = format!(
                        "cette action reçoit {} valeur{}, {} nommée{}",
                        parameters.len(),
                        plural(parameters.len()),
                        names.len(),
                        plural(names.len())
                    );
                    self.fail(place, Code::WrongArgumentCount, message);
                    return unknown;
                }
                let visible = body.names.len();
                let mut locals = Vec::new();
                for (name, ty) in names.iter().zip(&parameters) {
                    let role = self.reading_role(*ty);
                    locals.push(self.declare_local(body, name, *ty, role));
                }
                body.lambdas += 1;
                let value = if self.types.is_known(result, bound) {
                    let expected = self.substitute_known(result, bound);
                    self.coerce(body, calculation, expected)
                } else {
                    let value = self.value(body, calculation, None);
                    if self.types.is_data(value.ty) || value.ty == Ty::UNKNOWN {
                        self.types.unify(result, value.ty, bound);
                    } else {
                        let name = self.types.name(value.ty);
                        let message = format!("une action ne peut pas donner « {name} »");
                        self.fail(calculation.place, Code::WrongType, message);
                    }
                    value
                };
                body.lambdas -= 1;
                body.names.truncate(visible);
                let ty = types::Kind::Action(parameters, value.ty);
                Expression {
                    kind: Kind::Lambda(locals, Box::new(value)),
                    ty: self.types.intern(ty),
                    place,
                }
            }
            ExpressionKind::Name(name) => {
                if let Some(local) = self.find_local(body, &name.text) {
                    let ty = body.locals[local].ty;
                    if !self.types.unify(pattern, ty, bound) {
                        self.mismatch(place, pattern, ty);
                    }
                    return Expression {
                        kind: Kind::Action(local),
                        ty,
                        place,
                    };
                }
                let operation = Operation {
                    module: None,
                    name,
                    place,
                    starts_line: false,
                };
                self.named_action(body, &operation, &parameters, result, bound)
            }
            ExpressionKind::Field { base, name } => match &base.kind {
                ExpressionKind::Name(module) => {
                    let operation = Operation {
                        module: Some(module),
                        name,
                        place,
                        starts_line: false,
                    };
                    self.named_action(body, &operation, &parameters, result, bound)
                }
                _ => self.not_an_action(place),
            },
            _ => self.not_an_action(place),
        }
    }

    fn not_an_action(&mut self, place: Place) -> Expression {
        let message = "une action est attendue ici";
        let help = "donnez le nom d'une opération, ou un calcul comme (n gives n > 10)";
        self.fail_with(place, Code::WrongType, message, help);
        Expression {
            kind: Kind::Boolean(false),
            ty: Ty::UNKNOWN,
            place,
        }
    }

    fn named_action(
        &mut self,
        body: &mut Body,
        operation: &Operation<'_>,
        parameters: &[Ty],
        result: Ty,
        bound: &mut [Option<Ty>],
    ) -> Expression {
        let place = operation.place;
        let unknown = Expression {
            kind: Kind::Boolean(false),
            ty: Ty::UNKNOWN,
            place,
        };
        let candidates = self.candidates(body.file, operation.module, operation.name);
        if candidates.is_empty() {
            self.unknown_operation(body.file, operation);
            return unknown;
        }
        if parameters.contains(&Ty::UNKNOWN) {
            return unknown;
        }
        for rank in candidates {
            let signature = self.signatures[rank].clone();
            let expected = signature.receiver.into_iter();
            let expected = expected.chain(signature.parameters.iter().map(|(_, ty)| *ty));
            let expected: Vec<Ty> = expected.collect();
            let mut own = vec![None; signature.type_names.len()];
            let mut pairs = expected.iter().zip(parameters);
            let fits = expected.len() == parameters.len()
                && !signature.is_state
                && pairs.all(|(pattern, ty)| self.types.unify(*pattern, *ty, &mut own));
            if !fits || !self.types.is_known(signature.result, &own) {
                continue;
            }
            let given = self.substitute_known(signature.result, &own);
            if !self.types.unify(result, given, bound) {
                continue;
            }
            let value = self.finish_call(operation, rank, &signature, &own, Vec::new(), place);
            let kind = match value.kind {
                Kind::Call(rule, _) => Kind::Rule(rule),
                // Comme si l'action était écrite sur place : (value gives value : operation).
                Kind::Primitive(primitive, _) => {
                    let first = body.locals.len();
                    for ty in parameters {
                        body.locals.push(Local {
                            name: "value".into(),
                            ty: *ty,
                            role: self.reading_role(*ty),
                        });
                    }
                    let locals = first..body.locals.len();
                    let values = locals
                        .clone()
                        .zip(parameters)
                        .map(|(local, ty)| Expression {
                            kind: Kind::Local(local),
                            ty: *ty,
                            place,
                        });
                    let applied = Expression {
                        kind: Kind::Primitive(primitive, values.collect()),
                        ty: given,
                        place,
                    };
                    Kind::Lambda(locals.collect(), Box::new(applied))
                }
                other => other,
            };
            let ty = types::Kind::Action(parameters.to_vec(), given);
            return Expression {
                kind,
                ty: self.types.intern(ty),
                place,
            };
        }
        let result = self.substitute_known(result, bound);
        let wanted = self
            .types
            .intern(types::Kind::Action(parameters.to_vec(), result));
        let name = &operation.name.text;
        let message = format!(
            "« {name} » ne convient pas, {} attendu",
            self.types.name(wanted)
        );
        self.fail(place, Code::WrongType, message);
        unknown
    }

    // --- Échecs ---

    /// `: try` continue avec la valeur réussie, ou rend l'échec.
    fn attempt(&mut self, body: &mut Body, place: Place, received: Option<Received>) -> Expression {
        let unknown = Expression {
            kind: Kind::Boolean(false),
            ty: Ty::UNKNOWN,
            place,
        };
        let Some(received) = received else {
            let message = "« try » attend une valeur avant « : »";
            self.fail(place, Code::WrongArgumentCount, message);
            return unknown;
        };
        let found = received.value.ty;
        if found == Ty::UNKNOWN {
            return unknown;
        }
        let parts = match self.types.data(found) {
            Some((Types::OUTCOME, _, [value, reason])) => Some((*value, *reason)),
            _ => None,
        };
        let Some((value, reason)) = parts else {
            let name = self.types.name(found);
            let message = format!("« try » attend une réussite ou un échec, « {name} » trouvé");
            let help = "une valeur absente devient un échec avec : orFail \"raison\"";
            self.fail_with(received.place, Code::WrongType, message, help);
            return unknown;
        };
        if body.lambdas > 0 {
            let message = "« try » dans une action";
            let help = "écrivez une règle, ou examinez le résultat avec inspect";
            self.fail_with(place, Code::MisplacedWord, message, help);
        }
        if let Some(result) = body.result.filter(|ty| *ty != Ty::UNKNOWN) {
            let accepts = matches!(
                self.types.data(result),
                Some((Types::OUTCOME, _, [_, known])) if *known == reason
            );
            if !accepts {
                let reason = self.types.name(reason);
                let message = format!("cette règle ne rend pas d'échec « {reason} »");
                let help = format!("après gives, écrivez : outcome of …, {reason}");
                self.fail_with(place, Code::WrongType, message, &help);
            }
        }
        Expression {
            kind: Kind::Try(Box::new(received.value)),
            ty: value,
            place,
        }
    }

    // --- Messages ---

    /// Signature telle qu'elle s'écrit.
    fn describe(&self, signature: &Signature<'_>) -> String {
        let name = |ty: Ty| self.types.name(ty);
        let state = if signature.is_state { "state " } else { "" };
        let receiver = signature.receiver;
        let receiver = receiver.map_or(String::new(), |ty| format!("{state}value {} ", name(ty)));
        let parameters = signature.parameters.iter();
        let parameters: Vec<String> = parameters
            .map(|(word, ty)| format!("{word} {}", name(*ty)))
            .collect();
        let separator = if parameters.is_empty() { "" } else { " " };
        format!(
            "{receiver}: {}{separator}{} gives {}",
            signature.name,
            parameters.join(", "),
            name(signature.result)
        )
    }
}
