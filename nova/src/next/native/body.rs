//! Règles et instructions.

use std::fmt::Write as _;

use super::{Emitter, can_leave, count_uses, occurrences};
use crate::next::library::Primitive;
use crate::next::syntax::Operator;
use crate::next::typed::{self, Each, Expression, Inspect, Kind, Pattern, Role, Rule, Statement};
use crate::next::types::{self, Ty};

/// Variable de la règle en cours, ou valeur nommée par la traduction.
#[derive(Clone)]
pub(super) struct Variable {
    pub name: String,
    pub ty: Ty,
    pub role: Role,
    /// Boucles ouvertes à sa déclaration.
    pub loops: usize,
    /// Variable dont celle-ci a pris une partie.
    origin: Option<usize>,
    /// Vrai si la règle la donne ou la garde : la recevoir en propre évite une copie.
    pub is_moved: bool,
    /// Vrai si elle est copiée au moins une fois.
    pub is_copied: bool,
}

pub(super) struct Body<'e, 'p> {
    pub emitter: &'e mut Emitter<'p>,
    pub rule: &'p Rule,
    /// Rang de la règle, ou rien pour les instructions du programme.
    rank: Option<usize>,
    /// Valeurs reçues en propre, un bit pour chacune.
    owned: u32,
    text: String,
    indent: usize,
    pub variables: Vec<Variable>,
    /// Apparitions de chaque variable dans toute la règle.
    pub uses: Vec<usize>,
    /// Pour chaque boucle ouverte, les instructions Rust de `stop` et de `skip`.
    loops: Vec<(String, String)>,
    /// Noms déjà donnés par la traduction.
    names: usize,
    /// Variables parcourues ou examinées par un bloc ouvert : elles ne peuvent pas partir.
    pub borrowed: Vec<usize>,
    /// Actions en cours d'écriture. Ce qu'elles emploient reste à la règle.
    pub lambdas: usize,
    /// Dernier calcul à employer une variable, ou toutes s'il est rendu par la règle.
    pub last: Option<(Option<usize>, &'p Expression)>,
    /// Textes dont une première traduction a montré qu'ils sont copiés.
    shared: Vec<usize>,
}

impl<'e, 'p> Body<'e, 'p> {
    pub(super) fn new(emitter: &'e mut Emitter<'p>, rank: Option<usize>, owned: u32) -> Self {
        let program = emitter.program;
        let rule = rank.map_or(&program.script, |rank| &program.rules[rank]);
        let variables = rule.locals.iter().enumerate();
        let variables = variables.map(|(rank, local)| Variable {
            name: format!("{}_{rank}", local.name),
            ty: local.ty,
            role: match rank < rule.parameters && rank < 32 && owned >> rank & 1 == 1 {
                true => Role::Owned { is_state: false },
                false => local.role,
            },
            loops: 0,
            origin: None,
            is_moved: false,
            is_copied: false,
        });
        Body {
            rule,
            rank,
            owned,
            text: String::new(),
            indent: 1,
            variables: variables.collect(),
            uses: count_uses(&rule.body, rule.locals.len()),
            loops: Vec::new(),
            names: 0,
            borrowed: Vec::new(),
            lambdas: 0,
            last: None,
            shared: Vec::new(),
            emitter,
        }
    }

    /// Traduit une première fois pour savoir ce qui est copié ou donné.
    fn tried(emitter: &'e mut Emitter<'p>, rank: Option<usize>, owned: u32) -> Vec<Variable> {
        let mut body = Body::new(emitter, rank, owned);
        body.block(&body.rule.body);
        body.variables
    }

