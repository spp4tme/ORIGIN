//! Fin de l'étape 4 : les appels.
//!
//! Aucune fonction ne peut être deux fois en cours, et la mémoire que demande un programme
//! est connue avant de l'exécuter. Un appel ne peut donc jamais échouer faute de place.

use nova_vm::format::{MAX_CALLS, MAX_STACK};

use crate::ast::{
    Access, Binary, Content, Expression, Guarded, Name, Need, Operation, Program, Statement,
};
use crate::diagnostic::{Code, Diagnostic, Position};

/// Valeur lue ou fonction appelée, dans l'ordre des calculs.
struct Demand<'p> {
    called: Option<&'p Name>,
    position: Position,
    /// Valeurs déjà en attente à ce moment.
    waiting: usize,
}

impl Demand<'_> {
    /// Ce qui s'ajoute aux valeurs en attente.
    fn need(&self, needs: &[Need]) -> Need {
        let value = Need {
            calls: 0,
            values: 1,
        };
        self.called.map_or(value, |name| needs[index_of(name)])
    }
}

/// Mesure ce que demande chaque fonction. Refuse les cycles, puis ce qui dépasse les limites.
pub(crate) fn check(program: &mut Program) -> Result<(), Diagnostic> {
    let functions = program.functions.iter();
    let functions: Vec<_> = functions.map(|one| demands(&one.body)).collect();
    let needs = measure(&functions).ok_or_else(|| first_cycle(&functions))?;
    for demands in &functions {
        check_limits(demands, 1, &needs)?;
    }
    check_limits(&demands(&program.statements), 0, &needs)?;
    for (function, need) in program.functions.iter_mut().zip(needs) {
        function.need = need;
    }
    Ok(())
}

/// Une fonction est mesurée dès que toutes celles qu'elle appelle le sont. S'il en reste à la
/// fin, c'est qu'il y a un cycle.
fn measure(functions: &[Vec<Demand>]) -> Option<Vec<Need>> {
    let mut callers = vec![Vec::new(); functions.len()];
    let mut unmeasured = vec![0; functions.len()];
    for (caller, demands) in functions.iter().enumerate() {
        for name in called(demands) {
            callers[index_of(name)].push(caller);
            unmeasured[caller] += 1;
        }
    }
    let without_call = |function: &usize| unmeasured[*function] == 0;
    let mut ready: Vec<_> = (0..functions.len()).filter(without_call).collect();
    let mut needs = vec![Need::default(); functions.len()];
    let mut measured = 0;
    while let Some(function) = ready.pop() {
        measured += 1;
        let mut total = Need::default();
        for demand in &functions[function] {
            let need = demand.need(&needs);
            total.calls = total.calls.max(1 + need.calls);
            total.values = total.values.max(demand.waiting + need.values);
        }
        needs[function] = total;
        for &caller in &callers[function] {
            unmeasured[caller] -= 1;
            if unmeasured[caller] == 0 {
                ready.push(caller);
            }
        }
    }
    (measured == functions.len()).then_some(needs)
}

/// Premier appel du source qui peut ramener à la fonction où il est écrit.
fn first_cycle(functions: &[Vec<Demand>]) -> Diagnostic {
    let mut calls = functions.iter().enumerate().flat_map(|(caller, demands)| {
        let names = called(demands);
        names.map(move |name| (caller, name))
    });
    let (caller, name) = calls
        .find(|&(caller, name)| reaches(functions, index_of(name), caller))
        .expect("sans cycle, toutes les fonctions sont mesurées");
    let message = if index_of(name) == caller {
        format!("« {} » s'appelle elle-même", name.text)
    } else {
        format!("l'appel de « {} » peut ramener ici", name.text)
    };
    refuse(Code::CyclicCall, name.position, Some(name), message)
        .with_help("une fonction n'est jamais deux fois en cours, employez une boucle while")
}

/// Vrai si l'appel de `from` peut mettre `to` en cours.
fn reaches(functions: &[Vec<Demand>], from: usize, to: usize) -> bool {
    let mut seen = vec![false; functions.len()];
    let mut waiting = vec![from];
    while let Some(function) = waiting.pop() {
        if function == to {
            return true;
        }
        if !seen[function] {
            seen[function] = true;
            waiting.extend(called(&functions[function]).map(index_of));
        }
    }
    false
}

