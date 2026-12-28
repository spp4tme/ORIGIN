//! Passage d'un programme moderne à la machine virtuelle NVC.
//!
//! Cette machine a des entiers, des booléens, des textes et des tableaux de taille fixe. Un
//! programme moderne qui s'en contente devient l'arbre d'un programme historique : il suit
//! alors les mêmes contrôles, puis donne le même bytecode que s'il avait été écrit ainsi. Le
//! reste est refusé, avec l'endroit qui en est la cause.

use std::collections::BTreeSet;
use std::rc::Rc;

use nova_vm::format::MAX_TEXT_BYTES;

use super::library::Primitive;
use super::syntax::{Operator, Place};
use super::typed::{
    Each, Expression, Inspect, Kind, Measure, Pattern, Program, Role, Rule, Statement,
};
use super::types::{self, Ty};
use crate::ast::{self, Access, Binary, Content, Guarded, Located, Name, Operation, Simple};
use crate::diagnostic::{Code, Diagnostic, Position};
use crate::{calls, checker};

/// Une construction que la machine virtuelle n'a pas.
struct Refused(Box<Diagnostic>);

type Port<T> = Result<T, Refused>;

fn refuse<T>(place: Place, what: &str) -> Port<T> {
    let message = format!("la machine virtuelle n'a pas {what}");
    let error = place.error(Code::Unavailable, message);
    let help = "exécutez ce programme avec « nova run », qui accepte toute l'édition moderne";
    Err(Refused(Box::new(error.with_help(help))))
}

/// Le même programme pour la machine virtuelle, ou ce qui l'empêche dans chaque règle.
pub fn port(program: &Program) -> Result<ast::Program, Vec<Diagnostic>> {
    let mut errors = Vec::new();
    let mut texts = Vec::new();
    let mut functions = Vec::new();
    // Les fonctions se rangent par fichier. À l'intérieur, l'ordre du source est gardé.
    // Celles de la bibliothèque sont refusées là où elles sont employées.
    let is_own = |rank: &usize| !program.is_library(program.rules[*rank].place);
    let mut order: Vec<usize> = (0..program.rules.len()).filter(is_own).collect();
    order.sort_by_key(|&rank| program.rules[rank].place.position.file);
    for rank in order {
        let mut writer = Writer::new(program, &program.rules[rank], &mut texts);
        match writer.function(rank) {
            Ok(function) => functions.push(function),
            Err(Refused(error)) => errors.push(*error),
        }
    }
    let mut writer = Writer::new(program, &program.script, &mut texts);
    let statements = writer.block(&program.script.body);
    let statements = statements.unwrap_or_else(|Refused(error)| {
        errors.push(*error);
        Vec::new()
    });
    if !errors.is_empty() {
        errors.sort_by_key(|error| {
            let Position { file, line, column } = error.position;
            (file, line, column)
        });
        return Err(errors);
    }
    let mut ported = assemble(program, functions, statements, &texts);
    checker::check(&mut ported).map_err(limited)?;
    calls::check(&mut ported).map_err(limited)?;
    Ok(ported)
}

/// Limite de la machine virtuelle, signalée par les contrôles de l'édition historique.
fn limited(error: Diagnostic) -> Vec<Diagnostic> {
    let message = format!("trop pour la machine virtuelle : {}", error.message);
    let error = Diagnostic::new(Code::Unavailable, error.position, error.width, message);
    vec![error]
}