    /// Valeurs que cette règle gagnerait à recevoir en propre, un bit pour chacune.
    pub(super) fn consumed(emitter: &'e mut Emitter<'p>, rank: usize) -> u32 {
        let rule = &emitter.program.rules[rank];
        let is_candidate = |local: &typed::Local| {
            let is_action = matches!(emitter.types().kind(local.ty), types::Kind::Action(..));
            local.role == Role::View && !is_action && !emitter.is_scalar(local.ty)
        };
        let received = rule.locals[..rule.parameters.min(32)].iter().enumerate();
        let candidates = received.filter(|(_, local)| is_candidate(local));
        let candidates = candidates.fold(0, |mask, (rank, _)| mask | 1 << rank);
        if candidates == 0 {
            return 0;
        }
        let variables = Body::tried(emitter, Some(rank), candidates);
        let moved = variables.iter().take(32).enumerate();
        let moved = moved.filter(|(_, variable)| variable.is_moved);
        moved.fold(0, |mask, (rank, _)| mask | 1 << rank) & candidates
    }

    /// La traduction finale, qui sait quels textes seront copiés.
    pub(super) fn informed(emitter: &'e mut Emitter<'p>, rank: Option<usize>, owned: u32) -> Self {
        let variables = Body::tried(&mut *emitter, rank, owned)
            .into_iter()
            .enumerate();
        let shared = variables.filter(|(_, one)| one.is_copied && one.ty == Ty::TEXT);
        let shared = shared.map(|(rank, _)| rank).collect();
        let mut body = Body::new(emitter, rank, owned);
        body.shared = shared;
        body
    }

    pub(super) fn function(mut self) -> String {
        let rank = self.rank.unwrap_or_default();
        let rule = self.rule;
        let mut parameters = Vec::new();
        if self.emitter.has_depth[rank] {
            parameters.push("depth: u32".to_string());
        }
        if self.emitter.is_library(rank) {
            parameters.push("at: u32".to_string());
        }
        for local in 0..rule.parameters {
            let Variable { name, ty, role, .. } = self.variables[local].clone();
            let kind = self.emitter.received(ty, role, rule.is_recursive);
            parameters.push(format!("{name}: {kind}"));
        }
        let result = match rule.result {
            Ty::NOTHING => String::new(),
            ty => format!(" -> {}", self.emitter.type_name(ty)),
        };
        if rule.is_recursive {
            let site = self.site(rule.place);
            self.line(&format!("let depth = deeper(depth, {site});"));
        }
        self.block(&rule.body);
        if rule.result != Ty::NOTHING {
            self.line("never()");
        }
        let name = self.emitter.rule_name(rank, self.owned);
        let parameters = parameters.join(", ");
        let inside = match self.emitter.is_inside[rank] {
            true => "#[inline(always)]\n",
            false => "",
        };
        let text = self.text;
        format!("{inside}fn {name}({parameters}){result} {{\n{text}}}\n\n")
    }

    /// Constante composée. Une liste reste où elle est, personne ne la construit.
    pub(super) fn constant(mut self, rank: usize) -> String {
        let value = &self.emitter.program.constants[rank];
        let kind = self.emitter.types().kind(value.ty);
        if let (types::Kind::List(one), Kind::List(values)) = (kind, &value.kind) {
            let one = self.emitter.type_name(*one);
            let values: Vec<String> = values.iter().map(|value| self.own(value)).collect();
            return format!("const C{rank}: &[{one}] = &[{}];\n\n", values.join(", "));
        }
        let (kind, value) = (self.emitter.type_name(value.ty), self.own(value));
        format!("const C{rank}: {kind} = {value};\n\n")
    }

    pub(super) fn script(mut self) -> String {
        self.line("begin(&SITES, &FILES);");
        self.line("let depth: u32 = 0;");
        self.block(&self.rule.body);
        self.line("finish();");
        format!("fn script() {{\n{}}}\n\n", self.text)
    }

    pub(super) fn line(&mut self, text: &str) {
        for _ in 0..self.indent {
            self.text.push_str("    ");
        }
        self.text.push_str(text);
        self.text.push('\n');
    }

    fn open(&mut self, text: &str) {
        self.line(text);
        self.indent += 1;
    }

    fn close(&mut self, text: &str) {
        self.indent -= 1;
        self.line(text);
    }

    /// Nom qu'aucune variable du source ne peut avoir : les siennes finissent par un rang.
    pub(super) fn fresh(&mut self, prefix: &str) -> String {
        self.names += 1;
        format!("{prefix}{}", self.names)
    }

