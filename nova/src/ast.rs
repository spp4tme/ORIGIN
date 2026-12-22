//! Représentation en arbre d'un programme NOVA. L'analyse syntaxique la construit,
//! l'étape des noms et des types la complète.

use std::fmt;

use nova_vm::Operator;

use crate::diagnostic::Position;

/// Programme valide. [`analyze`](crate::analyze) est la seule façon d'en obtenir un.
#[derive(Clone, Debug)]
pub struct Program {
    /// Dans l'ordre du source.
    pub(crate) functions: Vec<Function>,
    pub(crate) statements: Vec<Statement>,
    /// Emplacement de la première instruction, s'il y en a une.
    pub(crate) start: Option<Position>,
    /// Complété avec les noms : déclarations hors des fonctions, tous blocs confondus.
    pub(crate) variables: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Type {
    Integer,
    Boolean,
}

#[derive(Clone, Debug)]
pub(crate) struct Function {
    pub name: Name,
    pub parameters: Vec<Parameter>,
    pub result: Type,
    pub body: Vec<Statement>,
    /// Accolade qui ferme le corps.
    pub end: Position,
    /// Complété avec les noms : déclarations, paramètres compris.
    pub variables: usize,
    /// Complété avec les appels.
    pub need: Need,
}

#[derive(Clone, Debug)]
pub(crate) struct Parameter {
    pub name: Name,
    pub kind: Type,
}

/// Ce qu'une fonction demande au plus, celles qu'elle appelle comprises.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Need {
    /// Fonctions en cours à la fois, elle comprise.
    pub calls: usize,
    /// Valeurs en attente à la fois.
    pub values: usize,
}

#[derive(Clone, Debug)]
pub(crate) enum Statement {
    Let {
        name: Name,
        mutable: bool,
        value: Expression,
    },
    Assign {
        name: Name,
        value: Expression,
    },
    Print {
        value: Expression,
        /// Complété avec les types : vrai pour afficher `true` ou `false`.
        is_boolean: bool,
    },
    If {
        /// Le `if`, puis chaque `else if`.
        branches: Vec<Guarded>,
        otherwise: Option<Vec<Statement>>,
    },
    While(Guarded),
    Break,
    Continue,
    Return {
        /// Emplacement du mot `return`.
        position: Position,
        value: Expression,
    },
}

/// Bloc soumis à une condition.
#[derive(Clone, Debug)]
pub(crate) struct Guarded {
    /// Emplacement de `if` ou de `while`.
    pub position: Position,
    pub condition: Expression,
    pub body: Vec<Statement>,
}

/// Nom de variable ou de fonction à un endroit du source.
#[derive(Clone, Debug)]
pub(crate) struct Name {
    pub text: String,
    pub position: Position,
    /// Complété avec les noms. Pour une variable, rang de sa déclaration dans le programme
    /// ou dans sa fonction. Pour une fonction, rang dans le source. Les deux partent de 0.
    pub number: u16,
}

#[derive(Clone, Debug)]
pub(crate) enum Expression {
    Constant {
        /// `false` vaut 0 et `true` vaut 1, comme dans la machine virtuelle.
        value: i64,
        kind: Type,
        position: Position,
    },
    Variable(Name),
    Call {
        function: Name,
        arguments: Vec<Argument>,
    },
    Signed {
        sign: Sign,
        position: Position,
        operand: Box<Expression>,
    },
    /// Opérations de même priorité, calculées de gauche à droite.
    ///
    /// `9 - 3 - 2` donne `first = 9` et `rest = [- 3, - 2]`. Une longue somme
    /// reste ainsi une liste : seules les parenthèses creusent l'arbre, et leur
    /// nombre est borné.
    Chain {
        first: Box<Expression>,
        rest: Vec<Operation>,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct Argument {
    /// Emplacement et largeur de son premier jeton, pour signaler une erreur.
    pub position: Position,
    pub width: u32,
    pub value: Expression,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sign {
    Minus,
    Not,
}

#[derive(Clone, Debug)]
pub(crate) struct Operation {
    pub operator: Binary,
    /// Emplacement de l'opérateur, pour signaler une erreur.
    pub position: Position,
    pub operand: Expression,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Binary {
    /// La partie droite n'est calculée que si la gauche est vraie.
    And,
    /// La partie droite n'est calculée que si la gauche est fausse.
    Or,
    Calculate(Operator),
}

/// Désignation dans un message.
impl fmt::Display for Type {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Type::Integer => "un entier",
            Type::Boolean => "un booléen",
        })
    }
}

impl Type {
    /// Mot qui le désigne dans une signature.
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Type::Integer => "int",
            Type::Boolean => "bool",
        }
    }
}

impl Sign {
    pub(crate) const fn symbol(self) -> &'static str {
        match self {
            Sign::Minus => "-",
            Sign::Not => "!",
        }
    }
}

impl Binary {
    pub(crate) const fn symbol(self) -> &'static str {
        match self {
            Binary::And => "&&",
            Binary::Or => "||",
            Binary::Calculate(operator) => operator.symbol(),
        }
    }
}
