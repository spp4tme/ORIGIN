//! Représentation en arbre d'un programme NOVA. L'analyse syntaxique la construit,
//! l'étape des noms et des types la complète.

use std::fmt;
use std::ops::Range;

use nova_vm::Operator;

use crate::diagnostic::Position;

/// Programme valide. [`Project::analyze`](crate::Project::analyze) est la seule façon d'en
/// obtenir un.
#[derive(Clone, Debug)]
pub struct Program {
    /// Le fichier principal, puis les modules dans l'ordre de leur lecture.
    pub(crate) files: Vec<Module>,
    /// Dans l'ordre des fichiers, puis du source.
    pub(crate) functions: Vec<Function>,
    /// Celles du fichier principal, le seul qui puisse en avoir.
    pub(crate) statements: Vec<Statement>,
    /// Emplacement de la première instruction, s'il y en a une.
    pub(crate) start: Option<Position>,
    /// Complété avec les noms : déclarations hors des fonctions, tous blocs confondus.
    pub(crate) variables: usize,
    /// Textes de tous les fichiers et chemins des modules qui ont des fonctions, une seule fois
    /// chacun, dans l'ordre de leurs octets.
    pub(crate) texts: Vec<String>,
    /// Complété avec les types : cases de chaque tableau, parmi celles de tout le programme.
    pub(crate) arrays: Vec<Range<usize>>,
    /// Complété avec les types : places réservées, variables et cases, fonctions comprises.
    pub(crate) places: usize,
}

/// Ce qu'il reste d'un fichier une fois ses fonctions réunies aux autres.
#[derive(Clone, Debug)]
pub(crate) struct Module {
    /// Chemin dans la racine, comme `calculs/vagues.nova`. Vide pour le fichier principal.
    pub path: String,
    /// Nom de chaque module importé.
    pub imports: Vec<Name>,
    /// Rang de chacun de ses textes parmi ceux du programme.
    pub texts: Vec<u16>,
}

/// Fichier analysé seul, avant de réunir le programme.
#[derive(Clone, Debug)]
pub(crate) struct File {
    pub imports: Vec<Import>,
    pub functions: Vec<Function>,
    pub statements: Vec<Statement>,
    /// Emplacement de la première instruction, s'il y en a une.
    pub start: Option<Position>,
    /// Textes du fichier, une seule fois chacun, dans l'ordre de leurs octets.
    pub texts: Vec<String>,
}

/// `import calculs.vagues;` a un dossier et un module.
#[derive(Clone, Debug)]
pub(crate) struct Import {
    pub folders: Vec<Name>,
    pub module: Name,
}

/// Type d'une valeur qui se copie : celle d'une case, ou celle que rend une fonction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Simple {
    Integer,
    Boolean,
    Text,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Type {
    Simple(Simple),
    /// Tableau, avec le type de ses cases.
    Array(Simple),
}