    /// Vrai si plus rien n'emploiera cette variable après ce calcul, qui l'emploie `within`
    /// fois : sa valeur peut partir.
    pub(super) fn leaves(&self, local: usize, within: usize) -> bool {
        let Variable { role, loops, .. } = self.variables[local];
        let is_last = |(only, last): (Option<usize>, &Expression)| {
            only.is_none_or(|only| only == local) && occurrences(last, local) == within
        };
        matches!(role, Role::Owned { .. })
            && self.lambdas == 0
            && !self.borrowed.contains(&local)
            && (self.uses[local] == within && loops == self.loops.len()
                || self.last.is_some_and(is_last))
    }

    /// De même pour un calcul, s'il n'est que cette variable.
    pub(super) fn leaves_as(&self, value: &Expression) -> bool {
        matches!(value.kind, Kind::Local(local) if self.leaves(local, 1))
    }

    /// Retient que la valeur d'une variable part, ainsi que celle dont elle vient.
    pub(super) fn mark_moved(&mut self, local: usize) {
        let mut next = Some(local);
        while let Some(local) = next {
            self.variables[local].is_moved = true;
            next = self.variables[local].origin;
        }
    }

    /// Vrai si la valeur est un simple booléen écrit.
    fn is_always(value: &Expression) -> bool {
        matches!(value.kind, Kind::Boolean(true))
    }

    // --- Instructions ---

    fn block(&mut self, statements: &'p [Statement]) {
        for statement in statements {
            self.statement(statement);
        }
    }

    fn statement(&mut self, statement: &'p Statement) {
        match statement {
            Statement::Declare { local, value } => {
                let is_built = !matches!(value.kind, Kind::Text(_));
                let mut value = self.own(value);
                self.variables[*local].loops = self.loops.len();
                let Variable { name, ty, role, .. } = self.variables[*local].clone();
                if is_built && self.shared.contains(local) {
                    value += ".into_shared()";
                }
                let kind = self.emitter.type_name(ty);
                let word = match role {
                    Role::Owned { is_state: true } => "let mut",
                    _ => "let",
                };
                self.line(&format!("{word} {name}: {kind} = {value};"));
            }
            Statement::Change { target, value } => self.change(target, value),
            Statement::Evaluate(value) => {
                let value = self.own(value);
                self.line(&format!("{value};"));
            }
            Statement::Give { value: Some(value) } => {
                self.last = Some((None, value));
                let value = self.own(value);
                self.last = None;
                self.line(&format!("return {value};"));
            }
            Statement::Give { value: None } => self.line("return;"),
            Statement::When {
                branches,
                otherwise,
            } => {
                for (rank, (condition, body)) in branches.iter().enumerate() {
                    let condition = self.own(condition);
                    if rank == 0 {
                        self.open(&format!("if {condition} {{"));
                    } else {
                        self.indent -= 1;
                        self.open(&format!("}} else if {condition} {{"));
                    }
                    self.block(body);
                }
                if !otherwise.is_empty() {
                    self.indent -= 1;
                    self.open("} else {");
                    self.block(otherwise);
                }
                self.close("}");
            }
            Statement::While {
                condition, body, ..
            } => {
                let label = self.fresh("'l");
                // Rust sait qu'un `loop` sans sortie n'a pas de suite.
                let is_always = Self::is_always(condition);
                self.enter_loop(&label);
                match is_always {
                    true => self.open(&format!("{label}: loop {{")),
                    false => {
                        let condition = self.own(condition);
                        self.open(&format!("{label}: while {condition} {{"));
                    }
                }
                self.block(body);
                self.close("}");
                self.loops.pop();
            }
            Statement::Each(each) => self.each(each),
            Statement::Inspect(inspect) => self.inspect(inspect),
            Statement::Stop => {
                let (stop, _) = self.loops[self.loops.len() - 1].clone();
                self.line(&stop);
            }
            Statement::Skip => {
                let (_, skip) = self.loops[self.loops.len() - 1].clone();
                self.line(&skip);
            }
        }
    }