fn assemble(
    program: &Program,
    functions: Vec<ast::Function>,
    statements: Vec<ast::Statement>,
    texts: &[Rc<str>],
) -> ast::Program {
    let file_of = |function: &ast::Function| usize::from(function.name.position.file);
    let count = 1 + functions.last().map_or(0, file_of);
    let path = |rank: usize| program.files[rank].clone();
    let holds = |rank: &usize| functions.iter().any(|one| file_of(one) == *rank);
    let paths = (1..count).filter(holds).map(path);
    let sorted = texts.iter().map(|text| text.to_string()).chain(paths);
    let sorted: BTreeSet<String> = sorted.collect();
    let sorted: Vec<String> = sorted.into_iter().collect();
    let rank_of = |text: &Rc<str>| {
        let rank = sorted.binary_search_by(|one| (**one).cmp(text));
        rank.unwrap_or_default() as u16
    };
    let ranks: Vec<u16> = texts.iter().map(rank_of).collect();
    let imports: Vec<Name> = (0..count).map(module).collect();
    let files = (0..count).map(|rank| ast::Module {
        path: if rank == 0 { String::new() } else { path(rank) },
        imports: imports.clone(),
        texts: ranks.clone(),
    });
    ast::Program {
        files: files.collect(),
        functions,
        start: (!statements.is_empty()).then_some(Position::START),
        statements,
        variables: 0,
        texts: sorted,
        arrays: Vec::new(),
        places: 0,
    }
}

/// Nom d'un fichier, le même partout. Aucun nom d'un source ne contient `#`.
fn module(rank: usize) -> Name {
    Name {
        text: format!("#{rank}"),
        position: Position::START,
        number: rank as u16,
    }
}

/// Ce que devient une variable moderne.
#[derive(Clone)]
enum Storage {
    Variable(String),
    /// Élément qu'un parcours change sur place : un tableau, puis la variable de son rang.
    Cell(String, String),
}

struct Writer<'p, 't> {
    program: &'p Program,
    rule: &'p Rule,
    texts: &'t mut Vec<Rc<str>>,
    /// Un par variable de la règle.
    locals: Vec<Storage>,
    /// Variables ajoutées par la traduction.
    added: usize,
}

impl<'p, 't> Writer<'p, 't> {
    fn new(program: &'p Program, rule: &'p Rule, texts: &'t mut Vec<Rc<str>>) -> Self {
        let locals = rule.locals.iter().enumerate();
        let locals =
            locals.map(|(rank, local)| Storage::Variable(format!("{}#{rank}", local.name)));
        Writer {
            program,
            rule,
            texts,
            locals: locals.collect(),
            added: 0,
        }
    }

    fn function(&mut self, rank: usize) -> Port<ast::Function> {
        let rule = self.rule;
        if rule.is_recursive {
            return refuse(rule.place, "de règle qui s'appelle elle-même");
        }
        if rule.is_state {
            return refuse(rule.place, "de valeur reçue avec state");
        }
        let mut parameters = Vec::new();
        for (rank, local) in rule.locals[..rule.parameters].iter().enumerate() {
            parameters.push(ast::Parameter {
                name: self.name(rank, rule.place),
                kind: self.kind(local.ty, rule.place)?,
            });
        }
        // Une fonction historique rend toujours une valeur. Celle-ci n'est jamais lue.
        let result = match rule.result {
            Ty::NOTHING => Simple::Integer,
            ty => self.simple(ty, rule.place)?,
        };
        let mut body = self.block(&rule.body)?;
        if !returns(&body) {
            body.push(ast::Statement::Return {
                position: rule.place.position,
                value: self.default(result, rule.place),
            });
        }
        Ok(ast::Function {
            name: self.rule_name(rank, rule.place),
            parameters,
            result,
            body,
            end: rule.place.position,
            variables: 0,
            need: ast::Need::default(),
        })
    }

    // --- Noms et types ---

    /// Deux règles du même fichier peuvent avoir le même nom et des receveurs différents.
    fn rule_name(&self, rank: usize, place: Place) -> Name {
        let rule = &self.program.rules[rank];
        let file = rule.place.position.file;
        let is_same = |one: &&Rule| one.name == rule.name && one.place.position.file == file;
        let text = match self.program.rules.iter().filter(is_same).count() {
            1 => rule.name.to_string(),
            _ => format!("{}#{rank}", rule.name),
        };
        named(text, place)
    }

