//! Étape 4 : un nom se déclare une seule fois, et avant d'être lu.

use std::collections::HashMap;

use crate::ast::{Expression, Program, Statement};
use crate::diagnostic::{Code, Diagnostic, Position};

pub const MAX_VARIABLES: usize = 1_024;

/// Noms déclarés jusqu'ici et emplacement de leur déclaration.
type Declared<'p> = HashMap<&'p str, Position>;

pub(crate) fn check(program: &Program) -> Result<(), Diagnostic> {
    let mut declared = Declared::new();
    for statement in &program.statements {
        match statement {
            Statement::Let {
                name,
                position,
                value,
            } => {
                check_declaration(name, *position, &declared)?;
                check_expression(value, &declared)?;
                declared.insert(name, *position);
            }
            Statement::Print { value } => check_expression(value, &declared)?,
        }
    }
    Ok(())
}

fn check_declaration(
    name: &str,
    position: Position,
    declared: &Declared,
) -> Result<(), Diagnostic> {
    let error = |code, message| Diagnostic::new(code, position, name.len() as u32, message);
    if let Some(first) = declared.get(name) {
        let help = format!(
            "première déclaration ligne {}, colonne {}",
            first.line, first.column
        );
        let message = format!("variable « {name} » déjà déclarée");
        return Err(error(Code::DuplicateName, message).with_help(help));
    }
    if declared.len() == MAX_VARIABLES {
        return Err(error(
            Code::TooManyVariables,
            format!("plus de {MAX_VARIABLES} variables"),
        ));
    }
    Ok(())
}

fn check_expression(expression: &Expression, declared: &Declared) -> Result<(), Diagnostic> {
    match expression {
        Expression::Integer(_) => Ok(()),
        Expression::Variable { name, position } => {
            if declared.contains_key(name.as_str()) {
                Ok(())
            } else {
                Err(unknown_name(name, *position))
            }
        }
        Expression::Chain { first, rest } => {
            check_expression(first, declared)?;
            rest.iter()
                .try_for_each(|operation| check_expression(&operation.operand, declared))
        }
    }
}

pub(crate) fn unknown_name(name: &str, position: Position) -> Diagnostic {
    let message = format!("variable « {name} » inconnue");
    Diagnostic::new(Code::UnknownName, position, name.len() as u32, message)
        .with_help("déclarez-la dans une instruction précédente, avec let")
}