    fn enter_loop(&mut self, label: &str) {
        self.loops
            .push((format!("break {label};"), format!("continue {label};")));
    }

    fn change(&mut self, target: &'p Expression, value: &'p Expression) {
        if let Some((grown, added)) = self.added_to(target, value) {
            return self.append(grown, &added);
        }
        if let Kind::Index(base, key) = &target.kind {
            if let types::Kind::Map(..) = self.emitter.types().kind(base.ty) {
                let (mut names, mut values) = self.indices(base);
                let (key_name, value_name) = (self.fresh("k"), self.fresh("v"));
                values.push(self.own(key));
                values.push(self.own(value));
                let table = self.exclusive(base, &mut names.clone().into_iter());
                names.extend([key_name.clone(), value_name.clone()]);
                let call = format!("{{ ({table}).insert({key_name}, {value_name}); }}");
                let change = matched(&names, &values, &call);
                return self.line(&format!("{change};"));
            }
        }
        let (mut names, mut values) = self.indices(target);
        if names.is_empty() {
            // L'ancienne valeur ne servira plus : le calcul peut la prendre.
            if let Kind::Local(local) = target.kind {
                self.last = Some((Some(local), value));
            }
            let value = self.own(value);
            self.last = None;
            let target = self.path(target, &mut names.into_iter());
            return self.line(&format!("{target} = {value};"));
        }
        let place = self.path(target, &mut names.clone().into_iter());
        let name = self.fresh("v");
        values.push(self.own(value));
        names.push(name.clone());
        let change = matched(&names, &values, &format!("{{ {place} = {name}; }}"));
        self.line(&format!("{change};"));
    }

    /// Endroit et valeurs ajoutées si l'instruction s'écrit `x becomes x + a + b`, pour un texte ou
    /// une liste.
    fn added_to(
        &self,
        target: &Expression,
        value: &'p Expression,
    ) -> Option<(&'p Expression, Vec<&'p Expression>)> {
        let is_list = matches!(self.emitter.types().kind(target.ty), types::Kind::List(_));
        if target.ty != Ty::TEXT && !is_list {
            return None;
        }
        let mut added = Vec::new();
        let mut current = value;
        while let Kind::Calculate(Operator::Add, left, right) = &current.kind {
            added.push(&**right);
            current = left;
        }
        added.reverse();
        (!added.is_empty() && target.is_same_place(current)).then_some((current, added))
    }

    /// Ajoute à la fin sans refaire le début. Les valeurs sont toutes calculées avant, sauf si un
    /// texte peut les recevoir morceau par morceau sans que rien ne le voie.
    fn append(&mut self, target: &'p Expression, added: &[&'p Expression]) {
        let local = target.path().map_or(usize::MAX, |(local, _)| local);
        let (mut names, mut values) = self.indices(target);
        let place = self.path(target, &mut names.clone().into_iter());
        let is_text = target.ty == Ty::TEXT;
        let mut calls = String::new();
        if is_text
            && added
                .iter()
                .all(|one| occurrences(one, local) == 0 && !can_leave(one))
        {
            let text = self.fresh("t");
            let _ = write!(calls, "let {text} = {place}.growing(); ");
            for one in added {
                calls += &self.push(one, &text);
            }
            let change = matched(&names, &values, &format!("{{ {calls}}}"));
            return self.line(&format!("{change};"));
        }
        for one in added {
            let name = self.fresh("v");
            let _ = match (&one.kind, is_text) {
                (Kind::List(items), false) if items.len() == 1 => {
                    values.push(self.own(&items[0]));
                    write!(calls, "{place}.push({name}); ")
                }
                // Un texte ne peut pas être lu pendant qu'il grandit.
                (_, true) if occurrences(one, local) > 0 => {
                    values.push(self.own(one));
                    write!(calls, "push_text({place}.growing(), &{name}); ")
                }
                (_, true) => {
                    values.push(self.text(one));
                    write!(calls, "push_text({place}.growing(), {name}); ")
                }
                (_, false) => {
                    values.push(self.own(one));
                    write!(calls, "{place}.extend({name}); ")
                }
            };
            names.push(name);
        }
        let change = matched(&names, &values, &format!("{{ {calls}}}"));
        self.line(&format!("{change};"));
    }