    fn name(&self, local: usize, place: Place) -> Name {
        let text = match &self.locals[local] {
            Storage::Variable(name) | Storage::Cell(name, _) => name.clone(),
        };
        named(text, place)
    }

    /// Nom d'une variable que le source n'a pas.
    fn add(&mut self) -> String {
        self.added += 1;
        format!("#{}", self.added)
    }

    fn simple(&self, ty: Ty, place: Place) -> Port<Simple> {
        match self.kind(ty, place)? {
            ast::Type::Simple(simple) => Ok(simple),
            ast::Type::Array(_) => refuse(place, "de copie d'une liste"),
        }
    }

    fn kind(&self, ty: Ty, place: Place) -> Port<ast::Type> {
        let simple = |ty: Ty| match ty {
            Ty::INT => Some(Simple::Integer),
            Ty::BOOL => Some(Simple::Boolean),
            Ty::TEXT => Some(Simple::Text),
            _ => None,
        };
        let known = match self.program.types.kind(ty) {
            types::Kind::List(one) => simple(*one).map(ast::Type::Array),
            _ => simple(ty).map(ast::Type::Simple),
        };
        match known {
            Some(kind) => Ok(kind),
            None => {
                let name = self.program.types.name(ty);
                refuse(place, &format!("le type « {name} »"))
            }
        }
    }

    fn default(&mut self, kind: Simple, place: Place) -> ast::Expression {
        match kind {
            Simple::Text => self.text(&Rc::from(""), place),
            _ => constant(0, kind, place),
        }
    }

    fn text(&mut self, text: &Rc<str>, place: Place) -> ast::Expression {
        let known = self.texts.iter().position(|one| one == text);
        let rank = known.unwrap_or_else(|| {
            self.texts.push(text.clone());
            self.texts.len() - 1
        });
        constant(rank as i64, Simple::Text, place)
    }

    // --- Instructions ---

    fn block(&mut self, statements: &'p [Statement]) -> Port<Vec<ast::Statement>> {
        let mut written = Vec::new();
        for statement in statements {
            self.statement(statement, &mut written)?;
        }
        Ok(written)
    }

    fn statement(&mut self, statement: &'p Statement, out: &mut Vec<ast::Statement>) -> Port<()> {
        match statement {
            Statement::Declare { local, value } => {
                let name = self.name(*local, value.place);
                let role = self.rule.locals[*local].role;
                let is_state = matches!(role, Role::Owned { is_state: true });
                self.declare(name, is_state, value, out)?;
            }
            Statement::Change { target, value } => self.change(target, value, out)?,
            Statement::Evaluate(value) => self.evaluate(value, out)?,
            Statement::Give { value: Some(value) } => {
                let position = value.place.position;
                self.choose(value, out, &mut |value| ast::Statement::Return {
                    position,
                    value,
                })?;
            }
            Statement::Give { value: None } => out.push(ast::Statement::Return {
                position: self.rule.place.position,
                value: constant(0, Simple::Integer, self.rule.place),
            }),
            Statement::When {
                branches,
                otherwise,
            } => {
                let mut guarded = Vec::new();
                for (condition, body) in branches {
                    guarded.push(Guarded {
                        position: condition.place.position,
                        condition: self.value(condition)?,
                        body: self.block(body)?,
                    });
                }
                let otherwise = self.block(otherwise)?;
                out.push(ast::Statement::If {
                    branches: guarded,
                    otherwise: (!otherwise.is_empty()).then_some(otherwise),
                });
            }
            Statement::While {
                condition,
                body,
                place,
            } => {
                let condition = self.value(condition)?;
                let body = self.block(body)?;
                out.push(repeat(*place, condition, body));
            }
            Statement::Each(each) => self.each(each, out)?,
            Statement::Inspect(inspect) => self.inspect(inspect, out)?,
            Statement::Stop => out.push(ast::Statement::Break),
            Statement::Skip => out.push(ast::Statement::Continue),
        }
        Ok(())
    }

