//! Interpréteur de référence de l'édition moderne. Il suit le programme contrôlé pas à pas,
//! sans aucune des simplifications des autres moteurs.

use std::cmp::Ordering;
use std::io::{self, Read};
use std::mem;
use std::rc::Rc;

use super::library::Primitive;
use super::runtime::{self as rt, Fault, Lines, MAX_CALLS, MAX_LENGTH, Row};
use super::services::{Event, Rows, Services};
use super::syntax::{Operator, Place};
use super::typed::{Each, Expression, Inspect, Kind, Measure, Pattern, Program, Rule, Statement};
use super::types::{self, Ty};
use super::value::{Action, Stream, Value, compare};
use crate::diagnostic::{Code, Diagnostic};

/// Services du système, fournis par qui lance le programme.
pub trait System {
    /// Lit la suite de l'entrée. Renvoie 0 à la fin.
    fn read_input(&mut self, buffer: &mut [u8]) -> io::Result<usize>;
    /// Écrit tout, puis vide les tampons.
    fn write_output(&mut self, bytes: &[u8]) -> io::Result<()>;
    fn write_error(&mut self, bytes: &[u8]) -> io::Result<()>;
    /// Temps écoulé depuis un instant quelconque, qui ne recule jamais.
    fn nanoseconds(&mut self) -> i64;
    /// Fichiers, dossiers et connexions.
    fn services(&mut self) -> &mut dyn Services;
    /// Vrai si quelqu'un lit la sortie à mesure : rien n'y attend alors.
    fn is_interactive(&mut self) -> bool {
        false
    }
}

/// Façon dont un programme finit.
#[derive(Debug)]
pub enum Ending {
    /// Avec ce code de retour, 0 s'il n'en choisit pas.
    Done(u8),
    /// Erreur pendant l'exécution. Ce qui était déjà affiché le reste.
    Stopped(Diagnostic),
    /// La sortie n'accepte plus rien.
    Output(io::Error),
}

/// Ce que choisit la personne qui lance un programme.
#[derive(Clone, Debug, Default)]
pub struct Settings {
    /// Tours de boucle et appels permis. Sans budget, rien ne les compte.
    pub budget: Option<u64>,
    /// Valeurs que rend `program.arguments`.
    pub arguments: Vec<String>,
}

/// Exécute les instructions du fichier principal.
pub fn interpret(program: &Program, system: &mut impl System, settings: &Settings) -> Ending {
    let mut machine = Machine::new(program, system, settings);
    let base = machine.stack.len();
    let result = machine.run(&program.script, base);
    machine.end(result)
}

/// Octets gardés avant d'être écrits d'un coup.
const OUTPUT_BYTES: usize = 1 << 16;
/// Règles en cours à la fois, même si aucune ne s'appelle elle-même.
const MAX_FRAMES: usize = 4 * MAX_CALLS;
/// Octets d'une ligne lue par `console.lines`.
const MAX_LINE: usize = 1 << 20;

pub(super) struct Machine<'p, S> {
    program: &'p Program,
    system: &'p mut S,
    /// Variables des règles en cours, à la suite.
    pub stack: Vec<Value<'p>>,
    /// Rang de la première variable de la règle en cours.
    base: usize,
    frames: usize,
    /// Parmi elles, celles qui peuvent s'appeler elles-mêmes.
    calls: usize,
    settings: &'p Settings,
    /// Étapes encore permises.
    left: u64,
    output: Vec<u8>,
    lines: Lines,
    /// Lignes déjà lues, pour situer une ligne incorrecte.
    line: u64,
    /// Constantes composées déjà calculées.
    constants: Vec<Option<Value<'p>>>,
    /// Fichiers parcourus. Une place se vide à la fin de son parcours.
    pub readers: Vec<Option<Rows>>,
    /// Dernier événement du réseau.
    pub event: Event,
    is_interactive: bool,
    /// Vrai si le programme a employé le réseau : ses envois doivent finir avant lui.
    pub is_connected: bool,
}

/// Ce qui interrompt un calcul.
#[derive(Debug)]
pub(super) enum Unwind<'p> {
    Fault(Box<(Fault, Place)>),
    /// Échec que `try` rend à l'appelant.
    Give(Value<'p>),
    Exit(u8),
    Output(io::Error),
}

pub(super) type Run<'p, T> = Result<T, Unwind<'p>>;

/// Suite d'une instruction.
enum Flow<'p> {
    Next,
    Stop,
    Skip,
    Give(Value<'p>),
}