    // --- Parcours ---

    fn each(&mut self, each: &'p Each) {
        self.loops_reset(each);
        match &each.source.kind {
            Kind::Range(first, last, is_inclusive) => {
                self.each_integer(each, first, last, *is_inclusive);
            }
            Kind::Primitive(Primitive::ConsoleLines, _) => {
                let site = self.site(each.source.place);
                self.each_received(each, &format!("next_line({site})"));
            }
            _ => match self.emitter.types().kind(each.source.ty) {
                types::Kind::Stream(one) => {
                    let next = if *one == Ty::TEXT {
                        "next_text"
                    } else {
                        "next_row"
                    };
                    let (stream, rows) = (self.own(&each.source), self.fresh("r"));
                    let site = self.site(each.source.place);
                    // Un fichier est fermé à la fin du bloc, quelle que soit la façon d'en sortir.
                    self.open("{");
                    self.line(&format!("let mut {rows} = {stream};"));
                    self.each_received(each, &format!("{next}(&mut {rows}, {site})"));
                    self.close("}");
                }
                _ => self.each_value(each),
            },
        }
    }

    /// Les variables du parcours naissent dans la boucle.
    fn loops_reset(&mut self, each: &Each) {
        for local in each.locals.into_iter().flatten() {
            self.variables[local].loops = self.loops.len() + 1;
        }
    }

    fn each_integer(
        &mut self,
        each: &'p Each,
        first: &'p Expression,
        last: &'p Expression,
        is_inclusive: bool,
    ) {
        let label = self.fresh("'l");
        let name = |body: &Self, rank: usize| {
            each.locals[rank].map(|local| body.variables[local].name.clone())
        };
        let (value, rank) = (name(self, 0), name(self, 1));
        // La fin d'une boucle de Rust est exclue. Une borne connue peut l'être aussi.
        let end = match last.kind {
            Kind::Integer(last) if is_inclusive && last < i64::MAX => {
                Some(self.integer(last + 1, Ty::INT))
            }
            _ if is_inclusive => None,
            _ => Some(self.own(last)),
        };
        let first = self.own(first);
        if let Some(end) = end {
            let value = value.unwrap_or_else(|| "_".to_string());
            self.enter_loop(&label);
            if let Some(rank) = rank {
                let counter = self.fresh("n");
                self.open(&format!(
                    "{label}: for ({counter}, {value}) in ({first}..{end}).enumerate() {{"
                ));
                self.line(&format!("let {rank}: i64 = {counter} as i64;"));
            } else {
                self.open(&format!("{label}: for {value} in {first}..{end} {{"));
            }
            self.block(&each.body);
            self.close("}");
            self.loops.pop();
            return;
        }
        // Le dernier entier peut être le plus grand : il est comparé avant d'avancer.
        let last = self.own(last);
        let (next, end, turn) = (self.fresh("n"), self.fresh("e"), self.fresh("'t"));
        self.open("{");
        self.line(&format!(
            "let (mut {next}, {end}): (i64, i64) = ({first}, {last});"
        ));
        let counter = rank.as_ref().map(|_| self.fresh("c"));
        if let Some(counter) = &counter {
            self.line(&format!("let mut {counter}: i64 = 0;"));
        }
        self.loops
            .push((format!("break {label};"), format!("break {turn};")));
        self.open(&format!("if {next} <= {end} {{ {label}: loop {{"));
        self.open(&format!("{turn}: {{"));
        if let Some(value) = value {
            self.line(&format!("let {value}: i64 = {next};"));
        }
        if let (Some(rank), Some(counter)) = (rank, &counter) {
            self.line(&format!("let {rank}: i64 = {counter};"));
        }
        self.block(&each.body);
        self.close("}");
        self.line(&format!("if {next} == {end} {{ break {label}; }}"));
        self.line(&format!("{next} += 1;"));
        if let Some(counter) = counter {
            self.line(&format!("{counter} += 1;"));
        }
        self.close("} }");
        self.close("}");
        self.loops.pop();
    }