    fn declare(
        &mut self,
        name: Name,
        is_state: bool,
        value: &'p Expression,
        out: &mut Vec<ast::Statement>,
    ) -> Port<()> {
        if let Some(content) = self.content(value)? {
            let value = ast::Expression::Array {
                position: value.place.position,
                content,
                number: 0,
            };
            out.push(declaration(name, is_state, value));
            return Ok(());
        }
        let kind = self.simple(value.ty, value.place)?;
        if !matches!(value.kind, Kind::Choose(_)) {
            let value = self.value(value)?;
            out.push(declaration(name, is_state, value));
            return Ok(());
        }
        // Déclarée d'abord, puis remplie par l'une des deux branches.
        let start = self.default(kind, value.place);
        out.push(declaration(name.clone(), true, start));
        self.choose(value, out, &mut |value| ast::Statement::Assign {
            name: name.clone(),
            value,
        })
    }

    /// Contenu d'un tableau dont la taille est écrite. Rien si ce n'est pas une liste nouvelle.
    fn content(&mut self, value: &'p Expression) -> Port<Option<Content>> {
        let is_list = matches!(self.program.types.kind(value.ty), types::Kind::List(_));
        Ok(match &value.kind {
            Kind::List(values) => {
                self.kind(value.ty, value.place)?;
                let mut cells = Vec::with_capacity(values.len());
                for value in values {
                    cells.push(self.located(value)?);
                }
                Some(Content::Each(cells))
            }
            Kind::Empty if is_list => return refuse(value.place, "de liste qui grandit"),
            Kind::Primitive(Primitive::Copies, parts) => match parts[1].kind {
                Kind::Integer(length @ 0..) => Some(Content::Same {
                    value: Box::new(self.located(&parts[0])?),
                    length: length as usize,
                }),
                _ => return refuse(value.place, "de liste dont la longueur est calculée"),
            },
            _ => None,
        })
    }

    /// Une valeur au choix devient deux branches, chacune finie par l'instruction donnée.
    fn choose(
        &mut self,
        value: &'p Expression,
        out: &mut Vec<ast::Statement>,
        finish: &mut dyn FnMut(ast::Expression) -> ast::Statement,
    ) -> Port<()> {
        let Kind::Choose(parts) = &value.kind else {
            out.push(finish(self.value(value)?));
            return Ok(());
        };
        let [condition, first, second] = &**parts;
        let position = condition.place.position;
        let condition = self.value(condition)?;
        let (mut body, mut otherwise) = (Vec::new(), Vec::new());
        self.choose(first, &mut body, finish)?;
        self.choose(second, &mut otherwise, finish)?;
        out.push(ast::Statement::If {
            branches: vec![Guarded {
                position,
                condition,
                body,
            }],
            otherwise: Some(otherwise),
        });
        Ok(())
    }

    fn change(
        &mut self,
        target: &'p Expression,
        value: &'p Expression,
        out: &mut Vec<ast::Statement>,
    ) -> Port<()> {
        let place = target.place;
        self.simple(value.ty, value.place)?;
        let (array, index) = match &target.kind {
            Kind::Local(local) => match self.locals[*local].clone() {
                Storage::Cell(array, rank) => {
                    let index = ast::Expression::Variable(named(rank, place));
                    (named(array, place), at(place, index))
                }
                Storage::Variable(name) => {
                    let name = named(name, place);
                    return self.choose(value, out, &mut |value| ast::Statement::Assign {
                        name: name.clone(),
                        value,
                    });
                }
            },
            Kind::Index(base, index) => match base.kind {
                Kind::Local(local) => (self.name(local, place), at(place, self.value(index)?)),
                _ => return refuse(place, "de liste dans une autre valeur"),
            },
            _ => return refuse(place, "de champ"),
        };
        // L'indice se calcule avant la valeur, dont les branches le recopient donc.
        let is_choice = matches!(value.kind, Kind::Choose(_));
        if is_choice && !matches!(index.value, ast::Expression::Variable(_)) {
            return refuse(value.place, "de valeur au choix dans une case calculée");
        }
        self.choose(value, out, &mut |value| ast::Statement::Store {
            name: array.clone(),
            index: index.clone(),
            value,
        })
    }