pub(super) fn fail<'p>(fault: Fault, place: Place) -> Unwind<'p> {
    Unwind::Fault(Box::new((fault, place)))
}

/// Ligne d'un flux de `row`.
fn received<'p>(row: Row<'_>) -> Value<'p> {
    match row {
        Row::Line(content) => Value::data(0, vec![Value::text(content)]),
        Row::Broken(reason) => Value::data(1, vec![Value::text(reason)]),
        Row::Unreadable(reason) => Value::data(2, vec![Value::text(&reason)]),
    }
}

/// Lecture de l'entrée. Ce qui attend d'être affiché l'est avant : une question précède sa
/// réponse.
struct Input<'a, S> {
    system: &'a mut S,
    output: &'a mut Vec<u8>,
}

impl<S: System> Read for Input<'_, S> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if !self.output.is_empty() {
            self.system.write_output(self.output)?;
            self.output.clear();
        }
        self.system.read_input(buffer)
    }
}

impl<'p, S: System> Machine<'p, S> {
    pub(super) fn new(program: &'p Program, system: &'p mut S, settings: &'p Settings) -> Self {
        let is_interactive = system.is_interactive();
        Machine {
            program,
            system,
            stack: Vec::new(),
            base: 0,
            frames: 0,
            calls: 0,
            settings,
            left: settings.budget.unwrap_or_default(),
            output: Vec::new(),
            lines: Lines::default(),
            line: 0,
            constants: vec![None; program.constants.len()],
            readers: Vec::new(),
            event: Event::Quiet,
            is_interactive,
            is_connected: false,
        }
    }

    /// Affiche ce qui attend, puis dit comment le programme finit.
    pub(super) fn end(mut self, result: Run<'p, Value<'p>>) -> Ending {
        if let Err(error) = self.flush() {
            return Ending::Output(error);
        }
        if self.is_connected {
            self.system.services().finish();
        }
        match result {
            Ok(_) | Err(Unwind::Give(_)) => Ending::Done(0),
            Err(Unwind::Exit(code)) => Ending::Done(code),
            Err(Unwind::Output(error)) => Ending::Output(error),
            Err(Unwind::Fault(fault)) => {
                let (fault, place) = *fault;
                let help = fault.help();
                let error = place.error(Code::Stopped(fault.code), fault.message);
                Ending::Stopped(match help {
                    "" => error,
                    help => error.with_help(help),
                })
            }
        }
    }

    pub(super) fn flush(&mut self) -> io::Result<()> {
        if self.output.is_empty() {
            return Ok(());
        }
        let result = self.system.write_output(&self.output);
        self.output.clear();
        result
    }