    /// Valeurs lues une par une dans l'entrée.
    fn each_received(&mut self, each: &'p Each, next: &str) {
        let label = self.fresh("'l");
        let received = self.fresh("s");
        self.open("{");
        let counter = each.locals[1].map(|_| self.fresh("c"));
        if let Some(counter) = &counter {
            self.line(&format!("let mut {counter}: i64 = -1;"));
        }
        self.enter_loop(&label);
        self.open(&format!("{label}: while let Some({received}) = {next} {{"));
        if let Some(local) = each.locals[0] {
            let name = self.variables[local].name.clone();
            self.line(&format!("let {name} = &{received};"));
        }
        if let (Some(local), Some(counter)) = (each.locals[1], counter) {
            let name = self.variables[local].name.clone();
            self.line(&format!("{counter} += 1;"));
            self.line(&format!("let {name}: i64 = {counter};"));
        }
        self.block(&each.body);
        self.close("}");
        self.loops.pop();
        self.close("}");
    }

    /// Valeurs d'une collection.
    fn each_value(&mut self, each: &'p Each) {
        let source = &each.source;
        let kind = self.emitter.types().kind(source.ty).clone();
        let label = self.fresh("'l");
        let is_sequence = matches!(kind, types::Kind::List(_) | types::Kind::Queue(_));
        let is_given = !each.is_state
            && is_sequence
            && (each.is_snapshot || !self.is_place(source) || self.leaves_as(source));
        let origin = match source.kind {
            Kind::Local(local) if is_given && !each.is_snapshot => Some(local),
            _ => None,
        };
        if let (true, Some(local)) = (is_given, each.locals[0]) {
            self.variables[local].role = Role::Owned { is_state: false };
            self.variables[local].origin = origin;
        }
        let element = |body: &Self, local: Option<usize>| match local {
            None => "_".to_string(),
            Some(local) => {
                let variable = &body.variables[local];
                let is_copied = variable.role != Role::Exclusive
                    && body.emitter.is_scalar(variable.ty)
                    && !is_given;
                format!("{}{}", if is_copied { "&" } else { "" }, variable.name)
            }
        };
        let first = element(self, each.locals[0]);

        let borrowed = self.borrowed.len();
        let (names, values) = match each.is_state {
            true => self.indices(source),
            false => (Vec::new(), Vec::new()),
        };
        let values_read = if each.is_state {
            let place = self.exclusive(source, &mut names.clone().into_iter());
            format!("({place}).iter_mut()")
        } else if is_given {
            let value = match origin {
                Some(_) => self.place(source),
                None if each.is_snapshot => self.copied(source),
                None => self.own(source),
            };
            format!("({value}).into_iter()")
        } else {
            let value = match each.is_snapshot {
                true => format!("({})", self.copied(source)),
                false => format!("({})", self.sequence(source)),
            };
            match kind {
                types::Kind::Range => format!("({}).iter()", self.own(source)),
                types::Kind::Set(_) => format!("{value}.iter().map(|(one, _)| one)"),
                _ => format!("{value}.iter()"),
            }
        };
        if !is_given {
            self.borrowed.extend(source.path().map(|(local, _)| local));
        }
        if !names.is_empty() {
            let (names, values) = (names.join(", "), values.join(", "));
            self.open(&format!("match ({values},) {{ ({names},) => {{"));
        }
        self.enter_loop(&label);
        let is_map = matches!(kind, types::Kind::Map(..));
        // Un intervalle gardé dans une variable donne ses entiers, pas des références.
        let first = match kind {
            types::Kind::Range => first.trim_start_matches('&').to_string(),
            _ => first,
        };
        match each.locals[1] {
            _ if is_map => {
                let second = element(self, each.locals[1]);
                self.open(&format!(
                    "{label}: for ({first}, {second}) in {values_read} {{"
                ));
            }
            None => self.open(&format!("{label}: for {first} in {values_read} {{")),
            Some(local) => {
                let (counter, rank) = (self.fresh("n"), self.variables[local].name.clone());
                self.open(&format!(
                    "{label}: for ({counter}, {first}) in {values_read}.enumerate() {{"
                ));
                self.line(&format!("let {rank}: i64 = {counter} as i64;"));
            }
        }
        self.block(&each.body);
        self.close("}");
        self.loops.pop();
        if !names.is_empty() {
            self.close("} }");
        }
        self.borrowed.truncate(borrowed);
    }

