//! Accès aux variables. Une grande valeur est lue là où elle se trouve : rien ne doit la
//! changer avant la fin de cette lecture. Ce contrôle refuse les calculs où l'ordre aurait un
//! effet, et repère les parcours qui doivent garder leur première valeur.

use crate::diagnostic::{Code, Diagnostic};
use crate::next::syntax::Place;
use crate::next::typed::{Each, Expression, Inspect, Kind, Local, Rule, Statement};
use crate::next::types::Types;

/// Une variable, puis ses champs jusqu'à la première case.
type Path = (usize, Vec<usize>);

/// `changes[r]` dit si la règle `r` change sur place la valeur qu'elle reçoit.
pub(super) fn check(rule: &mut Rule, types: &Types, changes: &[bool]) -> Vec<Diagnostic> {
    let mut access = Access {
        locals: &rule.locals,
        types,
        changes,
        locked: Vec::new(),
        errors: Vec::new(),
    };
    access.block(&mut rule.body);
    access.errors
}

struct Access<'a> {
    locals: &'a [Local],
    types: &'a Types,
    changes: &'a [bool],
    /// Listes dont les éléments sont en train de changer sur place.
    locked: Vec<Path>,
    errors: Vec<Diagnostic>,
}

/// Vrai si changer l'un de ces endroits change l'autre.
fn overlap(left: &Path, right: &Path) -> bool {
    left.0 == right.0
        && left
            .1
            .iter()
            .zip(&right.1)
            .all(|(left, right)| left == right)
}