    /// Calcul fait pour son effet.
    fn evaluate(&mut self, value: &'p Expression, out: &mut Vec<ast::Statement>) -> Port<()> {
        let position = value.place.position;
        match &value.kind {
            Kind::Primitive(Primitive::Show, shown) => {
                let kind = self.simple(shown[0].ty, value.place)?;
                self.choose(&shown[0], out, &mut |value| ast::Statement::Print {
                    position,
                    value,
                    kind,
                })
            }
            Kind::Primitive(Primitive::Ignore, ignored) => self.keep(&ignored[0], out),
            _ => self.keep(value, out),
        }
    }

    /// Un appel historique ne peut pas être une instruction : son résultat prend une variable.
    fn keep(&mut self, value: &'p Expression, out: &mut Vec<ast::Statement>) -> Port<()> {
        let name = named(self.add(), value.place);
        let value = self.value(value)?;
        out.push(declaration(name, false, value));
        Ok(())
    }

    fn each(&mut self, each: &'p Each, out: &mut Vec<ast::Statement>) -> Port<()> {
        match &each.source.kind {
            Kind::Range(first, last, is_inclusive) => {
                self.each_integer(each, (first, last, *is_inclusive), out)
            }
            _ => self.each_cell(each, out),
        }
    }

    /// L'entier suivant est prêt avant le corps : `skip` n'a rien à refaire, et le dernier n'est
    /// jamais dépassé.
    fn each_integer(
        &mut self,
        each: &'p Each,
        (first, last, is_inclusive): (&'p Expression, &'p Expression, bool),
        out: &mut Vec<ast::Statement>,
    ) -> Port<()> {
        let place = each.place;
        let zero = || constant(0, Simple::Integer, place);
        let (current, end) = (self.add(), self.add());
        let first = self.value(first)?;
        out.push(declaration(named(current.clone(), place), true, first));
        let last = self.value(last)?;
        out.push(declaration(named(end.clone(), place), false, last));
        let compare = |operator| {
            let (left, right) = (variable(&current, place), variable(&end, place));
            calculate(place, left, operator, right)
        };
        let mut body = Vec::new();
        if let Some(local) = each.locals[0] {
            let value = variable(&current, place);
            body.push(declaration(self.name(local, place), false, value));
        }
        if let Some(local) = each.locals[1] {
            let rank = self.add();
            out.push(declaration(named(rank.clone(), place), true, zero()));
            let value = variable(&rank, place);
            body.push(declaration(self.name(local, place), false, value));
            body.push(advance(&rank, place));
        }
        let condition = if is_inclusive {
            let more = self.add();
            let is_within = compare(Operator::AtMost);
            out.push(declaration(named(more.clone(), place), true, is_within));
            body.push(ast::Statement::If {
                branches: vec![Guarded {
                    position: place.position,
                    condition: compare(Operator::Less),
                    body: vec![advance(&current, place)],
                }],
                otherwise: Some(vec![ast::Statement::Assign {
                    name: named(more.clone(), place),
                    value: constant(0, Simple::Boolean, place),
                }]),
            });
            variable(&more, place)
        } else {
            body.push(advance(&current, place));
            compare(Operator::Less)
        };
        body.extend(self.block(&each.body)?);
        out.push(repeat(place, condition, body));
        Ok(())
    }