    // --- Choix ---

    fn inspect(&mut self, inspect: &'p Inspect) {
        let subject = &inspect.subject;
        let borrowed = self.borrowed.len();
        let is_text = subject.ty == Ty::TEXT;
        let is_given = !is_text
            && !self.emitter.is_scalar(subject.ty)
            && (inspect.is_snapshot || !self.is_place(subject) || self.leaves_as(subject));
        let origin = match subject.kind {
            Kind::Local(local) if is_given && !inspect.is_snapshot => Some(local),
            _ => None,
        };
        let read = match is_given {
            _ if is_text => format!("({}).as_str()", self.view(subject)),
            _ if origin.is_some() => self.place(subject),
            true if inspect.is_snapshot => self.copied(subject),
            true => self.own(subject),
            false => self.read(subject),
        };
        if !is_given {
            self.borrowed.extend(subject.path().map(|(local, _)| local));
        }
        self.open(&format!("match {read} {{"));
        for case in &inspect.cases {
            let mut copies = Vec::new();
            let pattern = match &case.pattern {
                Pattern::Variant(rank, locals) => {
                    let mut names = Vec::new();
                    for local in locals {
                        let Some(local) = *local else {
                            names.push("_".to_string());
                            continue;
                        };
                        self.variables[local].loops = self.loops.len();
                        let Variable { name, ty, .. } = self.variables[local].clone();
                        if is_given {
                            self.variables[local].role = Role::Owned { is_state: false };
                            self.variables[local].origin = origin;
                        } else if self.emitter.is_scalar(ty) {
                            copies.push(format!("let {name} = *{name};"));
                        }
                        names.push(name);
                    }
                    self.emitter.case(subject.ty, *rank, &names)
                }
                Pattern::Values(values) => {
                    let values = values.iter().map(|(first, last)| Self::known(first, last));
                    values.collect::<Vec<_>>().join(" | ")
                }
            };
            self.open(&format!("{pattern} => {{"));
            for copy in copies {
                self.line(&copy);
            }
            self.block(&case.body);
            self.close("}");
        }
        if let Some(otherwise) = &inspect.otherwise {
            self.open("_ => {");
            self.block(otherwise);
            self.close("}");
        }
        self.close("}");
        self.borrowed.truncate(borrowed);
    }

    /// Motif d'une constante ou d'un intervalle de constantes.
    fn known(first: &Expression, last: &Expression) -> String {
        match (&first.kind, &last.kind) {
            (Kind::Text(text), _) => format!("{text:?}"),
            (Kind::Boolean(value), _) => value.to_string(),
            (Kind::Integer(first), Kind::Integer(last)) if first == last => first.to_string(),
            (Kind::Integer(first), Kind::Integer(last)) => format!("{first}..={last}"),
            other => unreachable!("{other:?} n'est pas une constante d'un cas"),
        }
    }
}

/// `match (a, b) { (x, y) => suite }` : les valeurs se calculent dans l'ordre, et ce qu'elles
/// empruntent reste en vie jusqu'à la fin de la suite.
pub(super) fn matched(names: &[String], values: &[String], body: &str) -> String {
    match names {
        [] => body.to_string(),
        _ => format!(
            "match ({},) {{ ({},) => {body} }}",
            values.join(", "),
            names.join(", ")
        ),
    }
}
