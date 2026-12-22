//! Étape 4 : noms et types. Vérifie les fonctions puis le programme, dans l'ordre du source,
//! et complète l'arbre avec le numéro de chaque nom et le type de chaque affichage. Les
//! cycles et les limites des appels sont contrôlés ensuite, par `calls`.

use std::collections::HashMap;

use nova_vm::Operator;

use crate::ast::{
    Argument, Binary, Expression, Function, Guarded, Name, Operation, Parameter, Program, Sign,
    Statement, Type,
};
use crate::diagnostic::{Code, Diagnostic, Position};

/// Variables et paramètres d'un source, toutes fonctions confondues.
pub const MAX_VARIABLES: usize = 1_024;

type Checked<T> = Result<T, Diagnostic>;

/// Ce qu'un appel doit savoir d'une fonction. Son corps n'y est pas : il peut être en faute, ou
/// pas encore contrôlé.
struct Signature {
    number: u16,
    parameters: Vec<Type>,
    result: Type,
    definition: Position,
}

struct Variable {
    number: u16,
    kind: Type,
    mutable: bool,
    declaration: Position,
}

/// Complète l'arbre, ou renvoie la première erreur.
pub(crate) fn check(program: &mut Program) -> Checked<()> {
    let mut checker = Checker {
        signatures: signatures(&program.functions)?,
        visible: HashMap::new(),
        declarations: 0,
        local_declarations: 0,
        result: None,
    };
    for function in &mut program.functions {
        checker.function(function)?;
    }
    checker.enter(None);
    checker.block(&mut program.statements)?;
    program.variables = checker.local_declarations;
    Ok(())
}

fn signatures(functions: &[Function]) -> Checked<HashMap<String, Signature>> {
    let mut signatures: HashMap<String, Signature> = HashMap::new();
    for (index, function) in functions.iter().enumerate() {
        let name = &function.name;
        if let Some(known) = signatures.get(&name.text) {
            return Err(taken_by_function(name, known));
        }
        let signature = Signature {
            number: index as u16,
            parameters: function.parameters.iter().map(|one| one.kind).collect(),
            result: function.result,
            definition: name.position,
        };
        signatures.insert(name.text.clone(), signature);
    }
    Ok(signatures)
}

struct Checker<'p> {
    signatures: HashMap<String, Signature>,
    /// Un nom visible ne peut pas être redéclaré : une seule table suffit.
    visible: HashMap<&'p str, Variable>,
    /// Déclarations de tout le source, puis de la fonction ou du programme en cours.
    declarations: usize,
    local_declarations: usize,
    /// Dans une fonction, type que ses `return` doivent rendre.
    result: Option<Type>,
}

impl<'p> Checker<'p> {
    /// Commence une fonction ou le programme, sans aucune variable visible.
    fn enter(&mut self, result: Option<Type>) {
        self.visible.clear();
        self.local_declarations = 0;
        self.result = result;
    }

    fn function(&mut self, function: &'p mut Function) -> Checked<()> {
        let Function {
            name,
            parameters,
            result,
            body,
            end,
            variables,
            ..
        } = function;
        self.enter(Some(*result));
        for Parameter { name, kind } in parameters {
            self.check_declaration(name)?;
            self.declare(name, *kind, false);
        }
        let returns = always_returns(body);
        self.block(body)?;
        *variables = self.local_declarations;
        if returns {
            return Ok(());
        }
        let message = format!("la fonction « {} » peut finir sans return", name.text);
        let error = Diagnostic::new(Code::MissingReturn, *end, 1, message);
        Err(error.with_help("chaque chemin doit rendre une valeur, ajoutez un return avant la fin"))
    }