    fn each_cell(&mut self, each: &'p Each, out: &mut Vec<ast::Statement>) -> Port<()> {
        let (place, source) = (each.place, &each.source);
        self.kind(source.ty, source.place)?;
        if each.is_snapshot {
            return refuse(source.place, "de copie d'une liste");
        }
        let array = match source.kind {
            Kind::Local(local) => self.name(local, place).text,
            Kind::List(_) => {
                let name = self.add();
                self.declare(named(name.clone(), place), false, source, out)?;
                name
            }
            _ => return refuse(source.place, "de liste sans variable"),
        };
        let (rank, current) = (self.add(), self.add());
        let zero = constant(0, Simple::Integer, place);
        out.push(declaration(named(rank.clone(), place), true, zero));
        let value = variable(&rank, place);
        let mut body = vec![
            declaration(named(current.clone(), place), false, value),
            advance(&rank, place),
        ];
        if let Some(local) = each.locals[0] {
            if each.is_state {
                self.locals[local] = Storage::Cell(array.clone(), current.clone());
            } else {
                let value = cell(&array, variable(&current, place), place);
                body.push(declaration(self.name(local, place), false, value));
            }
        }
        if let Some(local) = each.locals[1] {
            let value = variable(&current, place);
            body.push(declaration(self.name(local, place), false, value));
        }
        body.extend(self.block(&each.body)?);
        let length = ast::Expression::Access {
            base: Box::new(variable(&array, place)),
            accesses: vec![Access::Measure {
                measure: ast::Measure::Length,
                position: place.position,
            }],
        };
        let condition = calculate(place, variable(&rank, place), Operator::Less, length);
        out.push(repeat(place, condition, body));
        Ok(())
    }

    fn inspect(&mut self, inspect: &'p Inspect, out: &mut Vec<ast::Statement>) -> Port<()> {
        let place = inspect.subject.place;
        self.simple(inspect.subject.ty, place)?;
        let subject = self.add();
        let value = self.value(&inspect.subject)?;
        out.push(declaration(named(subject.clone(), place), false, value));
        let is = |operator, bound| calculate(place, variable(&subject, place), operator, bound);
        let mut branches = Vec::new();
        for case in &inspect.cases {
            let Pattern::Values(values) = &case.pattern else {
                return refuse(place, "de choix à plusieurs cas");
            };
            let mut tests = Vec::new();
            for (first, last) in values {
                let is_single = match (&first.kind, &last.kind) {
                    (Kind::Integer(first), Kind::Integer(last)) => first == last,
                    _ => true,
                };
                tests.push(if is_single {
                    is(Operator::Equal, self.value(first)?)
                } else {
                    let after = is(Operator::AtLeast, self.value(first)?);
                    let before = is(Operator::AtMost, self.value(last)?);
                    calculate(place, after, Operator::And, before)
                });
            }
            let tests = tests.into_iter();
            let condition = tests.reduce(|left, right| calculate(place, left, Operator::Or, right));
            branches.push(Guarded {
                position: place.position,
                condition: condition.unwrap_or_else(|| constant(0, Simple::Boolean, place)),
                body: self.block(&case.body)?,
            });
        }
        // Sans `else`, les cas suffisent : le dernier n'a pas besoin de sa condition.
        let otherwise = match &inspect.otherwise {
            Some(body) => self.block(body)?,
            None => branches.pop().map_or_else(Vec::new, |last| last.body),
        };
        if branches.is_empty() {
            out.extend(otherwise);
        } else {
            out.push(ast::Statement::If {
                branches,
                otherwise: (!otherwise.is_empty()).then_some(otherwise),
            });
        }
        Ok(())
    }

    // --- Calculs ---

    fn located(&mut self, value: &'p Expression) -> Port<Located> {
        Ok(at(value.place, self.value(value)?))
    }

