//! Étape 5 : interpréteur de référence. Il parcourt l'arbre directement et
//! définit le bon résultat pour tous les autres moteurs.

use std::io::{self, Write};

use crate::ast::{Expression, Operation, Operator, Program, Statement};
use crate::diagnostic::{Code, Diagnostic};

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
    for statement in &program.statements {
        match statement {
            Statement::Print { value } => {
                let value = evaluate(value)?;
                writeln!(output, "{value}").map_err(RunError::Output)?;
            }
        }
    }
    Ok(())
}

fn evaluate(expression: &Expression) -> Result<i64, Diagnostic> {
    match expression {
        Expression::Integer(value) => Ok(*value),
        Expression::Chain { first, rest } => {
            let mut total = evaluate(first)?;
            for operation in rest {
                let operand = evaluate(&operation.operand)?;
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