    /// Rend visible un nom déjà contrôlé par `check_declaration`.
    fn declare(&mut self, name: &'p mut Name, kind: Type, mutable: bool) -> &'p str {
        name.number = self.local_declarations as u16;
        self.local_declarations += 1;
        self.declarations += 1;
        let variable = Variable {
            number: name.number,
            kind,
            mutable,
            declaration: name.position,
        };
        self.visible.insert(&name.text, variable);
        &name.text
    }

    fn block(&mut self, statements: &'p mut [Statement]) -> Checked<()> {
        let mut declared_here = Vec::new();
        for statement in statements {
            match statement {
                Statement::Let {
                    name,
                    mutable,
                    value,
                } => {
                    self.check_declaration(name)?;
                    let kind = self.expression(value)?;
                    declared_here.push(self.declare(name, kind, *mutable));
                }
                Statement::Assign { name, value } => self.assignment(name, value)?,
                Statement::Print { value, is_boolean } => {
                    *is_boolean = self.expression(value)? == Type::Boolean;
                }
                Statement::If {
                    branches,
                    otherwise,
                } => {
                    for branch in branches {
                        self.guarded("if", branch)?;
                    }
                    if let Some(block) = otherwise {
                        self.block(block)?;
                    }
                }
                Statement::While(guarded) => self.guarded("while", guarded)?,
                Statement::Return { position, value } => self.check_result(*position, value)?,
                Statement::Break | Statement::Continue => {}
            }
        }
        for name in declared_here {
            self.visible.remove(name);
        }
        Ok(())
    }

    fn check_result(&self, position: Position, value: &mut Expression) -> Checked<()> {
        let found = self.expression(value)?;
        match self.result {
            Some(expected) if expected != found => {
                let message = format!("la fonction annonce {expected}, « return » rend {found}");
                Err(wrong_type(position, "return", message))
            }
            _ => Ok(()),
        }
    }

    fn check_declaration(&self, name: &Name) -> Checked<()> {
        if let Some(function) = self.signatures.get(&name.text) {
            return Err(taken_by_function(name, function));
        }
        if let Some(variable) = self.visible.get(name.text.as_str()) {
            let message = format!("variable « {} » déjà déclarée", name.text);
            let help = format!("première déclaration {}", place(variable.declaration));
            return Err(about(name, Code::DuplicateName, message).with_help(help));
        }
        if self.declarations == MAX_VARIABLES {
            let message = format!("plus de {MAX_VARIABLES} variables");
            return Err(about(name, Code::TooManyVariables, message));
        }
        Ok(())
    }

    fn assignment(&mut self, name: &mut Name, value: &mut Expression) -> Checked<()> {
        let &Variable {
            kind,
            mutable,
            declaration,
            ..
        } = self.resolve(name).map_err(|error| match error.code {
            Code::UnknownName => {
                error.with_help("pour créer une variable, commencez l'instruction par let")
            }
            _ => error,
        })?;
        if !mutable {
            let message = format!("variable « {} » déclarée sans mut", name.text);
            let help = format!(
                "pour la modifier, écrivez let mut {} dans sa déclaration {}",
                name.text,
                place(declaration)
            );
            return Err(about(name, Code::ImmutableVariable, message).with_help(help));
        }
        let found = self.expression(value)?;
        if found != kind {
            let message = format!("« {} » contient {kind}, pas {found}", name.text);
            return Err(about(name, Code::WrongType, message));
        }
        Ok(())
    }

    /// Condition de `if` ou de `while`, puis son bloc.
    fn guarded(&mut self, word: &str, guarded: &'p mut Guarded) -> Checked<()> {
        let kind = self.expression(&mut guarded.condition)?;
        if kind != Type::Boolean {
            let message = format!("la condition de « {word} » est {kind}, pas un booléen");
            let error = wrong_type(guarded.position, word, message);
            return Err(error.with_help("comparez deux valeurs, par exemple n != 0"));
        }
        self.block(&mut guarded.body)
    }

    fn expression(&self, expression: &mut Expression) -> Checked<Type> {
        match expression {
            Expression::Constant { kind, .. } => Ok(*kind),
            Expression::Variable(name) => Ok(self.resolve(name)?.kind),
            Expression::Call {
                function,
                arguments,
            } => self.call(function, arguments),
            Expression::Signed {
                sign,
                position,
                operand,
            } => {
                let found = self.expression(operand)?;
                let expected = match sign {
                    Sign::Minus => Type::Integer,
                    Sign::Not => Type::Boolean,
                };
                if found == expected {
                    return Ok(expected);
                }
                let symbol = sign.symbol();
                let message = format!("« {symbol} » s'applique à {expected}, pas à {found}");
                Err(wrong_type(*position, symbol, message))
            }
            Expression::Chain { first, rest } => {
                let mut left = self.expression(first)?;
                for Operation {
                    operator,
                    position,
                    operand,
                } in rest
                {
                    let right = self.expression(operand)?;
                    left = combine(*operator, left, right)
                        .map_err(|message| wrong_type(*position, operator.symbol(), message))?;
                }
                Ok(left)
            }
        }
    }

    /// Type que rend un appel. Le numéro de la fonction est complété au passage.
    fn call(&self, function: &mut Name, arguments: &mut [Argument]) -> Checked<Type> {
        let name = function.text.as_str();
        let Some(signature) = self.signatures.get(name) else {
            if self.visible.contains_key(name) {
                let message = format!("« {name} » est une variable, pas une fonction");
                return Err(about(function, Code::WrongKindOfName, message));
            }
            let message = format!("fonction « {name} » inconnue");
            let help = "les fonctions se définissent au début du source, avec fn";
            return Err(about(function, Code::UnknownName, message).with_help(help));
        };
        let mut kinds = Vec::with_capacity(arguments.len());
        for argument in &mut *arguments {
            kinds.push(self.expression(&mut argument.value)?);
        }
        let (expected, found) = (signature.parameters.len(), kinds.len());
        if found != expected {
            let plural = if expected > 1 { "s" } else { "" };
            let message = format!("« {name} » attend {expected} argument{plural}, pas {found}");
            return Err(about(function, Code::WrongArgumentCount, message));
        }
        for (index, found) in kinds.into_iter().enumerate() {
            let expected = signature.parameters[index];
            if found != expected {
                let rank = index + 1;
                let message = format!("argument {rank} de « {name} » : {expected}, pas {found}");
                let argument = &arguments[index];
                let (position, width) = (argument.position, argument.width);
                return Err(Diagnostic::new(Code::WrongType, position, width, message));
            }
        }
        function.number = signature.number;
        Ok(signature.result)
    }

    /// Variable désignée par ce nom, dont le numéro est complété au passage.
    fn resolve(&self, name: &mut Name) -> Checked<&Variable> {
        if self.signatures.contains_key(&name.text) {
            let message = format!("« {} » est une fonction, pas une variable", name.text);
            let help = format!("pour l'appeler, écrivez {}(…)", name.text);
            return Err(about(name, Code::WrongKindOfName, message).with_help(help));
        }
        let Some(variable) = self.visible.get(name.text.as_str()) else {
            let message = format!("variable « {} » inconnue ici", name.text);
            let help = "déclarez-la plus haut avec let, dans ce bloc ou autour de lui";
            return Err(about(name, Code::UnknownName, message).with_help(help));
        };
        name.number = variable.number;
        Ok(variable)
    }
}

/// Vrai si ce bloc finit toujours par un `return`. Seule sa forme compte : une condition est
/// tenue pour incertaine, même `true`.
fn always_returns(statements: &[Statement]) -> bool {
    statements.iter().any(|statement| match statement {
        Statement::Return { .. } => true,
        Statement::If {
            branches,
            otherwise: Some(otherwise),
        } => {
            branches.iter().all(|branch| always_returns(&branch.body)) && always_returns(otherwise)
        }
        _ => false,
    })
}

/// Type du résultat, ou message si les opérandes ne conviennent pas.
fn combine(operator: Binary, left: Type, right: Type) -> Result<Type, String> {
    use Operator::{Equal, Greater, GreaterOrEqual, Less, LessOrEqual, NotEqual};
    let (expected, result) = match operator {
        Binary::And | Binary::Or => (Type::Boolean, Type::Boolean),
        Binary::Calculate(Equal | NotEqual) => (left, Type::Boolean),
        Binary::Calculate(Less | LessOrEqual | Greater | GreaterOrEqual) => {
            (Type::Integer, Type::Boolean)
        }
        Binary::Calculate(_) => (Type::Integer, Type::Integer),
    };
    if (left, right) == (expected, expected) {
        return Ok(result);
    }
    let symbol = operator.symbol();
    Err(match operator {
        Binary::Calculate(Equal | NotEqual) => {
            format!("« {symbol} » compare deux valeurs de même type, pas {left} et {right}")
        }
        _ => format!("« {symbol} » s'applique à deux fois {expected}, pas à {left} et {right}"),
    })
}

/// Nom déjà pris par une fonction, où qu'elle soit dans le source.
fn taken_by_function(name: &Name, function: &Signature) -> Diagnostic {
    let message = format!("« {} » est déjà le nom d'une fonction", name.text);
    let help = format!("fonction définie {}", place(function.definition));
    about(name, Code::DuplicateName, message).with_help(help)
}

/// Erreur qui porte sur un nom.
fn about(name: &Name, code: Code, message: String) -> Diagnostic {
    Diagnostic::new(code, name.position, name.text.len() as u32, message)
}

/// Erreur de type sur un opérateur ou un mot.
fn wrong_type(position: Position, text: &str, message: String) -> Diagnostic {
    Diagnostic::new(Code::WrongType, position, text.len() as u32, message)
}

fn place(Position { line, column }: Position) -> String {
    format!("ligne {line}, colonne {column}")
}