impl Access<'_> {
    fn block(&mut self, statements: &mut [Statement]) {
        for statement in statements {
            self.statement(statement);
        }
    }

    fn statement(&mut self, statement: &mut Statement) {
        match statement {
            Statement::Declare { value, .. } => self.expression(value),
            Statement::Change { target, value } => {
                self.expression(target);
                self.expression(value);
                let indices = indices(target);
                self.follow(&indices, value);
            }
            Statement::Evaluate(value) | Statement::Give { value: Some(value) } => {
                self.expression(value);
            }
            Statement::Give { value: None } | Statement::Stop | Statement::Skip => {}
            Statement::When {
                branches,
                otherwise,
            } => {
                for (condition, body) in branches {
                    self.expression(condition);
                    self.block(body);
                }
                self.block(otherwise);
            }
            Statement::While {
                condition, body, ..
            } => {
                self.expression(condition);
                self.block(body);
            }
            Statement::Each(each) => self.each(each),
            Statement::Inspect(inspect) => self.inspect(inspect),
        }
    }

    fn each(&mut self, each: &mut Each) {
        self.expression(&each.source);
        let path = each.source.path();
        if let (true, Some(path)) = (each.is_state, path.clone()) {
            self.locked.push(path);
            self.block(&mut each.body);
            self.locked.pop();
            return;
        }
        self.block(&mut each.body);
        each.is_snapshot = path.is_some_and(|path| self.is_changed(&path, &each.body));
    }

    fn inspect(&mut self, inspect: &mut Inspect) {
        self.expression(&inspect.subject);
        let path = inspect.subject.path();
        for case in &mut inspect.cases {
            self.block(&mut case.body);
        }
        if let Some(otherwise) = &mut inspect.otherwise {
            self.block(otherwise);
        }
        inspect.is_snapshot = path.is_some_and(|path| {
            let mut cases = inspect.cases.iter();
            cases.any(|case| self.is_changed(&path, &case.body))
        });
    }

    fn expression(&mut self, value: &Expression) {
        if let Some(path) = value.path() {
            if self.locked.iter().any(|locked| overlap(locked, &path)) {
                let name = &self.locals[path.0].name;
                let message = format!("« {name} » change pendant ce parcours, elle ne se lit pas");
                let help = "lisez-la avant le parcours, ou parcourez ses rangs : 0 until x.length";
                self.fail(value.place, message, help);
            }
            for index in indices(value) {
                self.expression(index);
            }
            return;
        }
        let operands = value.operands();
        for (rank, operand) in operands.iter().enumerate() {
            self.follow(&operands[..rank], operand);
            self.expression(operand);
        }
        let Some(changed) = self.receiver(value) else {
            return;
        };
        for operand in &operands[1..] {
            if self
                .held(operand)
                .iter()
                .any(|held| overlap(held, &changed))
            {
                let name = &self.locals[changed.0].name;
                let message = format!("« {name} » est lue et changée par la même opération");
                let help = "gardez d'abord cette valeur sous un autre nom : copy is …";
                self.fail(operand.place, message, help);
            }
        }
    }

    /// Refuse un calcul qui change ce que les précédents lisent encore.
    fn follow(&mut self, previous: &[&Expression], next: &Expression) {
        let mut changed = Vec::new();
        self.collect_changed(next, &mut changed);
        if changed.is_empty() {
            return;
        }
        for value in previous {
            for held in self.held(value) {
                let Some((path, place)) = changed.iter().find(|(path, _)| overlap(path, &held))
                else {
                    continue;
                };
                let name = &self.locals[path.0].name;
                let message = format!("« {name} » change alors que ce calcul la lit encore");
                let help = "séparez la lecture et le changement en deux lignes";
                self.fail(*place, message, help);
                return;
            }
        }
    }

    fn fail(&mut self, place: Place, message: String, help: &str) {
        let error = place.error(Code::Conflict, message).with_help(help);
        if !self.errors.contains(&error) {
            self.errors.push(error);
        }
    }

    /// Endroit que cette opération change, si elle en change un.
    fn receiver(&self, value: &Expression) -> Option<Path> {
        let operands = match &value.kind {
            Kind::Call(rule, operands) if self.changes[*rule] => operands,
            Kind::Primitive(primitive, operands) if primitive.changes_receiver() => operands,
            _ => return None,
        };
        operands.first()?.path()
    }

    /// Endroits lus sur place, et encore lus une fois ce calcul fait.
    fn held(&self, value: &Expression) -> Vec<Path> {
        match &value.kind {
            Kind::Choose(parts) => {
                let (left, right) = (self.held(&parts[1]), self.held(&parts[2]));
                [left, right].concat()
            }
            // Une action garde un accès à chaque variable qu'elle emploie.
            Kind::Lambda(_, body) => {
                let mut paths = Vec::new();
                collect_paths(body, &mut paths);
                paths
            }
            _ => {
                let is_scalar = self.types.is_scalar(value.ty);
                let path = value.path().filter(|_| !is_scalar);
                let indices = path.is_some().then(|| indices(value));
                let indices = indices.into_iter().flatten();
                let indices = indices.flat_map(|index| self.held(index));
                path.clone().into_iter().chain(indices).collect()
            }
        }
    }

    fn is_changed(&self, path: &Path, statements: &[Statement]) -> bool {
        let mut changed = Vec::new();
        for statement in statements {
            self.collect_changed_in(statement, &mut changed);
        }
        changed.iter().any(|(changed, _)| overlap(changed, path))
    }

    fn collect_changed(&self, value: &Expression, changed: &mut Vec<(Path, Place)>) {
        if let Some(path) = self.receiver(value) {
            changed.push((path, value.place));
        }
        for operand in value.operands() {
            self.collect_changed(operand, changed);
        }
    }

    fn collect_changed_in(&self, statement: &Statement, changed: &mut Vec<(Path, Place)>) {
        let block = |statements: &[Statement], changed: &mut Vec<(Path, Place)>| {
            for statement in statements {
                self.collect_changed_in(statement, changed);
            }
        };
        match statement {
            Statement::Change { target, value } => {
                changed.extend(target.path().map(|path| (path, target.place)));
                self.collect_changed(target, changed);
                self.collect_changed(value, changed);
            }
            Statement::Declare { value, .. }
            | Statement::Evaluate(value)
            | Statement::Give { value: Some(value) } => self.collect_changed(value, changed),
            Statement::Give { value: None } | Statement::Stop | Statement::Skip => {}
            Statement::When {
                branches,
                otherwise,
            } => {
                for (condition, body) in branches {
                    self.collect_changed(condition, changed);
                    block(body, changed);
                }
                block(otherwise, changed);
            }
            Statement::While {
                condition, body, ..
            } => {
                self.collect_changed(condition, changed);
                block(body, changed);
            }
            Statement::Each(each) => {
                if each.is_state {
                    let path = each.source.path();
                    changed.extend(path.map(|path| (path, each.source.place)));
                }
                self.collect_changed(&each.source, changed);
                block(&each.body, changed);
            }
            Statement::Inspect(inspect) => {
                self.collect_changed(&inspect.subject, changed);
                for case in &inspect.cases {
                    block(&case.body, changed);
                }
                block(inspect.otherwise.as_deref().unwrap_or_default(), changed);
            }
        }
    }
}

/// Indices écrits dans un endroit, dans l'ordre où ils se calculent.
fn indices(place: &Expression) -> Vec<&Expression> {
    match &place.kind {
        Kind::Field(base, _) => indices(base),
        Kind::Index(base, index) => {
            let mut all = indices(base);
            all.push(index);
            all
        }
        _ => Vec::new(),
    }
}

fn collect_paths(value: &Expression, paths: &mut Vec<Path>) {
    paths.extend(value.path());
    for operand in value.operands() {
        collect_paths(operand, paths);
    }
}