    /// Compte un tour de boucle ou un appel.
    fn step(&mut self, place: Place) -> Run<'p, ()> {
        let Some(budget) = self.settings.budget else {
            return Ok(());
        };
        if self.left == 0 {
            let fault = Fault {
                code: "B301",
                message: format!("budget de {budget} étapes épuisé"),
            };
            return Err(fail(fault, place));
        }
        self.left -= 1;
        Ok(())
    }

    /// Exécute une règle dont les valeurs reçues sont déjà sur la pile, à partir de `base`.
    pub(super) fn run(&mut self, rule: &'p Rule, base: usize) -> Run<'p, Value<'p>> {
        self.stack.resize(base + rule.locals.len(), Value::Nothing);
        let caller = mem::replace(&mut self.base, base);
        self.frames += 1;
        self.calls += usize::from(rule.is_recursive);
        let flow = if self.calls > MAX_CALLS || self.frames > MAX_FRAMES {
            Err(fail(rt::too_many_calls(), rule.place))
        } else {
            self.block(&rule.body)
        };
        self.frames -= 1;
        self.calls -= usize::from(rule.is_recursive);
        self.base = caller;
        match flow {
            Ok(Flow::Give(value)) | Err(Unwind::Give(value)) => Ok(value),
            Ok(_) => Ok(Value::Nothing),
            Err(unwind) => Err(unwind),
        }
    }

    // --- Instructions ---

    fn block(&mut self, statements: &'p [Statement]) -> Run<'p, Flow<'p>> {
        for statement in statements {
            match self.statement(statement)? {
                Flow::Next => {}
                flow => return Ok(flow),
            }
        }
        Ok(Flow::Next)
    }

    fn statement(&mut self, statement: &'p Statement) -> Run<'p, Flow<'p>> {
        match statement {
            Statement::Declare { local, value } => {
                let value = self.value(value)?;
                self.set(*local, value);
            }
            Statement::Change { target, value } => self.change(target, value)?,
            Statement::Evaluate(value) => {
                self.value(value)?;
            }
            Statement::Give { value } => {
                return Ok(Flow::Give(match value {
                    Some(value) => self.value(value)?,
                    None => Value::Nothing,
                }));
            }
            Statement::When {
                branches,
                otherwise,
            } => {
                for (condition, body) in branches {
                    if self.value(condition)?.as_bool() {
                        return self.block(body);
                    }
                }
                return self.block(otherwise);
            }
            Statement::While {
                condition,
                body,
                place,
            } => {
                while self.value(condition)?.as_bool() {
                    self.step(*place)?;
                    match self.block(body)? {
                        Flow::Next | Flow::Skip => {}
                        Flow::Stop => break,
                        flow @ Flow::Give(_) => return Ok(flow),
                    }
                }
            }
            Statement::Each(each) => return self.each(each),
            Statement::Inspect(inspect) => return self.inspect(inspect),
            Statement::Stop => return Ok(Flow::Stop),
            Statement::Skip => return Ok(Flow::Skip),
        }
        Ok(Flow::Next)
    }

    fn set(&mut self, local: usize, value: Value<'p>) {
        self.stack[self.base + local] = value;
    }

    fn change(&mut self, target: &'p Expression, value: &'p Expression) -> Run<'p, ()> {
        let indices = self.indices(target)?;
        let value = self.value(value)?;
        // Écrire dans un dictionnaire y ajoute la clé absente.
        if let Kind::Index(base, _) = &target.kind {
            if matches!(self.program.types.kind(base.ty), types::Kind::Map(..)) {
                let mut indices = indices;
                let key = indices.pop().unwrap_or(Value::Nothing);
                if let Value::Map(table) = self.locate(base, &indices)? {
                    Rc::make_mut(table).insert(key, value);
                }
                return Ok(());
            }
        }
        *self.locate(target, &indices)? = value;
        Ok(())
    }

    /// Indices d'un endroit, dans l'ordre où ils sont écrits.
    fn indices(&mut self, target: &'p Expression) -> Run<'p, Vec<Value<'p>>> {
        match &target.kind {
            Kind::Field(base, _) => self.indices(base),
            Kind::Index(base, index) => {
                let mut indices = self.indices(base)?;
                indices.push(self.value(index)?);
                Ok(indices)
            }
            _ => Ok(Vec::new()),
        }
    }

    /// Endroit à changer. Une valeur partagée y est d'abord copiée.
    fn locate(&mut self, target: &'p Expression, indices: &[Value<'p>]) -> Run<'p, &mut Value<'p>> {
        let frame = &mut self.stack[self.base..];
        locate(self.program, frame, target, indices)
    }

    fn each(&mut self, each: &'p Each) -> Run<'p, Flow<'p>> {
        if each.is_state {
            return self.each_state(each);
        }
        let source = self.value(&each.source)?;
        let locals = each.locals;
        let turn = |machine: &mut Self, rank: usize, first, second: Option<Value<'p>>| {
            machine.step(each.place)?;
            if let Some(local) = locals[0] {
                machine.set(local, first);
            }
            if let Some(local) = locals[1] {
                machine.set(local, second.unwrap_or(Value::Int(rank as i64)));
            }
            machine.block(&each.body)
        };
        /// Continue, quitte la boucle ou quitte la règle.
        macro_rules! follow {
            ($flow:expr) => {
                match $flow {
                    Flow::Next | Flow::Skip => {}
                    Flow::Stop => break,
                    flow @ Flow::Give(_) => return Ok(flow),
                }
            };
        }
        match source {
            Value::Range(first, last, is_inclusive) => {
                let mut next = Some(first).filter(|first| *first < last || is_inclusive);
                let mut rank = 0;
                while let Some(value) = next.filter(|value| *value <= last) {
                    follow!(turn(self, rank, Value::Int(value), None)?);
                    next = value
                        .checked_add(1)
                        .filter(|next| *next < last || is_inclusive);
                    rank += 1;
                }
            }
            Value::List(values) => {
                for (rank, value) in values.iter().enumerate() {
                    follow!(turn(self, rank, value.clone(), None)?);
                }
            }
            Value::Queue(values) => {
                for (rank, value) in values.iter().enumerate() {
                    follow!(turn(self, rank, value.clone(), None)?);
                }
            }
            Value::Set(values) => {
                for (rank, (value, ())) in values.iter().enumerate() {
                    follow!(turn(self, rank, value.clone(), None)?);
                }
            }
            Value::Map(pairs) => {
                for (rank, (key, value)) in pairs.iter().enumerate() {
                    follow!(turn(self, rank, key.clone(), Some(value.clone()))?);
                }
            }
            Value::Stream(stream) => {
                let mut rank = 0;
                let flow = loop {
                    let next = match self.next(stream, each.source.place) {
                        Ok(Some(value)) => turn(self, rank, value, None),
                        Ok(None) => break Ok(Flow::Next),
                        Err(unwind) => break Err(unwind),
                    };
                    match next {
                        Ok(Flow::Next | Flow::Skip) => rank += 1,
                        Ok(Flow::Stop) => break Ok(Flow::Next),
                        flow => break flow,
                    }
                };
                // Le fichier parcouru est fermé, quelle que soit la façon d'en sortir.
                if let Stream::File(rank) = stream {
                    self.readers[rank] = None;
                }
                return flow;
            }
            other => unreachable!("{other:?} ne se parcourt pas"),
        }
        Ok(Flow::Next)
    }

    /// Parcours qui change les éléments d'une liste : elle quitte sa variable pendant ce temps.
    fn each_state(&mut self, each: &'p Each) -> Run<'p, Flow<'p>> {
        let indices = self.indices(&each.source)?;
        let place = self.locate(&each.source, &indices)?;
        let Value::List(mut values) = mem::replace(place, Value::Nothing) else {
            unreachable!("seule une liste change sur place");
        };
        let mut result = Flow::Next;
        for rank in 0..values.len() {
            self.step(each.place)?;
            let value = mem::replace(&mut Rc::make_mut(&mut values)[rank], Value::Nothing);
            let local = each.locals[0];
            let mut unnamed = Some(value);
            if let Some(local) = local {
                self.set(local, unnamed.take().unwrap_or(Value::Nothing));
            }
            if let Some(local) = each.locals[1] {
                self.set(local, Value::Int(rank as i64));
            }
            let flow = self.block(&each.body)?;
            let value = match local {
                Some(local) => mem::replace(&mut self.stack[self.base + local], Value::Nothing),
                None => unnamed.take().unwrap_or(Value::Nothing),
            };
            Rc::make_mut(&mut values)[rank] = value;
            match flow {
                Flow::Next | Flow::Skip => {}
                Flow::Stop => break,
                flow @ Flow::Give(_) => {
                    result = flow;
                    break;
                }
            }
        }
        *self.locate(&each.source, &indices)? = Value::List(values);
        Ok(result)
    }

    /// Prochaine valeur d'un flux.
    fn next(&mut self, stream: Stream, place: Place) -> Run<'p, Option<Value<'p>>> {
        let limit = match stream {
            Stream::Lines => MAX_LINE,
            Stream::Rows(limit) => limit,
            Stream::File(rank) => {
                return Ok(self.readers[rank]
                    .as_mut()
                    .and_then(Rows::row)
                    .map(received));
            }
        };
        let mut input = Input {
            system: &mut *self.system,
            output: &mut self.output,
        };
        let row = self.lines.row(&mut input, limit);
        self.line += 1;
        let reason = match (row, stream) {
            (None, _) => return Ok(None),
            (Some(Row::Line(line)), Stream::Lines) => return Ok(Some(Value::text(line))),
            (Some(Row::Broken(reason)), Stream::Lines) => format!("ligne {}, {reason}", self.line),
            (Some(Row::Unreadable(reason)), Stream::Lines) => reason,
            (Some(row), _) => return Ok(Some(received(row))),
        };
        Err(fail(rt::unreadable(reason), place))
    }

    fn inspect(&mut self, inspect: &'p Inspect) -> Run<'p, Flow<'p>> {
        let subject = self.value(&inspect.subject)?;
        for case in &inspect.cases {
            let is_chosen = match (&case.pattern, &subject) {
                (Pattern::Variant(rank, locals), Value::Data(found, _)) => {
                    let is_chosen = *rank == *found as usize;
                    if is_chosen {
                        for (local, value) in locals.iter().zip(subject.parts()) {
                            if let Some(local) = local {
                                self.set(*local, value.clone());
                            }
                        }
                    }
                    is_chosen
                }
                (Pattern::Values(values), subject) => {
                    let is_within = |first: &Expression, last: &Expression| match subject {
                        Value::Int(value) => constant(first) <= *value && *value <= constant(last),
                        Value::Text(value) => {
                            matches!(&first.kind, Kind::Text(first) if first == value)
                        }
                        Value::Bool(value) => {
                            matches!(&first.kind, Kind::Boolean(first) if first == value)
                        }
                        _ => false,
                    };
                    values.iter().any(|(first, last)| is_within(first, last))
                }
                _ => false,
            };
            if is_chosen {
                return self.block(&case.body);
            }
        }
        self.block(inspect.otherwise.as_deref().unwrap_or_default())
    }

    // --- Calculs ---

    /// Valeur rangée dans une variable ou dans un de ses champs, sans la copier.
    fn stored(&self, value: &Expression) -> Option<&Value<'p>> {
        match &value.kind {
            Kind::Local(local) => Some(&self.stack[self.base + local]),
            Kind::Field(base, field) => Some(&self.stored(base)?.parts()[*field]),
            _ => None,
        }
    }

    fn value(&mut self, value: &'p Expression) -> Run<'p, Value<'p>> {
        let place = value.place;
        Ok(match &value.kind {
            Kind::Integer(value) => Value::Int(*value),
            Kind::Real(value) => Value::Real(*value),
            Kind::Boolean(value) => Value::Bool(*value),
            Kind::Text(text) => Value::Text(text.clone()),
            Kind::Local(local) => self.stack[self.base + local].clone(),
            Kind::Field(base, field) => match self.stored(value) {
                Some(value) => value.clone(),
                None => self.value(base)?.parts()[*field].clone(),
            },
            Kind::Index(base, index) => {
                // Lire une variable ne peut pas échouer : son indice peut être calculé avant.
                let (owner, index) = if self.stored(base).is_some() {
                    (None, self.value(index)?)
                } else {
                    (Some(self.value(base)?), self.value(index)?)
                };
                let stored = self.stored(base);
                let Some(owner) = owner.as_ref().or(stored) else {
                    unreachable!("une case a toujours une collection");
                };
                self.cell(owner, base.ty, &index, place)?
            }
            Kind::Measure(measure, base) => {
                let owner = match self.stored(base) {
                    Some(owner) => owner.clone(),
                    None => self.value(base)?,
                };
                Value::Int(match (&owner, measure) {
                    (Value::Text(text), Measure::Characters) => text.chars().count(),
                    (Value::Text(text), _) => text.len(),
                    (Value::List(values), _) => values.len(),
                    (Value::Queue(values), _) => values.len(),
                    (Value::Map(pairs), _) => pairs.len(),
                    (Value::Set(values), _) => values.len(),
                    _ => 0,
                } as i64)
            }
            Kind::Negate(operand) => match self.value(operand)? {
                Value::Real(value) => Value::Real(-value),
                value => {
                    let value = value.as_int().checked_neg();
                    Value::Int(value.ok_or_else(|| fail(rt::negation_overflow(), place))?)
                }
            },
            Kind::Not(operand) => Value::Bool(!self.value(operand)?.as_bool()),
            Kind::Calculate(Operator::And, left, right) => {
                Value::Bool(self.value(left)?.as_bool() && self.value(right)?.as_bool())
            }
            Kind::Calculate(Operator::Or, left, right) => {
                Value::Bool(self.value(left)?.as_bool() || self.value(right)?.as_bool())
            }
            Kind::Calculate(operator, left, right) => {
                let ty = left.ty;
                let (left, right) = (self.value(left)?, self.value(right)?);
                self.calculate(*operator, left, right, ty)
                    .map_err(|fault| fail(fault, place))?
            }
            Kind::Choose(parts) => {
                let [condition, first, second] = &**parts;
                let is_first = self.value(condition)?.as_bool();
                self.value(if is_first { first } else { second })?
            }
            Kind::Range(first, last, is_inclusive) => {
                let first = self.value(first)?.as_int();
                Value::Range(first, self.value(last)?.as_int(), *is_inclusive)
            }
            Kind::Constant(rank) => match &self.constants[*rank] {
                Some(value) => value.clone(),
                None => {
                    let value = self.value(&self.program.constants[*rank])?;
                    self.constants[*rank] = Some(value.clone());
                    value
                }
            },
            Kind::Call(rule, arguments) => self.call(*rule, arguments, place)?,
            Kind::Invoke(local, arguments) => {
                let action = self.stack[self.base + local].as_action();
                let values = self.values(arguments)?;
                self.apply(action, values, place)?
            }
            Kind::Primitive(primitive, arguments) if primitive.changes_receiver() => {
                self.change_with(*primitive, arguments, place)?
            }
            Kind::Primitive(primitive, arguments) => {
                let received = arguments.first().map_or(Ty::NOTHING, |one| one.ty);
                let values = self.values(arguments)?;
                self.operate(*primitive, received, value.ty, values, place)?
            }
            Kind::List(values) => Value::list(self.values(values)?),
            Kind::Filled(values) => {
                let mut values = self.values(values)?.into_iter();
                match self.program.types.kind(value.ty) {
                    types::Kind::Queue(_) => Value::Queue(Rc::new(values.collect())),
                    types::Kind::Set(_) => {
                        let mut table = super::runtime::Table::default();
                        // Une valeur déjà là garde sa place.
                        for member in values {
                            if table.get(&member).is_none() {
                                table.insert(member, ());
                            }
                        }
                        Value::Set(Rc::new(table))
                    }
                    _ => {
                        let mut table = super::runtime::Table::default();
                        while let (Some(key), Some(value)) = (values.next(), values.next()) {
                            table.insert(key, value);
                        }
                        Value::Map(Rc::new(table))
                    }
                }
            }
            Kind::Empty => match self.program.types.kind(value.ty) {
                types::Kind::Map(..) => Value::Map(Rc::default()),
                types::Kind::Set(_) => Value::Set(Rc::default()),
                types::Kind::Queue(_) => Value::Queue(Rc::default()),
                _ => Value::List(Rc::default()),
            },
            Kind::Record(fields) => {
                let mut values = vec![Value::Nothing; fields.len()];
                for (rank, value) in fields {
                    values[*rank] = self.value(value)?;
                }
                Value::data(0, values)
            }
            Kind::With(base, fields) => {
                let mut result = self.value(base)?;
                for (rank, value) in fields {
                    let value = self.value(value)?;
                    if let Value::Data(_, Some(values)) = &mut result {
                        Rc::make_mut(values)[*rank] = value;
                    }
                }
                result
            }
            Kind::Variant(rank, values) => Value::data(*rank, self.values(values)?),
            Kind::Try(outcome) => {
                let result = self.value(outcome)?;
                match &result {
                    Value::Data(0, _) => result.parts()[0].clone(),
                    _ if self.frames > 1 => return Err(Unwind::Give(result)),
                    _ => {
                        let reason = &result.parts()[0];
                        let ty = self.program.members[outcome.ty.rank()][1].fields[0].ty;
                        let mut text = String::new();
                        self.program.write(reason, ty, &mut text);
                        return Err(fail(rt::unhandled(&text), place));
                    }
                }
            }
            Kind::Join(parts) => {
                let mut text = String::new();
                for part in parts {
                    let value = self.value(part)?;
                    self.program.write(&value, part.ty, &mut text);
                }
                Value::text(&text)
            }
            Kind::Rule(rule) => Value::Action(Action::Rule(*rule, place)),
            Kind::Action(local) => self.stack[self.base + local].clone(),
            Kind::Lambda(parameters, body) => Value::Action(Action::Lambda {
                parameters,
                body,
                base: self.base,
            }),
        })
    }

    fn values(&mut self, expressions: &'p [Expression]) -> Run<'p, Vec<Value<'p>>> {
        let mut values = Vec::with_capacity(expressions.len());
        for expression in expressions {
            values.push(self.value(expression)?);
        }
        Ok(values)
    }

    /// Case d'une liste, ou valeur d'une clé.
    fn cell(
        &self,
        owner: &Value<'p>,
        ty: Ty,
        index: &Value<'p>,
        place: Place,
    ) -> Run<'p, Value<'p>> {
        let found = match owner {
            Value::List(values) => {
                let rank = usize::try_from(index.as_int()).ok();
                rank.and_then(|rank| values.get(rank))
            }
            Value::Map(table) => table.get(index),
            _ => None,
        };
        let absent = || fail(missing(self.program, owner, ty, index), place);
        found.cloned().ok_or_else(absent)
    }

    fn calculate(
        &self,
        operator: Operator,
        left: Value<'p>,
        right: Value<'p>,
        ty: Ty,
    ) -> Result<Value<'p>, Fault> {
        let is = |accepts: fn(Ordering) -> bool| {
            Value::Bool(compare(&left, &right).is_some_and(accepts))
        };
        Ok(match operator {
            Operator::Equal => Value::Bool(left == right),
            Operator::Different => Value::Bool(left != right),
            Operator::Less => is(Ordering::is_lt),
            Operator::AtMost => is(Ordering::is_le),
            Operator::More => is(Ordering::is_gt),
            Operator::AtLeast => is(Ordering::is_ge),
            _ => match (&left, &right) {
                (Value::Text(left), Value::Text(right)) => Value::text(&format!("{left}{right}")),
                (Value::List(first), Value::List(second)) => {
                    let mut values = Vec::with_capacity(first.len() + second.len());
                    values.extend(first.iter().cloned());
                    values.extend(second.iter().cloned());
                    Value::list(values)
                }
                (Value::Real(left), Value::Real(right)) => {
                    let result = match operator {
                        Operator::Add => left + right,
                        Operator::Subtract => left - right,
                        Operator::Multiply => left * right,
                        _ => left / right,
                    };
                    Value::Real(self.round_to(result, ty))
                }
                _ => Value::Int(self.whole(operator, left.as_int(), right.as_int(), ty)?),
            },
        })
    }

    /// Réel gardé avec la précision de son type. Pour une seule opération, passer par 64 bits
    /// donne le même arrondi qu'un calcul fait sur 32.
    fn round_to(&self, value: f64, ty: Ty) -> f64 {
        match self.program.types.kind(ty) {
            types::Kind::Real32 => f64::from(value as f32),
            _ => value,
        }
    }

    fn whole(&self, operator: Operator, left: i64, right: i64, ty: Ty) -> Result<i64, Fault> {
        let symbol = operator.symbol();
        let is_division = matches!(operator, Operator::Divide | Operator::Remainder);
        if is_division && right == 0 {
            return Err(rt::division_by_zero(left, symbol));
        }
        let result = match operator {
            Operator::Add => left.checked_add(right),
            Operator::Subtract => left.checked_sub(right),
            Operator::Multiply => left.checked_mul(right),
            Operator::Divide => left.checked_div(right),
            _ => left.checked_rem(right),
        };
        let (low, high) = self
            .program
            .types
            .bounds(ty)
            .unwrap_or((i64::MIN, i64::MAX));
        let result = result.filter(|result| (low..=high).contains(result));
        result.ok_or_else(|| rt::overflow(left, symbol, right, &self.program.types.name(ty)))
    }

    fn call(
        &mut self,
        rank: usize,
        arguments: &'p [Expression],
        place: Place,
    ) -> Run<'p, Value<'p>> {
        let rule = &self.program.rules[rank];
        self.step(place)?;
        let base = self.stack.len();
        let mut indices = Vec::new();
        for (rank, argument) in arguments.iter().enumerate() {
            let value = if rank == 0 && rule.is_state {
                indices = self.indices(argument)?;
                Value::Nothing
            } else {
                self.value(argument)?
            };
            self.stack.push(value);
        }
        if rule.is_state {
            let value = mem::replace(self.locate(&arguments[0], &indices)?, Value::Nothing);
            self.stack[base] = value;
        }
        let result = self.run(rule, base);
        let result = result.map_err(|unwind| self.seen_from(place, unwind))?;
        if rule.is_state {
            let value = mem::replace(&mut self.stack[base], Value::Nothing);
            *self.locate(&arguments[0], &indices)? = value;
        }
        self.stack.truncate(base);
        Ok(result)
    }

    /// Une faute dans la bibliothèque est signalée là où le programme l'emploie.
    fn seen_from(&self, call: Place, unwind: Unwind<'p>) -> Unwind<'p> {
        match unwind {
            Unwind::Fault(fault) if self.program.is_library(fault.1) => fail(fault.0, call),
            unwind => unwind,
        }
    }

    pub(super) fn apply(
        &mut self,
        action: Action<'p>,
        values: Vec<Value<'p>>,
        place: Place,
    ) -> Run<'p, Value<'p>> {
        self.step(place)?;
        match action {
            Action::Rule(rule, given) => {
                let base = self.stack.len();
                self.stack.extend(values);
                let result = self.run(&self.program.rules[rule], base);
                let result = result.map_err(|unwind| self.seen_from(given, unwind))?;
                self.stack.truncate(base);
                Ok(result)
            }
            Action::Lambda {
                parameters,
                body,
                base,
            } => {
                for (local, value) in parameters.iter().zip(values) {
                    self.stack[base + local] = value;
                }
                let caller = mem::replace(&mut self.base, base);
                let result = self.value(body);
                self.base = caller;
                result
            }
        }
    }

    // --- Ce qu'emploient les primitives ---

    /// Change sur place la valeur reçue, une fois les autres calculées.
    fn change_with(
        &mut self,
        primitive: Primitive,
        arguments: &'p [Expression],
        place: Place,
    ) -> Run<'p, Value<'p>> {
        let indices = self.indices(&arguments[0])?;
        let values = self.values(&arguments[1..])?;
        let target = self.locate(&arguments[0], &indices)?;
        super::primitives::change(primitive, target, values).map_err(|fault| fail(fault, place))
    }

    pub(super) fn show(&mut self, value: &Value<'p>, ty: Ty) -> Run<'p, ()> {
        match value {
            Value::Text(text) => rt::write_line(text, &mut self.output),
            _ => {
                let mut text = String::new();
                self.program.write(value, ty, &mut text);
                rt::write_line(&text, &mut self.output);
            }
        }
        self.drain()
    }

    pub(super) fn write(&mut self, text: &str) -> Run<'p, ()> {
        self.output.extend_from_slice(text.as_bytes());
        self.drain()
    }

    fn drain(&mut self) -> Run<'p, ()> {
        if self.is_interactive || self.output.len() >= OUTPUT_BYTES {
            self.flush().map_err(Unwind::Output)?;
        }
        Ok(())
    }

    pub(super) fn write_error(&mut self, bytes: &[u8]) -> Run<'p, ()> {
        self.flush().map_err(Unwind::Output)?;
        self.system.write_error(bytes).map_err(Unwind::Output)
    }

    pub(super) fn system(&mut self) -> &mut S {
        self.system
    }

    pub(super) fn arguments(&self) -> &'p [String] {
        &self.settings.arguments
    }

    pub(super) fn program(&self) -> &'p Program {
        self.program
    }

    /// Total de deux nombres du même type.
    pub(super) fn add(
        &self,
        left: Value<'p>,
        right: Value<'p>,
        ty: Ty,
    ) -> Result<Value<'p>, Fault> {
        self.calculate(Operator::Add, left, right, ty)
    }

    pub(super) fn length(&self, count: &Value<'p>) -> Result<usize, Fault> {
        rt::length_of(count.as_int(), MAX_LENGTH)
    }
}

