//! Étape 5 : interpréteur de référence. Il parcourt l'arbre directement et
//! définit le bon résultat pour tous les autres moteurs.

use std::collections::HashMap;
use std::io::{self, Write};

use crate::ast::{Expression, Operation, Operator, Program, Statement};
use crate::diagnostic::{Code, Diagnostic};
use crate::names::unknown_name;

/// Valeurs des variables déjà déclarées.
type Variables<'p> = HashMap<&'p str, i64>;

#[derive(Debug)]
pub enum RunError {
    /// Erreur du langage. Les affichages précédents sont déjà écrits.
    Language(Diagnostic),
    /// La sortie a refusé l'écriture.
    Output(io::Error),
}

impl From<Diagnostic> for RunError {
    fn from(diagnostic: Diagnostic) -> Self {
        RunError::Language(diagnostic)
    }
}

pub fn interpret(program: &Program, output: &mut impl Write) -> Result<(), RunError> {
    let mut variables = Variables::new();
    for statement in &program.statements {
        match statement {
            Statement::Let { name, value, .. } => {
                let value = evaluate(value, &variables)?;
                variables.insert(name, value);
            }
            Statement::Print { value } => {
                let value = evaluate(value, &variables)?;
                writeln!(output, "{value}").map_err(RunError::Output)?;
            }
        }
    }
    Ok(())
}

fn evaluate(expression: &Expression, variables: &Variables) -> Result<i64, Diagnostic> {
    match expression {
        Expression::Integer(value) => Ok(*value),
        // L'étape 4 garantit la présence du nom. Un arbre construit autrement
        // reçoit la même erreur au lieu d'une panique.
        Expression::Variable { name, position } => variables
            .get(name.as_str())
            .copied()
            .ok_or_else(|| unknown_name(name, *position)),
        Expression::Chain { first, rest } => {
            let mut total = evaluate(first, variables)?;
            for operation in rest {
                let operand = evaluate(&operation.operand, variables)?;
                total = apply(operation, total, operand)?;
            }
            Ok(total)
        }
    }
}

fn apply(operation: &Operation, left: i64, right: i64) -> Result<i64, Diagnostic> {
    let result = match operation.operator {
        Operator::Add => left.checked_add(right),
        Operator::Subtract => left.checked_sub(right),
        Operator::Multiply => left.checked_mul(right),
    };
    result.ok_or_else(|| {
        let symbol = operation.operator.symbol();
        let message = format!("débordement, {left} {symbol} {right} dépasse 64 bits");
        Diagnostic::new(Code::Overflow, operation.position, 1, message).with_help(format!(
            "les entiers vont de {} à {}",
            i64::MIN,
            i64::MAX
        ))
    })
}