    fn value(&mut self, value: &'p Expression) -> Port<ast::Expression> {
        let place = value.place;
        let position = place.position;
        Ok(match &value.kind {
            Kind::Integer(_) | Kind::Real(_) | Kind::Negate(_) if value.ty != Ty::INT => {
                let name = self.program.types.name(value.ty);
                return refuse(place, &format!("le type « {name} »"));
            }
            Kind::Integer(number) => constant(*number, Simple::Integer, place),
            Kind::Boolean(is_true) => constant(i64::from(*is_true), Simple::Boolean, place),
            Kind::Text(text) if text.len() > MAX_TEXT_BYTES => {
                return refuse(
                    place,
                    &format!("de texte de plus de {MAX_TEXT_BYTES} octets"),
                );
            }
            Kind::Text(text) if !text.chars().all(nova_vm::is_allowed_in_text) => {
                return refuse(place, "de texte avec un signe de commande");
            }
            Kind::Text(text) => self.text(text, place),
            Kind::Local(local) => match &self.locals[*local] {
                Storage::Variable(name) => variable(name, place),
                Storage::Cell(array, rank) => cell(array, variable(rank, place), place),
            },
            Kind::Index(base, index) => {
                self.kind(base.ty, base.place)?;
                let Kind::Local(local) = base.kind else {
                    return refuse(place, "de liste sans variable");
                };
                // Une case absente est signalée au crochet, comme par l'interpréteur.
                let index = at(place, self.value(index)?);
                ast::Expression::Access {
                    base: Box::new(ast::Expression::Variable(self.name(local, base.place))),
                    accesses: vec![Access::Cell {
                        bracket: position,
                        index,
                    }],
                }
            }
            Kind::Measure(measure, base) => {
                self.kind(base.ty, base.place)?;
                let measure = match measure {
                    Measure::Length => ast::Measure::Length,
                    Measure::Bytes => ast::Measure::Bytes,
                    Measure::Characters => ast::Measure::Characters,
                };
                ast::Expression::Access {
                    base: Box::new(self.value(base)?),
                    accesses: vec![Access::Measure { measure, position }],
                }
            }
            Kind::Negate(operand) => ast::Expression::Signed {
                sign: ast::Sign::Minus,
                position,
                operand: Box::new(self.value(operand)?),
            },
            Kind::Not(operand) => ast::Expression::Signed {
                sign: ast::Sign::Not,
                position,
                operand: Box::new(self.value(operand)?),
            },
            Kind::Calculate(operator, left, right) => {
                let kind = self.simple(left.ty, left.place)?;
                let is_equality = matches!(operator, Operator::Equal | Operator::Different);
                if kind == Simple::Text && !is_equality {
                    return refuse(place, "ce calcul sur les textes");
                }
                let left = self.value(left)?;
                calculate(place, left, *operator, self.value(right)?)
            }
            Kind::Call(rule, _) if self.program.is_library(self.program.rules[*rule].place) => {
                let name = &self.program.rules[*rule].name;
                return refuse(place, &format!("l'opération « {name} »"));
            }
            Kind::Call(rule, arguments) => {
                let mut given = Vec::with_capacity(arguments.len());
                for argument in arguments {
                    given.push(self.located(argument)?);
                }
                let file = self.program.rules[*rule].place.position.file;
                let is_here = file == self.rule.place.position.file;
                ast::Expression::Call {
                    module: (!is_here).then(|| Box::new(module(usize::from(file)))),
                    function: self.rule_name(*rule, place),
                    arguments: given,
                }
            }
            Kind::Choose(_) => return refuse(place, "de valeur au choix dans un calcul"),
            Kind::List(_) | Kind::Empty => return refuse(place, "de liste sans variable"),
            Kind::Join(_) => return refuse(place, "de texte assemblé"),
            Kind::Primitive(primitive, _) => {
                return refuse(place, &format!("l'opération « {} »", primitive.name()));
            }
            Kind::Try(_) | Kind::Variant(..) => return refuse(place, "de choix à plusieurs cas"),
            Kind::Field(..) | Kind::Record(_) | Kind::With(..) => {
                return refuse(place, "de forme à champs");
            }
            _ => return refuse(place, "cette construction"),
        })
    }
}

fn named(text: String, place: Place) -> Name {
    Name {
        text,
        position: place.position,
        number: 0,
    }
}