/// `calls` vaut 1 dans une fonction, puisqu'elle est en cours, et 0 dans le programme.
fn check_limits(demands: &[Demand], calls: usize, needs: &[Need]) -> Result<(), Diagnostic> {
    for demand in demands {
        let need = demand.need(needs);
        let (message, help) = if calls + need.calls > MAX_CALLS {
            (
                format!("plus de {MAX_CALLS} fonctions en cours à la fois"),
                "réunissez des fonctions qui s'appellent l'une l'autre",
            )
        } else if demand.waiting + need.values > MAX_STACK {
            (
                format!("plus de {MAX_STACK} valeurs en attente à la fois"),
                "passez par des variables intermédiaires",
            )
        } else {
            continue;
        };
        let error = refuse(Code::TooManyCalls, demand.position, demand.called, message);
        return Err(error.with_help(help));
    }
    Ok(())
}

fn refuse(code: Code, position: Position, name: Option<&Name>, message: String) -> Diagnostic {
    let width = name.map_or(1, |name| name.text.len() as u32);
    Diagnostic::new(code, position, width, message)
}

/// Rang, dans le programme, de la fonction que ce nom désigne.
fn index_of(name: &Name) -> usize {
    usize::from(name.number)
}

fn called<'p>(demands: &[Demand<'p>]) -> impl Iterator<Item = &'p Name> {
    demands.iter().filter_map(|demand| demand.called)
}

fn demands(statements: &[Statement]) -> Vec<Demand<'_>> {
    let mut demands = Vec::new();
    add_block(&mut demands, statements);
    demands
}

fn add_block<'p>(demands: &mut Vec<Demand<'p>>, statements: &'p [Statement]) {
    for statement in statements {
        match statement {
            Statement::Let { value, .. }
            | Statement::Assign { value, .. }
            | Statement::Print { value, .. }
            | Statement::Return { value, .. } => add_expression(demands, value, 0),
            Statement::Store { name, index, value } => {
                demands.push(Demand {
                    called: None,
                    position: name.position,
                    waiting: 0,
                });
                add_expression(demands, &index.value, 1);
                add_expression(demands, value, 2);
            }
            Statement::If {
                branches,
                otherwise,
            } => {
                for branch in branches {
                    add_guarded(demands, branch);
                }
                add_block(demands, otherwise.as_deref().unwrap_or_default());
            }
            Statement::While(guarded) => add_guarded(demands, guarded),
            Statement::Break | Statement::Continue => {}
        }
    }
}

fn add_guarded<'p>(demands: &mut Vec<Demand<'p>>, guarded: &'p Guarded) {
    add_expression(demands, &guarded.condition, 0);
    add_block(demands, &guarded.body);
}

fn add_expression<'p>(demands: &mut Vec<Demand<'p>>, expression: &'p Expression, waiting: usize) {
    let (called, position) = match expression {
        Expression::Constant { position, .. } => (None, *position),
        Expression::Variable(name) => (None, name.position),
        Expression::Call {
            function,
            arguments,
            ..
        } => {
            for (index, argument) in arguments.iter().enumerate() {
                add_expression(demands, &argument.value, waiting + index);
            }
            (Some(function), function.position)
        }
        Expression::Signed { operand, .. } => {
            add_expression(demands, operand, waiting);
            return;
        }
        // Une valeur rangée dans sa case n'attend plus. À la fin, le tableau prend sa place.
        Expression::Array { content, .. } => {
            let values = match content {
                Content::Each(values) => values.as_slice(),
                Content::Same { value, .. } => std::slice::from_ref(&**value),
            };
            for value in values {
                add_expression(demands, &value.value, waiting);
            }
            return;
        }
        Expression::Access { base, accesses } => {
            add_expression(demands, base, waiting);
            for access in accesses {
                if let Access::Cell { index, .. } = access {
                    add_expression(demands, &index.value, waiting + 1);
                }
            }
            return;
        }
        Expression::Chain { first, rest } => {
            add_expression(demands, first, waiting);
            for Operation {
                operator, operand, ..
            } in rest
            {
                // La partie gauche de && ou || n'attend plus quand la droite commence.
                let left = usize::from(matches!(operator, Binary::Calculate(_)));
                add_expression(demands, operand, waiting + left);
            }
            return;
        }
    };
    demands.push(Demand {
        called,
        position,
        waiting,
    });
}
