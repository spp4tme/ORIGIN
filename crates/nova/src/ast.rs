//! Représentation en arbre d'un programme NOVA. L'analyse syntaxique la construit,
//! l'étape des noms et des types la complète.

use nova_vm::Operator;

use crate::diagnostic::Position;

/// Programme valide. [`analyze`](crate::analyze) est la seule façon d'en obtenir un.
#[derive(Clone, Debug)]
pub struct Program {
    pub(crate) statements: Vec<Statement>,
    /// Nombre de déclarations, tous blocs confondus.
    pub(crate) variables: usize,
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
}

/// Bloc soumis à une condition.
#[derive(Clone, Debug)]
pub(crate) struct Guarded {
    /// Emplacement de `if` ou de `while`.
    pub position: Position,
    pub condition: Expression,
    pub body: Vec<Statement>,
}

/// Nom de variable à un endroit du source.
#[derive(Clone, Debug)]
pub(crate) struct Name {
    pub text: String,
    pub position: Position,
    /// Complété avec les noms : rang de la déclaration dans le source, à partir de 0.
    pub number: u16,
}

#[derive(Clone, Debug)]
pub(crate) enum Expression {
    Integer(i64),
    Boolean(bool),
    Variable(Name),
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