#[derive(Clone, Debug)]
pub(crate) struct Function {
    pub name: Name,
    pub parameters: Vec<Parameter>,
    pub result: Simple,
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
    /// Change une case d'un tableau.
    Store {
        name: Name,
        index: Located,
        value: Expression,
    },
    Print {
        /// Emplacement du mot `print`.
        position: Position,
        value: Expression,
        /// Complété avec les types.
        kind: Simple,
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

/// Nom de variable, de fonction ou de module à un endroit du source.
#[derive(Clone, Debug)]
pub(crate) struct Name {
    pub text: String,
    pub position: Position,
    /// Complété avec les noms. Pour une variable, rang de sa déclaration dans le programme
    /// ou dans sa fonction. Pour une fonction, rang parmi celles de tous les fichiers. Pour un
    /// module importé, rang de son fichier. Tous partent de 0.
    pub number: u16,
}

#[derive(Clone, Debug)]
pub(crate) enum Expression {
    Constant {
        /// `false` vaut 0 et `true` vaut 1, comme dans la machine virtuelle. Un texte vaut son
        /// rang parmi ceux du fichier, puis, une fois les types contrôlés, parmi ceux du
        /// programme.
        value: i64,
        kind: Simple,
        position: Position,
    },
    Variable(Name),
    Call {
        /// Devant le nom de la fonction et un point, si elle vient d'un autre fichier.
        module: Option<Box<Name>>,
        function: Name,
        arguments: Vec<Located>,
    },
    /// Tableau écrit entre crochets.
    Array {
        /// Emplacement du crochet ouvrant.
        position: Position,
        content: Content,
        /// Complété avec les types : rang parmi les tableaux du programme.
        number: u16,
    },
    /// Valeur suivie de crochets ou de points, lus de gauche à droite. Comme une somme, elle
    /// reste une liste et ne creuse pas l'arbre.
    Access {
        base: Box<Expression>,
        accesses: Vec<Access>,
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

/// Argument, indice ou valeur d'une case.
#[derive(Clone, Debug)]
pub(crate) struct Located {
    /// Emplacement et largeur de son premier jeton, pour signaler une erreur.
    pub position: Position,
    pub width: u32,
    pub value: Expression,
}

#[derive(Clone, Debug)]
pub(crate) enum Content {
    /// Une valeur par case.
    Each(Vec<Located>),
    /// La même valeur dans toutes les cases, calculée une seule fois.
    Same { value: Box<Located>, length: usize },
}

#[derive(Clone, Debug)]
pub(crate) enum Access {
    Cell {
        /// Emplacement du crochet ouvrant.
        bracket: Position,
        index: Located,
    },
    Measure {
        measure: Measure,
        /// Emplacement du mot qui suit le point.
        position: Position,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Measure {
    Length,
    Bytes,
    Characters,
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

impl Import {
    /// Tous les noms, comme `calculs.vagues`.
    pub(crate) fn written(&self) -> String {
        self.joined(".")
    }

    /// Chemin du fichier dans la racine, comme `calculs/vagues.nova`.
    pub(crate) fn path(&self) -> String {
        self.joined("/") + ".nova"
    }

    fn joined(&self, separator: &str) -> String {
        let names = self.folders.iter().chain([&self.module]);
        let names: Vec<&str> = names.map(|name| &*name.text).collect();
        names.join(separator)
    }
}

/// Désignation dans un message.
impl fmt::Display for Type {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Type::Simple(Simple::Integer) => "un entier",
            Type::Simple(Simple::Boolean) => "un booléen",
            Type::Simple(Simple::Text) => "un texte",
            Type::Array(Simple::Integer) => "un tableau d'entiers",
            Type::Array(Simple::Boolean) => "un tableau de booléens",
            Type::Array(Simple::Text) => "un tableau de textes",
        })
    }
}

impl Type {
    pub(crate) const INTEGER: Type = Type::Simple(Simple::Integer);
    pub(crate) const BOOLEAN: Type = Type::Simple(Simple::Boolean);
    pub(crate) const TEXT: Type = Type::Simple(Simple::Text);

    /// Écriture dans une signature.
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Type::Simple(Simple::Integer) => "int",
            Type::Simple(Simple::Boolean) => "bool",
            Type::Simple(Simple::Text) => "text",
            Type::Array(Simple::Integer) => "[int]",
            Type::Array(Simple::Boolean) => "[bool]",
            Type::Array(Simple::Text) => "[text]",
        }
    }
}

impl Content {
    /// Nombre de cases.
    pub(crate) fn length(&self) -> usize {
        match self {
            Content::Each(values) => values.len(),
            Content::Same { length, .. } => *length,
        }
    }
}

impl Measure {
    pub(crate) const ALL: [Measure; 3] = [Measure::Length, Measure::Bytes, Measure::Characters];

    /// Mot qui la désigne après un point.
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Measure::Length => "length",
            Measure::Bytes => "bytes",
            Measure::Characters => "chars",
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
