//! Calculs. Une même valeur s'écrit de trois façons : possédée, lue là où elle est, ou changée
//! sur place.

use std::fmt::Write as _;
use std::vec::IntoIter;

use super::body::{Body, Variable, matched};
use super::occurrences;
use crate::next::library::Primitive;
use crate::next::syntax::{Operator, Place};
use crate::next::typed::{Expression, Kind, Measure, Role};
use crate::next::types::{self, Ty, Types};

impl<'p> Body<'_, 'p> {
    /// Rang de l'endroit d'une faute. Dans une règle du langage, c'est celui de son appel, reçu
    /// sous le nom `at` : le programme ne montre que ses propres lignes.
    pub(super) fn site(&mut self, place: Place) -> String {
        match self.emitter.program.is_library(place) {
            true => "at".to_string(),
            false => self.emitter.site(place).to_string(),
        }
    }

    pub(super) fn integer(&self, value: i64, ty: Ty) -> String {
        let kind = match self.emitter.types().kind(ty) {
            types::Kind::Byte => "u8",
            types::Kind::Nat16 => "u16",
            types::Kind::Nat32 => "u32",
            _ => "i64",
        };
        match value {
            i64::MIN => "i64::MIN".to_string(),
            _ if value < 0 => format!("({value}_{kind})"),
            _ => format!("{value}_{kind}"),
        }
    }

    fn real(&self, value: f64, ty: Ty) -> String {
        let written = match self.emitter.types().kind(ty) {
            types::Kind::Real32 => format!("{:?}_f32", value as f32),
            _ => format!("{value:?}_f64"),
        };
        if value.is_sign_negative() {
            format!("({written})")
        } else {
            written
        }
    }

    /// Vrai si cette valeur est rangée quelque part : la lire ne la calcule pas.
    pub(super) fn is_place(&self, value: &Expression) -> bool {
        match &value.kind {
            Kind::Local(_) | Kind::Constant(_) => true,
            Kind::Field(base, _) | Kind::Index(base, _) => self.is_place(base),
            _ => false,
        }
    }

    /// Nom de la constante qui contient cette liste, si c'en est une.
    fn constant_list(&mut self, value: &Expression) -> Option<String> {
        let is_list = matches!(self.emitter.types().kind(value.ty), types::Kind::List(_));
        match value.kind {
            Kind::Constant(rank) if is_list => Some(self.emitter.constant(rank)),
            _ => None,
        }
    }

    // --- Valeur possédée ---

    /// Calcul qui donne la valeur elle-même. Une valeur rangée est copiée, ou part si plus rien
    /// ne l'emploie.
    pub(super) fn own(&mut self, value: &'p Expression) -> String {
        match &value.kind {
            Kind::Integer(number) => self.integer(*number, value.ty),
            Kind::Real(number) => self.real(*number, value.ty),
            Kind::Boolean(is_true) => is_true.to_string(),
            Kind::Text(text) => format!("Text::Static({text:?})"),
            Kind::Constant(rank) => match self.constant_list(value) {
                Some(name) => format!("{name}.to_vec()"),
                None => self.emitter.constant(*rank),
            },
            Kind::Local(local) => self.own_local(*local),
            Kind::Field(..) | Kind::Index(..) => self.own_part(value),
            Kind::Measure(measure, base) => {
                let base = self.sequence(base);
                match measure {
                    Measure::Characters => format!("(({base}).chars().count() as i64)"),
                    Measure::Length | Measure::Bytes => format!("(({base}).len() as i64)"),
                }
            }
            Kind::Negate(operand) => {
                let (operand, site) = (self.own(operand), self.site(value.place));
                match self.emitter.types().is_real(value.ty) {
                    true => format!("(-{operand})"),
                    false => format!("negate({operand}, {site})"),
                }
            }
            Kind::Not(operand) => format!("(!{})", self.own(operand)),
            Kind::Calculate(operator, left, right) => self.calculate(value, *operator, left, right),
            Kind::Choose(parts) => {
                let [condition, first, second] = &**parts;
                let condition = self.own(condition);
                let (first, second) = (self.own(first), self.own(second));
                format!("(if {condition} {{ {first} }} else {{ {second} }})")
            }
            Kind::Range(first, last, is_inclusive) => {
                let (first, last) = (self.own(first), self.own(last));
                format!("Span {{ first: {first}, last: {last}, is_inclusive: {is_inclusive} }}")
            }
            Kind::Call(rule, arguments) => self.call(*rule, arguments, value.place),
            Kind::Invoke(local, arguments) => {
                let name = self.variables[*local].name.clone();
                let arguments: Vec<String> = arguments.iter().map(|one| self.read(one)).collect();
                format!("{name}({})", arguments.join(", "))
            }
            Kind::Primitive(primitive, arguments) => self.operate(value, *primitive, arguments),
            Kind::List(values) => {
                let values: Vec<String> = values.iter().map(|one| self.own(one)).collect();
                format!("vec![{}]", values.join(", "))
            }
            Kind::Filled(values) => {
                let is_map = matches!(self.emitter.types().kind(value.ty), types::Kind::Map(..));
                if matches!(self.emitter.types().kind(value.ty), types::Kind::Queue(_)) {
                    let values: Vec<String> = values.iter().map(|one| self.own(one)).collect();
                    return format!("VecDeque::from(vec![{}])", values.join(", "));
                }
                let (name, kind) = (self.fresh("m"), self.emitter.type_name(value.ty));
                let mut text = format!("{{ let mut {name}: {kind} = Table::default(); ");
                for part in values.chunks(if is_map { 2 } else { 1 }) {
                    let part: Vec<String> = part.iter().map(|one| self.own(one)).collect();
                    let _ = match is_map {
                        true => write!(text, "{name}.insert({}); ", part.join(", ")),
                        false => write!(text, "add_member(&mut {name}, {}); ", part[0]),
                    };
                }
                format!("{text}{name} }}")
            }
            Kind::Empty => match self.emitter.types().kind(value.ty) {
                types::Kind::List(_) => "Vec::new()".to_string(),
                types::Kind::Queue(_) => "VecDeque::new()".to_string(),
                _ => "Table::default()".to_string(),
            },
            Kind::Record(fields) => {
                let name = self.emitter.type_name(value.ty);
                let fields = fields.iter();
                let fields = fields.map(|(rank, one)| format!("f{rank}: {}", self.own(one)));
                let fields: Vec<String> = fields.collect();
                format!("{name} {{ {} }}", fields.join(", "))
            }
            Kind::With(base, fields) => {
                let name = self.fresh("w");
                let mut new = String::new();
                // Lire une variable ne se voit pas : les champs peuvent être calculés avant de
                // la prendre.
                let taken = match base.kind {
                    Kind::Local(local) if self.leaves(local, occurrences(value, local)) => {
                        self.mark_moved(local);
                        Some(self.variables[local].name.clone())
                    }
                    _ => None,
                };
                let owner = if taken.is_none() {
                    self.own(base)
                } else {
                    String::new()
                };
                let mut text = String::from("{ ");
                if taken.is_none() {
                    let _ = write!(text, "let mut {name} = {owner}; ");
                }
                for (rank, one) in fields {
                    let one = self.own(one);
                    if taken.is_none() {
                        let _ = write!(text, "{name}.f{rank} = {one}; ");
                    } else {
                        let field = self.fresh("f");
                        let _ = write!(text, "let {field} = {one}; ");
                        let _ = write!(new, "{name}.f{rank} = {field}; ");
                    }
                }
                if let Some(taken) = taken {
                    let _ = write!(text, "let mut {name} = {taken}; {new}");
                }
                text + &format!("{name} }}")
            }
            Kind::Variant(rank, values) => self.variant(value.ty, *rank, values),
            Kind::Try(outcome) => self.attempt(value, outcome),
            Kind::Join(parts) => format!("Text::Owned({})", self.join(parts)),
            Kind::Rule(_) | Kind::Action(_) | Kind::Lambda(..) => {
                unreachable!("une action se donne à une opération")
            }
        }
    }

    fn own_local(&mut self, local: usize) -> String {
        let Variable { name, ty, role, .. } = self.variables[local].clone();
        if self.emitter.is_scalar(ty) {
            return match role {
                Role::Exclusive => format!("(*{name})"),
                _ => name,
            };
        }
        if self.leaves(local, 1) {
            self.mark_moved(local);
            return name;
        }
        self.variables[local].is_copied = true;
        format!("{name}.clone()")
    }

    /// Copie, même si la valeur pourrait partir.
    pub(super) fn copied(&mut self, value: &'p Expression) -> String {
        match self.is_place(value) && !matches!(value.kind, Kind::Constant(_)) {
            true => format!("({}).clone()", self.view(value)),
            false => self.own(value),
        }
    }

    /// Champ ou case.
    fn own_part(&mut self, value: &'p Expression) -> String {
        if let (Kind::Field(base, rank), false) = (&value.kind, self.is_place(value)) {
            return format!("({}).f{rank}", self.own(base));
        }
        let place = self.place(value);
        match self.emitter.is_scalar(value.ty) {
            true => format!("({place})"),
            false => format!("({place}).clone()"),
        }
    }

    // --- Valeur lue sur place ---

    /// Ce qu'attend une règle ou une action : un nombre par valeur, le reste par référence.
    pub(super) fn read(&mut self, value: &'p Expression) -> String {
        match self.emitter.is_scalar(value.ty) {
            true => self.own(value),
            false => self.view(value),
        }
    }

    /// Liste à parcourir ou à consulter : une constante l'est là où elle se trouve. Les autres
    /// valeurs se lisent comme avec `view`.
    pub(super) fn sequence(&mut self, value: &'p Expression) -> String {
        self.constant_list(value)
            .unwrap_or_else(|| self.view(value))
    }

    /// Référence à la valeur, sans la copier si elle est rangée quelque part.
    pub(super) fn view(&mut self, value: &'p Expression) -> String {
        if matches!(value.kind, Kind::Constant(_)) {
            return format!("&{}", self.own(value));
        }
        if let Kind::Local(local) = value.kind {
            let Variable { name, ty, role, .. } = self.variables[local].clone();
            return match role {
                Role::Owned { .. } => format!("&{name}"),
                Role::View if self.emitter.is_scalar(ty) => format!("&{name}"),
                Role::View => name,
                Role::Exclusive => format!("&*{name}"),
            };
        }
        if let Kind::Choose(parts) = &value.kind {
            let [condition, first, second] = &**parts;
            if self.is_place(first) && self.is_place(second) {
                let condition = self.own(condition);
                let (first, second) = (self.view(first), self.view(second));
                return format!("(if {condition} {{ {first} }} else {{ {second} }})");
            }
        }
        if let Kind::Index(base, index) = &value.kind {
            return self.reach(value, base, index);
        }
        match self.is_place(value) {
            true => format!("&{}", self.place(value)),
            false => format!("&{}", self.own(value)),
        }
    }

    /// Texte à lire, sans construire celui qui est écrit dans le source.
    pub(super) fn text(&mut self, value: &'p Expression) -> String {
        match &value.kind {
            Kind::Text(text) => format!("{text:?}"),
            Kind::Join(parts) => format!("&{}", self.join(parts)),
            _ => self.view(value),
        }
    }

    /// Endroit où se lit une valeur rangée.
    pub(super) fn place(&mut self, value: &'p Expression) -> String {
        match &value.kind {
            Kind::Local(local) => self.variables[*local].name.clone(),
            Kind::Field(base, rank) => match &base.kind {
                Kind::Index(..) => format!("{}.f{rank}", self.view(base)),
                _ => format!("{}.f{rank}", self.place(base)),
            },
            Kind::Index(base, index) => format!("*{}", self.reach(value, base, index)),
            _ => self.own(value),
        }
    }

    /// Référence à une case ou à la valeur d'une clé.
    fn reach(
        &mut self,
        value: &'p Expression,
        base: &'p Expression,
        index: &'p Expression,
    ) -> String {
        let site = self.site(value.place);
        let owner = self.sequence(base);
        if let types::Kind::Map(key, _) = self.emitter.types().kind(base.ty) {
            let writer = self.emitter.writer(*key);
            return format!("entry({owner}, {}, {writer}, {site})", self.key(index));
        }
        format!("cell({owner}, {}, {site})", self.own(index))
    }

    /// Référence à une clé, nombre compris.
    pub(super) fn key(&mut self, value: &'p Expression) -> String {
        match self.emitter.is_scalar(value.ty) {
            true => format!("&{}", self.own(value)),
            false => self.view(value),
        }
    }

    // --- Valeur changée sur place ---

    /// Nom et calcul de chaque indice d'un endroit, dans l'ordre où ils sont écrits.
    pub(super) fn indices(&mut self, target: &'p Expression) -> (Vec<String>, Vec<String>) {
        match &target.kind {
            Kind::Field(base, _) => self.indices(base),
            Kind::Index(base, index) => {
                let (mut names, mut values) = self.indices(base);
                names.push(self.fresh("i"));
                let is_map = matches!(self.emitter.types().kind(base.ty), types::Kind::Map(..));
                values.push(if is_map {
                    self.key(index)
                } else {
                    self.own(index)
                });
                (names, values)
            }
            _ => (Vec::new(), Vec::new()),
        }
    }

    /// Endroit à gauche d'une affectation. `names` donne le nom de chaque indice.
    pub(super) fn path(&mut self, target: &'p Expression, names: &mut IntoIter<String>) -> String {
        match &target.kind {
            Kind::Local(local) => {
                let Variable { name, role, .. } = &self.variables[*local];
                match role {
                    Role::Exclusive => format!("(*{name})"),
                    _ => name.clone(),
                }
            }
            Kind::Field(base, rank) => format!("{}.f{rank}", self.path(base, names)),
            Kind::Index(base, _) => {
                let owner = self.exclusive(base, names);
                let index = names.next().unwrap_or_default();
                let site = self.site(target.place);
                if let types::Kind::Map(key, _) = self.emitter.types().kind(base.ty) {
                    let writer = self.emitter.writer(*key);
                    return format!("(*entry_mut({owner}, {index}, {writer}, {site}))");
                }
                format!("(*cell_mut({owner}, {index}, {site}))")
            }
            other => unreachable!("{other:?} n'est pas un endroit"),
        }
    }

    /// Accès exclusif à un endroit.
    pub(super) fn exclusive(
        &mut self,
        target: &'p Expression,
        names: &mut IntoIter<String>,
    ) -> String {
        format!("&mut {}", self.path(target, names))
    }

    // --- Calculs ---

    fn calculate(
        &mut self,
        value: &'p Expression,
        operator: Operator,
        left: &'p Expression,
        right: &'p Expression,
    ) -> String {
        let types = self.emitter.types();
        let ty = left.ty;
        let symbol = match operator {
            Operator::And => "&&",
            Operator::Or => "||",
            Operator::Equal => "==",
            Operator::Different => "!=",
            other => other.symbol(),
        };
        let is_total = matches!(operator, Operator::And | Operator::Or);
        let compares = matches!(
            operator,
            Operator::Equal
                | Operator::Different
                | Operator::Less
                | Operator::AtMost
                | Operator::More
                | Operator::AtLeast
        );
        if is_total || self.emitter.is_scalar(ty) && (compares || types.is_real(ty)) {
            return format!("({} {symbol} {})", self.own(left), self.own(right));
        }
        if compares {
            // Deux textes se comparent sans en construire un pour celui du source.
            let read = |body: &mut Self, one| match ty {
                Ty::TEXT => format!("bytes({})", body.text(one)),
                _ => format!("*({})", body.sequence(one)),
            };
            return format!("({} {symbol} {})", read(self, left), read(self, right));
        }
        let site = self.site(value.place);
        match types.kind(ty) {
            types::Kind::Text => format!("join({}, {})", self.text(left), self.text(right)),
            types::Kind::List(_) => {
                format!("chained({}, {})", self.own(left), self.sequence(right))
            }
            _ => {
                let name = match operator {
                    Operator::Add => "plus",
                    Operator::Subtract => "minus",
                    Operator::Multiply => "times",
                    Operator::Divide => "over",
                    _ => "remainder",
                };
                format!("{}.{name}({}, {site})", self.own(left), self.own(right))
            }
        }
    }

    /// Texte assemblé, comme un `String` de Rust.
    pub(super) fn join(&mut self, parts: &'p [Expression]) -> String {
        let name = self.fresh("t");
        // De quoi éviter de changer de place à mesure que le texte grandit.
        let size = |part: &Expression| match &part.kind {
            Kind::Text(text) => text.len(),
            _ => 12,
        };
        let size: usize = parts.iter().map(size).sum();
        let mut text = format!("{{ let mut {name} = String::with_capacity({size}); ");
        for part in parts {
            text += &self.push(part, &format!("&mut {name}"));
        }
        text + &format!("{name} }}")
    }

    /// Instruction qui donne à `operation` un texte assemblé puis oublié : sa place ressert.
    pub(super) fn passing(&mut self, operation: &str, parts: &'p [Expression]) -> String {
        let name = self.fresh("t");
        let mut text = format!("{{ let mut {name} = scratch(); ");
        for part in parts {
            text += &self.push(part, &format!("&mut {name}"));
        }
        text + &format!("{operation}(&{name}[..]); recycle({name}); }}")
    }

    /// Instruction qui ajoute une valeur à `target`, un `&mut String`, comme `show` l'écrit. Un
    /// texte fait de morceaux y va morceau par morceau.
    pub(super) fn push(&mut self, part: &'p Expression, target: &str) -> String {
        match &part.kind {
            Kind::Join(parts) => return parts.iter().map(|one| self.push(one, target)).collect(),
            Kind::Calculate(Operator::Add, left, right) if part.ty == Ty::TEXT => {
                return self.push(left, target) + &self.push(right, target);
            }
            Kind::Choose(parts) => {
                let condition = self.own(&parts[0]);
                let (yes, no) = (self.push(&parts[1], target), self.push(&parts[2], target));
                return format!("if {condition} {{ {yes}}} else {{ {no}}} ");
            }
            Kind::Primitive(Primitive::ToText, one) => return self.push(&one[0], target),
            Kind::Primitive(Primitive::Fixed, parts) => {
                let (long, digits) = (self.long(&parts[0]), self.own(&parts[1]));
                let site = self.site(part.place);
                return format!("push_fixed({target}, {long}, {digits}, {site}); ");
            }
            _ => {}
        }
        match self.emitter.types().kind(part.ty) {
            types::Kind::Text => format!("push_text({target}, {}); ", self.text(part)),
            types::Kind::Int => format!("push_int({target}, {}); ", self.own(part)),
            types::Kind::Real => format!("push_real({target}, {}); ", self.own(part)),
            _ => {
                let writer = self.emitter.writer(part.ty);
                format!("{writer}({}, 0, {target}); ", self.key(part))
            }
        }
    }

    fn variant(&mut self, ty: Ty, rank: usize, values: &'p [Expression]) -> String {
        let values: Vec<String> = values.iter().map(|one| self.own(one)).collect();
        let case = self.emitter.case(ty, rank, &values);
        // Rust n'a pas toujours de quoi deviner l'autre type.
        let parts = match self.emitter.types().kind(ty) {
            types::Kind::Data(Types::OUTCOME, parts) => parts.clone(),
            types::Kind::Data(0 | Types::READING, parts) if rank == 1 => parts.clone(),
            _ => return case,
        };
        let parts: Vec<String> = parts
            .iter()
            .map(|one| self.emitter.type_name(*one))
            .collect();
        let (name, values) = match case.split_once('(') {
            Some((name, values)) => (name.to_string(), format!("({values}")),
            None => (case, String::new()),
        };
        format!("{name}::<{}>{values}", parts.join(", "))
    }

    /// `: try` : la valeur, ou la fin de la règle avec l'échec.
    fn attempt(&mut self, value: &'p Expression, outcome: &'p Expression) -> String {
        let result = self.own(outcome);
        let reason = self.emitter.program.members[outcome.ty.rank()][1].fields[0].ty;
        let site = self.site(value.place);
        if self.is_script() {
            let text = self.fresh("t");
            let push = match reason {
                Ty::TEXT => format!("push_text(&mut {text}, &reason); "),
                _ => format!("{}(&reason, 0, &mut {text}); ", self.emitter.writer(reason)),
            };
            return format!(
                "(match {result} {{ Ok(value) => value, Err(reason) => {{ \
                 let mut {text} = String::new(); {push}unhandled({text}, {site}) }} }})"
            );
        }
        format!("(match {result} {{ Ok(value) => value, Err(reason) => return Err(reason) }})")
    }

    // --- Appels ---

    fn call(&mut self, rank: usize, arguments: &'p [Expression], place: Place) -> String {
        let rule = &self.emitter.program.rules[rank];
        let owned = self.taken(rank, arguments);
        let name = self.emitter.rule(rank, owned);
        let mut given = self.context(rank, place);
        if !rule.is_state {
            for (place, (argument, local)) in arguments.iter().zip(&rule.locals).enumerate() {
                given.push(match place < 32 && owned >> place & 1 == 1 {
                    true => self.own(argument),
                    false => self.received(argument, local.ty),
                });
            }
            return format!("{name}({})", given.join(", "));
        }
        // Les autres valeurs se calculent avant de prendre l'accès exclusif.
        let (target, rest) = (&arguments[0], &arguments[1..]);
        let (mut names, mut values) = self.indices(target);
        let place = self.exclusive(target, &mut names.clone().into_iter());
        given.push(place);
        for (place, (argument, local)) in rest.iter().zip(&rule.locals[1..]).enumerate() {
            let argument = match place < 31 && owned >> (place + 1) & 1 == 1 {
                true => self.own(argument),
                false => self.received(argument, local.ty),
            };
            values.push(argument);
            names.push(self.fresh("a"));
            given.push(names[names.len() - 1].clone());
        }
        matched(&names, &values, &format!("{name}({})", given.join(", ")))
    }

    /// Ce qu'une règle reçoit avant les valeurs du programme : la profondeur des règles en cours et
    /// l'endroit de l'appel, si elle les emploie.
    fn context(&mut self, rank: usize, place: Place) -> Vec<String> {
        let mut context = Vec::new();
        if self.emitter.has_depth[rank] {
            context.push("depth".to_string());
        }
        if self.emitter.is_library(rank) {
            context.push(self.site(place));
        }
        context
    }

    /// Valeurs à donner en propre à cette règle, un bit pour chacune : celles qu'elle garde, si
    /// elles viennent d'être calculées ou ne servent plus ici.
    fn taken(&self, rank: usize, arguments: &[Expression]) -> u32 {
        let consumed = self.emitter.consumed[rank];
        let is_taken = |place: usize, argument: &Expression| {
            consumed >> place & 1 == 1 && (self.is_new(argument) || self.leaves_as(argument))
        };
        let taken = arguments.iter().take(32).enumerate();
        let taken = taken.filter(|(place, argument)| is_taken(*place, argument));
        taken.fold(0, |mask, (place, _)| mask | 1 << place)
    }

    /// Vrai si la valeur vient d'être calculée : personne d'autre ne la tient.
    pub(super) fn is_new(&self, value: &Expression) -> bool {
        match &value.kind {
            Kind::Choose(parts) => self.is_new(&parts[1]) && self.is_new(&parts[2]),
            _ => !self.is_place(value),
        }
    }

    /// Valeur donnée à une règle, ou action.
    fn received(&mut self, argument: &'p Expression, ty: Ty) -> String {
        if let types::Kind::Action(parameters, result) = self.emitter.types().kind(ty) {
            return self.action(argument, parameters, *result);
        }
        self.read(argument)
    }

    /// Action donnée à une règle : elle reçoit les nombres par valeur, le reste par référence.
    fn action(&mut self, action: &'p Expression, parameters: &[Ty], result: Ty) -> String {
        if let Kind::Action(local) = action.kind {
            return self.variables[local].name.clone();
        }
        let names: Vec<String> = parameters.iter().map(|_| self.fresh("p")).collect();
        let mut written = Vec::new();
        for (name, ty) in names.iter().zip(parameters) {
            let kind = self.emitter.received(*ty, Role::View, false);
            written.push(format!("{name}: {kind}"));
        }
        let result = self.emitter.type_name(result);
        let body = self.applied(action, &names);
        format!("&|{}| -> {result} {{ {body} }}", written.join(", "))
    }

    /// Corps d'une action, une fois ses valeurs nommées. Les nombres y sont par valeur, le reste
    /// par référence.
    pub(super) fn applied(&mut self, action: &'p Expression, names: &[String]) -> String {
        match &action.kind {
            Kind::Lambda(locals, body) => {
                let mut text = String::new();
                for (local, name) in locals.iter().zip(names) {
                    let _ = write!(text, "let {} = {name}; ", self.variables[*local].name);
                }
                self.lambdas += 1;
                let body = self.own(body);
                self.lambdas -= 1;
                text + &body
            }
            Kind::Action(local) => {
                format!("{}({})", self.variables[*local].name, names.join(", "))
            }
            Kind::Rule(rank) => {
                let mut given = self.context(*rank, action.place);
                given.extend_from_slice(names);
                format!("{}({})", self.emitter.rule(*rank, 0), given.join(", "))
            }
            other => unreachable!("{other:?} n'est pas une action"),
        }
    }
}