fn variable(name: &str, place: Place) -> ast::Expression {
    ast::Expression::Variable(named(name.to_string(), place))
}

fn constant(value: i64, kind: Simple, place: Place) -> ast::Expression {
    ast::Expression::Constant {
        value,
        kind,
        position: place.position,
    }
}

fn at(place: Place, value: ast::Expression) -> Located {
    Located {
        position: place.position,
        width: place.width,
        value,
    }
}

fn declaration(name: Name, mutable: bool, value: ast::Expression) -> ast::Statement {
    ast::Statement::Let {
        name,
        mutable,
        value,
    }
}

/// Ajoute 1 à une variable de la traduction.
fn advance(name: &str, place: Place) -> ast::Statement {
    let one = constant(1, Simple::Integer, place);
    ast::Statement::Assign {
        name: named(name.to_string(), place),
        value: calculate(place, variable(name, place), Operator::Add, one),
    }
}

fn repeat(place: Place, condition: ast::Expression, body: Vec<ast::Statement>) -> ast::Statement {
    ast::Statement::While(Guarded {
        position: place.position,
        condition,
        body,
    })
}

fn cell(array: &str, index: ast::Expression, place: Place) -> ast::Expression {
    ast::Expression::Access {
        base: Box::new(variable(array, place)),
        accesses: vec![Access::Cell {
            bracket: place.position,
            index: at(place, index),
        }],
    }
}

/// Une suite d'opérations de même priorité reste une liste, comme dans l'arbre historique.
fn calculate(
    place: Place,
    left: ast::Expression,
    operator: Operator,
    right: ast::Expression,
) -> ast::Expression {
    use nova_vm::Operator as Machine;
    let (level, operator) = match operator {
        Operator::Or => (0, Binary::Or),
        Operator::And => (1, Binary::And),
        Operator::Equal => (2, Binary::Calculate(Machine::Equal)),
        Operator::Different => (2, Binary::Calculate(Machine::NotEqual)),
        Operator::Less => (2, Binary::Calculate(Machine::Less)),
        Operator::AtMost => (2, Binary::Calculate(Machine::LessOrEqual)),
        Operator::More => (2, Binary::Calculate(Machine::Greater)),
        Operator::AtLeast => (2, Binary::Calculate(Machine::GreaterOrEqual)),
        Operator::Add => (3, Binary::Calculate(Machine::Add)),
        Operator::Subtract => (3, Binary::Calculate(Machine::Subtract)),
        Operator::Multiply => (4, Binary::Calculate(Machine::Multiply)),
        Operator::Divide => (4, Binary::Calculate(Machine::Divide)),
        Operator::Remainder => (4, Binary::Calculate(Machine::Remainder)),
    };
    let operation = Operation {
        operator,
        position: place.position,
        operand: right,
    };
    let is_same_level = |known: Binary| match level {
        0 => known == Binary::Or,
        1 => known == Binary::And,
        3 => matches!(known, Binary::Calculate(Machine::Add | Machine::Subtract)),
        4 => matches!(
            known,
            Binary::Calculate(Machine::Multiply | Machine::Divide | Machine::Remainder)
        ),
        _ => false,
    };
    match left {
        ast::Expression::Chain { first, mut rest } if is_same_level(rest[0].operator) => {
            rest.push(operation);
            ast::Expression::Chain { first, rest }
        }
        left => ast::Expression::Chain {
            first: Box::new(left),
            rest: vec![operation],
        },
    }
}

/// Vrai si ces instructions finissent toujours par rendre une valeur.
fn returns(body: &[ast::Statement]) -> bool {
    match body.last() {
        Some(ast::Statement::Return { .. }) => true,
        Some(ast::Statement::If {
            branches,
            otherwise: Some(otherwise),
        }) => returns(otherwise) && branches.iter().all(|one| returns(&one.body)),
        _ => false,
    }
}