/// Entier d'un cas, déjà connu.
fn constant(value: &Expression) -> i64 {
    match value.kind {
        Kind::Integer(value) => value,
        _ => unreachable!("un cas entier est toujours une constante"),
    }
}

/// Case ou clé absente.
fn missing(program: &Program, owner: &Value<'_>, ty: Ty, index: &Value<'_>) -> Fault {
    match owner {
        Value::List(values) => rt::missing_cell(index.as_int(), values.len()),
        _ => {
            let key = program.types.parts(ty)[0];
            let mut text = String::new();
            program.write_nested(index, key, &mut text);
            rt::missing_key(&text)
        }
    }
}

fn locate<'v, 'p>(
    program: &'p Program,
    frame: &'v mut [Value<'p>],
    target: &'p Expression,
    indices: &[Value<'p>],
) -> Run<'p, &'v mut Value<'p>> {
    match &target.kind {
        Kind::Local(local) => Ok(&mut frame[*local]),
        Kind::Field(base, field) => match locate(program, frame, base, indices)? {
            Value::Data(_, Some(values)) => Ok(&mut Rc::make_mut(values)[*field]),
            other => unreachable!("{other:?} n'a pas de champs"),
        },
        Kind::Index(base, _) => {
            let Some((index, before)) = indices.split_last() else {
                unreachable!("chaque case a son indice");
            };
            let owner = locate(program, frame, base, before)?;
            let absent =
                |owner: &Value<'p>| fail(missing(program, owner, base.ty, index), target.place);
            let is_present = match &*owner {
                Value::List(values) => {
                    usize::try_from(index.as_int()).is_ok_and(|rank| rank < values.len())
                }
                Value::Map(table) => table.get(index).is_some(),
                _ => false,
            };
            if !is_present {
                return Err(absent(owner));
            }
            match owner {
                Value::List(values) => Ok(&mut Rc::make_mut(values)[index.as_int() as usize]),
                Value::Map(table) => match Rc::make_mut(table).get_mut(index) {
                    Some(value) => Ok(value),
                    None => unreachable!("la clé vient d'être trouvée"),
                },
                other => unreachable!("{other:?} n'a pas de cases"),
            }
        }
        _ => unreachable!("seul un endroit change"),
    }
}
