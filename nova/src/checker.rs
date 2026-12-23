//! Étape 4 : noms et types. Vérifie les fonctions puis le programme, dans l'ordre du source,
//! et complète l'arbre avec le numéro de chaque nom et le type de chaque affichage. Les
//! cycles et les limites des appels sont contrôlés ensuite, par `calls`.

use std::collections::HashMap;
use std::ops::Range;

use nova_vm::Operator;

use crate::ast::{
    Access, Binary, Content, Expression, Function, Guarded, Located, Measure, Name, Operation,
    Parameter, Program, Sign, Simple, Statement, Type,
};
use crate::diagnostic::{Code, Diagnostic, Position};

/// Places d'un programme : une par variable ou paramètre, une par case de tableau, toutes
/// fonctions confondues.
pub const MAX_VARIABLES: usize = 1_024;

type Checked<T> = Result<T, Diagnostic>;

/// Ce qu'un appel doit savoir d'une fonction. Son corps n'y est pas : il peut être en faute, ou
/// pas encore contrôlé.
struct Signature {
    number: u16,
    parameters: Vec<Type>,
    result: Simple,
    definition: Position,
}

struct Variable {
    number: u16,
    kind: Type,
    origin: Origin,
    declaration: Position,
}

/// Comment une variable est déclarée. Seul `let mut` permet de la changer.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    Parameter,
    Let,
    LetMut,
}

