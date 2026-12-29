//! Arbre d'un fichier de l'édition moderne, tel qu'il est écrit. Rien n'y est encore résolu :
//! un nom peut désigner une variable, une constante ou une variante.

use std::rc::Rc;

use crate::diagnostic::{Code, Diagnostic, Position};

/// Endroit du source, sur une seule ligne.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Place {
    pub position: Position,
    pub width: u32,
}

impl Place {
    pub(crate) fn error(self, code: Code, message: impl Into<String>) -> Diagnostic {
        Diagnostic::new(code, self.position, self.width, message)
    }

    /// Point d'insertion qui suit cet endroit.
    pub(crate) fn after(self) -> Place {
        let column = self.position.column + self.width;
        Place {
            position: Position {
                column,
                ..self.position
            },
            width: 0,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Word {
    pub text: Rc<str>,
    pub place: Place,
}

#[derive(Debug, Default)]
pub(crate) struct Unit {
    pub brings: Vec<Bring>,
    pub embeds: Vec<Embed>,
    pub constants: Vec<Constant>,
    pub shapes: Vec<Shape>,
    pub choices: Vec<Choice>,
    pub rules: Vec<Rule>,
    pub script: Vec<Statement>,
}

/// `bring calculs.vagues` a un dossier et un module.
#[derive(Clone, Debug)]
pub(crate) struct Bring {
    /// Au moins un nom.
    pub path: Vec<Word>,
}

/// `bring "page.html" as page` : le contenu d'un fichier devient une constante du programme.
#[derive(Clone, Debug)]
pub(crate) struct Embed {
    pub path: Rc<str>,
    pub place: Place,
    pub name: Word,
}

#[derive(Debug)]
pub(crate) struct Constant {
    pub name: Word,
    pub kind: Option<Type>,
    pub value: Expression,
}

/// Forme : plusieurs valeurs, chacune avec son nom.
#[derive(Debug)]
pub(crate) struct Shape {
    pub name: Word,
    pub parameters: Vec<Word>,
    pub fields: Vec<Field>,
}

/// Choix : une variante parmi plusieurs, chacune avec ses valeurs.
#[derive(Debug)]
pub(crate) struct Choice {
    pub name: Word,
    pub parameters: Vec<Word>,
    pub variants: Vec<Variant>,
}

#[derive(Debug)]
pub(crate) struct Variant {
    pub name: Word,
    pub fields: Vec<Field>,
}

#[derive(Debug)]
pub(crate) struct Field {
    pub name: Word,
    pub kind: Type,
}

/// `rounds int : points rate int gives int`, son bloc, puis `end`.
#[derive(Debug)]
pub(crate) struct Rule {
    /// La valeur écrite avant « : », s'il y en a une.
    pub receiver: Option<Parameter>,
    pub name: Word,
    pub parameters: Vec<Parameter>,
    /// Rien pour `gives nothing`.
    pub result: Option<Type>,
    pub body: Vec<Statement>,
    /// Le mot `end` qui la ferme.
    pub end: Place,
}

#[derive(Debug)]
pub(crate) struct Parameter {
    /// Vrai si la règle change la valeur sur place. Réservé à celle qui précède « : ».
    pub is_state: bool,
    pub name: Word,
    pub kind: Type,
}

#[derive(Clone, Debug)]
pub(crate) struct Type {
    pub kind: TypeKind,
    pub place: Place,
}

#[derive(Clone, Debug)]
pub(crate) enum TypeKind {
    /// `int`, `list of text`, `Body` ou `calculs.Body`.
    Named {
        module: Option<Word>,
        name: Word,
        arguments: Vec<Type>,
    },
    /// `any T` : un type au choix de l'appelant.
    Any(Word),
    /// `(int gives bool)`.
    Action {
        parameters: Vec<Type>,
        result: Option<Box<Type>>,
    },
}

#[derive(Debug)]
pub(crate) struct Statement {
    pub kind: StatementKind,
    /// Premier mot, ou toute l'expression.
    pub place: Place,
}

#[derive(Debug)]
pub(crate) enum StatementKind {
    /// `name is value` ou `state name is value`.
    Declare {
        is_state: bool,
        name: Word,
        kind: Option<Type>,
        value: Expression,
    },
    /// `target becomes value`.
    Change {
        target: Expression,
        value: Expression,
    },
    Evaluate(Expression),
    Give(Option<Expression>),
    When {
        /// Le `when`, puis chaque `else when`.
        branches: Vec<(Expression, Vec<Statement>)>,
        otherwise: Option<Vec<Statement>>,
    },
    While {
        condition: Expression,
        body: Vec<Statement>,
    },
    Each {
        /// Vrai si le corps change les éléments sur place.
        is_state: bool,
        /// La valeur, puis son rang. Pour un dictionnaire, la clé, puis la valeur.
        names: Vec<Option<Word>>,
        source: Expression,
        body: Vec<Statement>,
    },
    Inspect {
        subject: Expression,
        cases: Vec<Case>,
        /// Le mot `else`, puis son bloc.
        otherwise: Option<(Place, Vec<Statement>)>,
    },
    Stop,
    Skip,
}

#[derive(Debug)]
pub(crate) struct Case {
    /// Plusieurs écritures séparées par `or` mènent au même bloc.
    pub patterns: Vec<Pattern>,
    pub body: Vec<Statement>,
}

#[derive(Debug)]
pub(crate) enum Pattern {
    /// `case ok port`. Un nom seul peut aussi désigner une constante. `_` ne nomme rien.
    Variant {
        name: Word,
        names: Vec<Option<Word>>,
    },
    /// `case 1, 5 to 9`.
    Values(Vec<Expression>),
}

#[derive(Debug)]
pub(crate) struct Expression {
    pub kind: ExpressionKind,
    /// Du premier au dernier jeton, s'ils sont sur la même ligne.
    pub place: Place,
}

#[derive(Debug)]
pub(crate) enum ExpressionKind {
    Integer(u64),
    Real(f64),
    Boolean(bool),
    /// Texte, avec les calculs écrits entre accolades.
    Text(Vec<Piece>),
    Name(Word),
    Field {
        base: Box<Expression>,
        name: Word,
    },
    Index {
        base: Box<Expression>,
        /// Crochet ouvrant.
        bracket: Place,
        index: Box<Expression>,
    },
    Signed {
        sign: Sign,
        place: Place,
        operand: Box<Expression>,
    },
    /// Opérations de même priorité, de gauche à droite. Une longue somme reste une liste.
    Operations {
        first: Box<Expression>,
        rest: Vec<Operation>,
    },
    /// `value when condition else other`.
    Choose {
        condition: Box<Expression>,
        value: Box<Expression>,
        other: Box<Expression>,
    },
    /// `start to end` ou `start until end`.
    Range {
        start: Box<Expression>,
        end: Box<Expression>,
        is_inclusive: bool,
    },
    /// Une valeur, puis ses étapes. Sans valeur, la première étape n'en reçoit pas.
    Chain {
        first: Option<Box<Expression>>,
        stages: Vec<Stage>,
    },
    /// `ok port`, `move 3, 4`.
    Variant {
        name: Word,
        values: Vec<Expression>,
    },
    /// `Body at x = 1.0, speed = 2.0`.
    Build {
        module: Option<Word>,
        name: Word,
        fields: Vec<(Word, Expression)>,
    },
    /// `body with x = 1.0`.
    With {
        base: Box<Expression>,
        fields: Vec<(Word, Expression)>,
    },
    List(Vec<Expression>),
    /// `map ["a" = 1]`, `set [1, 2]` ou `queue [1, 2]`. `values` ne sert qu'au dictionnaire.
    Filled {
        kind: Word,
        members: Vec<Expression>,
        values: Vec<Expression>,
    },
    /// `list of int` : une collection vide.
    Empty(Type),
    /// `(n gives n > 10)`.
    Action {
        parameters: Vec<Word>,
        body: Box<Expression>,
    },
}

#[derive(Debug)]
pub(crate) enum Piece {
    Written(Rc<str>),
    Value(Expression),
}

#[derive(Debug)]
pub(crate) struct Operation {
    pub operator: Operator,
    pub place: Place,
    pub operand: Expression,
}

/// Une étape de calcul : ce qui suit un « : ».
#[derive(Debug)]
pub(crate) struct Stage {
    pub kind: StageKind,
    /// Le nom de l'opération, module compris, ou le mot `try`.
    pub place: Place,
    /// Vrai si son « : » commence une ligne, qui continue alors la précédente.
    pub starts_line: bool,
}

#[derive(Debug)]
pub(crate) enum StageKind {
    Operation {
        module: Option<Word>,
        name: Word,
        arguments: Vec<Expression>,
    },
    /// Continue avec la valeur réussie, sinon rend l'échec à l'appelant.
    Try,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sign {
    Minus,
    Not,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Operator {
    Or,
    And,
    Equal,
    Different,
    Less,
    AtMost,
    More,
    AtLeast,
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
}

impl Operator {
    pub(crate) const fn symbol(self) -> &'static str {
        match self {
            Operator::Or => "or",
            Operator::And => "and",
            Operator::Equal => "=",
            Operator::Different => "!=",
            Operator::Less => "<",
            Operator::AtMost => "<=",
            Operator::More => ">",
            Operator::AtLeast => ">=",
            Operator::Add => "+",
            Operator::Subtract => "-",
            Operator::Multiply => "*",
            Operator::Divide => "/",
            Operator::Remainder => "%",
        }
    }
}

impl Bring {
    /// Tous les noms, comme `calculs.vagues`.
    pub(crate) fn written(&self) -> String {
        self.joined(".")
    }

    /// Chemin du fichier dans la racine, comme `calculs/vagues.nova`.
    pub(crate) fn file(&self) -> String {
        self.joined("/") + ".nova"
    }

    fn joined(&self, separator: &str) -> String {
        let names: Vec<&str> = self.path.iter().map(|name| &*name.text).collect();
        names.join(separator)
    }

    /// Nom sous lequel le module est connu dans ce fichier.
    pub(crate) fn name(&self) -> &Word {
        &self.path[self.path.len() - 1]
    }

    /// Du premier au dernier nom : ils sont toujours sur la même ligne.
    pub(crate) fn place(&self) -> Place {
        let (first, last) = (self.path[0].place, self.name().place);
        let end = last.position.column + last.width;
        Place {
            width: end - first.position.column,
            ..first
        }
    }
}