/// Complète l'arbre, ou renvoie la première erreur.
pub(crate) fn check(program: &mut Program) -> Checked<()> {
    let signatures = signatures(&program.functions)?;
    let mut checker = Checker {
        signatures: &signatures,
        visible: HashMap::new(),
        places: 0,
        local_declarations: 0,
        arrays: Vec::new(),
        result: None,
    };
    for function in &mut program.functions {
        checker.function(function)?;
    }
    checker.enter(None);
    checker.block(&mut program.statements)?;
    program.variables = checker.local_declarations;
    program.arrays = checker.arrays;
    program.places = checker.places;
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

struct Checker<'p, 's> {
    signatures: &'s HashMap<String, Signature>,
    /// Un nom visible ne peut pas être redéclaré : une seule table suffit.
    visible: HashMap<&'p str, Variable>,
    /// Places déjà réservées dans tout le source.
    places: usize,
    /// Déclarations de la fonction ou du programme en cours.
    local_declarations: usize,
    /// Cases de chaque tableau, dans l'ordre du source.
    arrays: Vec<Range<usize>>,
    /// Dans une fonction, type que ses `return` doivent rendre.
    result: Option<Simple>,
}

impl<'p> Checker<'p, '_> {
    /// Commence une fonction ou le programme, sans aucune variable visible.
    fn enter(&mut self, result: Option<Simple>) {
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
            self.reserve_name(name)?;
            self.declare(name, *kind, Origin::Parameter);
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

    /// Rend visible un nom qui a déjà sa place.
    fn declare(&mut self, name: &'p mut Name, kind: Type, origin: Origin) -> &'p str {
        name.number = self.local_declarations as u16;
        self.local_declarations += 1;
        let variable = Variable {
            number: name.number,
            kind,
            origin,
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
                    self.reserve_name(name)?;
                    let kind = self.expression(value)?;
                    let is_named = !matches!(value, Expression::Array { .. });
                    if matches!(kind, Type::Array(_)) && is_named {
                        let message = "un tableau entier ne se copie pas".to_string();
                        let help =
                            "recopiez ses cases dans une boucle, ou donnez-le à une fonction";
                        return Err(about(name, Code::WrongType, message).with_help(help));
                    }
                    let origin = if *mutable {
                        Origin::LetMut
                    } else {
                        Origin::Let
                    };
                    declared_here.push(self.declare(name, kind, origin));
                }
                Statement::Assign { name, value } => self.assignment(name, value)?,
                Statement::Store { name, index, value } => self.storage(name, index, value)?,
                Statement::Print {
                    position,
                    value,
                    kind,
                } => match self.expression(value)? {
                    Type::Simple(found) => *kind = found,
                    found => {
                        let message = format!("« print » n'affiche pas {found}");
                        let error = wrong_type(*position, "print", message);
                        return Err(error.with_help("affichez ses cases une par une"));
                    }
                },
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

    fn check_result(&mut self, position: Position, value: &mut Expression) -> Checked<()> {
        let found = self.expression(value)?;
        match self.result.map(Type::Simple) {
            Some(expected) if expected != found => {
                let message = format!("la fonction annonce {expected}, « return » rend {found}");
                Err(wrong_type(position, "return", message))
            }
            _ => Ok(()),
        }
    }

    /// Donne une place à une nouvelle variable, avant de contrôler sa valeur.
    fn reserve_name(&mut self, name: &Name) -> Checked<()> {
        if let Some(function) = self.signatures.get(&name.text) {
            return Err(taken_by_function(name, function));
        }
        if let Some(variable) = self.visible.get(name.text.as_str()) {
            let message = format!("variable « {} » déjà déclarée", name.text);
            let help = format!("première déclaration {}", place(variable.declaration));
            return Err(about(name, Code::DuplicateName, message).with_help(help));
        }
        if self.places == MAX_VARIABLES {
            let message = format!("plus de {MAX_VARIABLES} variables et cases de tableau");
            return Err(about(name, Code::TooManyVariables, message));
        }
        self.places += 1;
        Ok(())
    }

    fn assignment(&mut self, name: &mut Name, value: &mut Expression) -> Checked<()> {
        let kind = self.resolve_mutable(name)?;
        let found = self.expression(value)?;
        if matches!(kind, Type::Array(_)) {
            let message = format!("« {} » est {kind}, il ne se remplace pas", name.text);
            let help = format!(
                "changez ses cases, avec {}[indice] = expression;",
                name.text
            );
            return Err(about(name, Code::WrongType, message).with_help(help));
        }
        if found != kind {
            let message = format!("« {} » contient {kind}, pas {found}", name.text);
            return Err(about(name, Code::WrongType, message));
        }
        Ok(())
    }

    /// Change une case : le nom, l'indice, puis la valeur.
    fn storage(
        &mut self,
        name: &mut Name,
        index: &mut Located,
        value: &mut Expression,
    ) -> Checked<()> {
        let kind = self.resolve_mutable(name)?;
        let Type::Array(cells) = kind else {
            let message = format!("« {} » contient {kind}, pas un tableau", name.text);
            return Err(about(name, Code::WrongType, message));
        };
        let found = self.expression(&mut index.value)?;
        check_index(index, found)?;
        let found = self.expression(value)?;
        if found != Type::Simple(cells) {
            let message = format!("« {} » est {kind}, il ne reçoit pas {found}", name.text);
            return Err(about(name, Code::WrongType, message));
        }
        Ok(())
    }

    /// Type d'une variable que le programme a le droit de changer.
    fn resolve_mutable(&self, name: &mut Name) -> Checked<Type> {
        let &Variable {
            kind,
            origin,
            declaration,
            ..
        } = self.resolve(name).map_err(|error| match error.code {
            Code::UnknownName => {
                error.with_help("pour créer une variable, commencez l'instruction par let")
            }
            _ => error,
        })?;
        let (message, help) = match origin {
            Origin::LetMut => return Ok(kind),
            Origin::Let => (
                format!("variable « {} » déclarée sans mut", name.text),
                format!(
                    "pour la modifier, écrivez let mut {} dans sa déclaration {}",
                    name.text,
                    place(declaration)
                ),
            ),
            Origin::Parameter => (
                format!("« {} » est un paramètre, il ne change pas", name.text),
                match kind {
                    Type::Simple(_) => "gardez sa valeur dans une variable, avec let mut",
                    Type::Array(_) => "une fonction lit le tableau qu'elle reçoit, sans le changer",
                }
                .to_string(),
            ),
        };
        Err(about(name, Code::ImmutableVariable, message).with_help(help))
    }

    /// Condition de `if` ou de `while`, puis son bloc.
    fn guarded(&mut self, word: &str, guarded: &'p mut Guarded) -> Checked<()> {
        let kind = self.expression(&mut guarded.condition)?;
        if kind != Type::BOOLEAN {
            let message = format!("la condition de « {word} » est {kind}, pas un booléen");
            let error = wrong_type(guarded.position, word, message);
            return Err(error.with_help("comparez deux valeurs, par exemple n != 0"));
        }
        self.block(&mut guarded.body)
    }

    fn expression(&mut self, expression: &mut Expression) -> Checked<Type> {
        match expression {
            Expression::Constant { kind, .. } => Ok(Type::Simple(*kind)),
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
                    Sign::Minus => Type::INTEGER,
                    Sign::Not => Type::BOOLEAN,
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
            Expression::Array {
                position,
                content,
                number,
            } => {
                *number = self.arrays.len() as u16;
                self.reserve_cells(*position, content.length())?;
                self.content(content).map(Type::Array)
            }
            Expression::Access { base, accesses } => {
                let mut kind = self.expression(base)?;
                for access in accesses {
                    kind = self.access(kind, access)?;
                }
                Ok(kind)
            }
        }
    }

    /// Donne leurs places aux cases d'un tableau, avant de contrôler ce qu'il contient.
    fn reserve_cells(&mut self, bracket: Position, length: usize) -> Checked<()> {
        let left = MAX_VARIABLES - self.places;
        if length > left {
            let message = format!("plus de {MAX_VARIABLES} variables et cases de tableau");
            let error = Diagnostic::new(Code::TooManyVariables, bracket, 1, message);
            return Err(error.with_help(format!("il reste {left} places, il en faut {length}")));
        }
        self.places += length;
        let start = self.arrays.last().map_or(0, |cells| cells.end);
        self.arrays.push(start..start + length);
        Ok(())
    }

    /// Type des cases d'un tableau, celui de la première.
    fn content(&mut self, content: &mut Content) -> Checked<Simple> {
        let values = match content {
            Content::Each(values) => values.as_mut_slice(),
            Content::Same { value, .. } => std::slice::from_mut(&mut **value),
        };
        let mut first = None;
        for value in values {
            let found = self.expression(&mut value.value)?;
            let message = match (found, first) {
                (Type::Simple(kind), None) => {
                    first = Some(kind);
                    continue;
                }
                (Type::Simple(kind), Some(expected)) if kind == expected => continue,
                (Type::Simple(_), Some(expected)) => {
                    let expected = Type::Simple(expected);
                    format!("cette case contient {found}, la première {expected}")
                }
                (Type::Array(_), _) => "un tableau ne contient pas de tableau".to_string(),
            };
            let (position, width) = (value.position, value.width);
            return Err(Diagnostic::new(Code::WrongType, position, width, message));
        }
        Ok(first.unwrap_or(Simple::Integer)) // la grammaire exige une valeur au moins
    }

    /// Type de ce que donne un crochet ou un point, après une valeur de type `kind`.
    fn access(&mut self, kind: Type, access: &mut Access) -> Checked<Type> {
        match access {
            Access::Cell { bracket, index } => {
                let found = self.expression(&mut index.value)?;
                let Type::Array(cells) = kind else {
                    let message = format!("un crochet suit un tableau, pas {kind}");
                    return Err(wrong_type(*bracket, "[", message));
                };
                check_index(index, found)?;
                Ok(Type::Simple(cells))
            }
            Access::Measure { measure, position } => {
                let word = measure.word();
                let (fits, expected) = match measure {
                    Measure::Length => (matches!(kind, Type::Array(_)), "un tableau"),
                    Measure::Bytes | Measure::Characters => (kind == Type::TEXT, "un texte"),
                };
                if fits {
                    return Ok(Type::INTEGER);
                }
                let message = format!("« {word} » mesure {expected}, pas {kind}");
                let error = wrong_type(*position, word, message);
                Err(match kind {
                    Type::TEXT => error.with_help("un texte a deux longueurs, .bytes et .chars"),
                    Type::Array(_) => error.with_help("le nombre de cases s'écrit .length"),
                    _ => error,
                })
            }
        }
    }

    /// Type que rend un appel. Le numéro de la fonction est complété au passage.
    fn call(&mut self, function: &mut Name, arguments: &mut [Located]) -> Checked<Type> {
        let (name, signatures) = (function.text.as_str(), self.signatures);
        let Some(signature) = signatures.get(name) else {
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
        Ok(Type::Simple(signature.result))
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

/// Un indice est un entier.
fn check_index(index: &Located, found: Type) -> Checked<()> {
    if found == Type::INTEGER {
        return Ok(());
    }
    let message = format!("un indice est un entier, pas {found}");
    let (position, width) = (index.position, index.width);
    Err(Diagnostic::new(Code::WrongType, position, width, message))
}

/// Type du résultat, ou message si les opérandes ne conviennent pas.
fn combine(operator: Binary, left: Type, right: Type) -> Result<Type, String> {
    use Operator::{Equal, Greater, GreaterOrEqual, Less, LessOrEqual, NotEqual};
    let (expected, result) = match operator {
        Binary::And | Binary::Or => (Type::BOOLEAN, Type::BOOLEAN),
        Binary::Calculate(Equal | NotEqual) => (left, Type::BOOLEAN),
        Binary::Calculate(Less | LessOrEqual | Greater | GreaterOrEqual) => {
            (Type::INTEGER, Type::BOOLEAN)
        }
        Binary::Calculate(_) => (Type::INTEGER, Type::INTEGER),
    };
    if (left, right) == (expected, expected) && matches!(expected, Type::Simple(_)) {
        return Ok(result);
    }
    let symbol = operator.symbol();
    Err(match operator {
        Binary::Calculate(Equal | NotEqual) if left == right => {
            format!("« {symbol} » ne compare pas deux tableaux entiers")
        }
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
