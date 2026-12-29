//! Programme moderne contrôlé. Chaque nom y est résolu, chaque valeur a son type, et chaque
//! règle générique a une copie par type employé. L'interpréteur, la traduction vers le bytecode
//! et la production de code natif partent tous de cette forme.

use std::rc::Rc;

use super::library::{FOLDER, Primitive};
use super::syntax::{Operator, Place};
use super::types::{Ty, Types, Variant};

#[derive(Clone, Debug)]
pub struct Program {
    pub(crate) types: Types,
    /// Variantes de chaque type, d'après son numéro. Une forme en a une.
    pub(crate) members: Vec<Vec<Variant>>,
    /// Chemin de chaque fichier dans la racine, le fichier principal en premier.
    pub(crate) files: Vec<String>,
    pub(crate) rules: Vec<Rule>,
    /// Constantes qui ne tiennent pas dans un nombre ou un texte : listes, formes et cas.
    pub(crate) constants: Vec<Expression>,
    /// Instructions du fichier principal.
    pub(crate) script: Rule,
}

impl Program {
    /// Vrai pour un endroit de la bibliothèque, que personne ne voit : un module du langage, ou
    /// `library.nova`, dont le rang suit celui du dernier fichier du programme.
    pub(crate) fn is_library(&self, place: Place) -> bool {
        let path = self.files.get(usize::from(place.position.file));
        self.is_common(place)
            || place.position.file > 0 && path.is_some_and(|path| path.starts_with(FOLDER))
    }

    /// Vrai pour un endroit de `library.nova`, dont les règles sont toutes petites.
    pub(crate) fn is_common(&self, place: Place) -> bool {
        usize::from(place.position.file) >= self.files.len()
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Rule {
    pub name: Rc<str>,
    pub place: Place,
    /// Vrai si la première valeur reçue est changée sur place.
    pub is_state: bool,
    /// Les premières variables sont les valeurs reçues, dans l'ordre de l'appel.
    pub parameters: usize,
    pub locals: Vec<Local>,
    pub result: Ty,
    pub body: Vec<Statement>,
    /// Vrai si elle peut finir par s'appeler elle-même.
    pub is_recursive: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Local {
    pub name: Rc<str>,
    pub ty: Ty,
    pub role: Role,
}

/// D'où vient la valeur d'une variable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    /// Elle appartient à la règle, qui peut la changer si elle est `state`.
    Owned { is_state: bool },
    /// Elle est lue là où elle se trouve : valeur reçue, élément parcouru ou contenu examiné.
    View,
    /// Elle est changée là où elle se trouve.
    Exclusive,
}

#[derive(Clone, Debug)]
pub(crate) enum Statement {
    Declare {
        local: usize,
        value: Expression,
    },
    Change {
        /// Une variable, puis ses champs et ses cases.
        target: Expression,
        value: Expression,
    },
    Evaluate(Expression),
    Give {
        value: Option<Expression>,
    },
    When {
        branches: Vec<(Expression, Vec<Statement>)>,
        otherwise: Vec<Statement>,
    },
    While {
        condition: Expression,
        body: Vec<Statement>,
        place: Place,
    },
    Each(Box<Each>),
    Inspect(Box<Inspect>),
    Stop,
    Skip,
}

#[derive(Clone, Debug)]
pub(crate) struct Each {
    pub source: Expression,
    /// Vrai si le corps change les éléments sur place.
    pub is_state: bool,
    /// Vrai si le corps change la variable parcourue : le parcours garde alors la première.
    pub is_snapshot: bool,
    /// La valeur, puis son rang. Pour un dictionnaire, la clé, puis la valeur.
    pub locals: [Option<usize>; 2],
    pub body: Vec<Statement>,
    pub place: Place,
}

#[derive(Clone, Debug)]
pub(crate) struct Inspect {
    pub subject: Expression,
    /// Vrai si un cas change la variable examinée : son contenu est alors copié avant.
    pub is_snapshot: bool,
    pub cases: Vec<Case>,
    /// Absent si les cas suffisent.
    pub otherwise: Option<Vec<Statement>>,
}

#[derive(Clone, Debug)]
pub(crate) struct Case {
    pub pattern: Pattern,
    pub body: Vec<Statement>,
}

#[derive(Clone, Debug)]
pub(crate) enum Pattern {
    /// Rang de la variante, puis la variable qui reçoit chacune de ses valeurs.
    Variant(usize, Vec<Option<usize>>),
    /// Constantes, ou intervalles dont les deux bornes sont comprises.
    Values(Vec<(Expression, Expression)>),
}

#[derive(Clone, Debug)]
pub(crate) struct Expression {
    pub kind: Kind,
    pub ty: Ty,
    /// Opérateur, crochet ou opération, là où une erreur d'exécution est signalée.
    pub place: Place,
}

#[derive(Clone, Debug)]
pub(crate) enum Kind {
    /// Entier de n'importe quelle largeur.
    Integer(i64),
    Real(f64),
    Boolean(bool),
    Text(Rc<str>),
    /// Rang d'une constante du programme.
    Constant(usize),
    Local(usize),
    Field(Box<Expression>, usize),
    Index(Box<Expression>, Box<Expression>),
    Measure(Measure, Box<Expression>),
    Negate(Box<Expression>),
    Not(Box<Expression>),
    /// `and` et `or` ne calculent leur droite que si elle décide.
    Calculate(Operator, Box<Expression>, Box<Expression>),
    /// Condition, valeur si elle est vraie, valeur sinon.
    Choose(Box<[Expression; 3]>),
    /// Premier entier, dernier entier, et si ce dernier est compris.
    Range(Box<Expression>, Box<Expression>, bool),
    /// Rang de la règle, puis ce qu'elle reçoit.
    Call(usize, Vec<Expression>),
    /// Appel d'une action reçue par la règle.
    Invoke(usize, Vec<Expression>),
    Primitive(Primitive, Vec<Expression>),
    List(Vec<Expression>),
    /// Collection vide.
    Empty,
    /// Dictionnaire, ensemble ou file : ses valeurs dans l'ordre, une clé avant ce qu'elle désigne.
    Filled(Vec<Expression>),
    /// Chaque champ d'une forme, dans l'ordre où il est écrit.
    Record(Vec<(usize, Expression)>),
    With(Box<Expression>, Vec<(usize, Expression)>),
    Variant(usize, Vec<Expression>),
    /// Valeur d'une réussite. Un échec est rendu à l'appelant.
    Try(Box<Expression>),
    /// Valeurs mises bout à bout dans un texte.
    Join(Vec<Expression>),
    /// Règle donnée comme action.
    Rule(usize),
    /// Action reçue, transmise telle quelle.
    Action(usize),
    /// Action écrite sur place : ses variables, puis son calcul.
    Lambda(Vec<usize>, Box<Expression>),
}

/// Mesure écrite après un point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Measure {
    Length,
    Bytes,
    Characters,
}

impl Expression {
    /// Variable d'où part cet endroit, puis les champs jusqu'à la première case.
    pub(crate) fn path(&self) -> Option<(usize, Vec<usize>)> {
        match &self.kind {
            Kind::Local(local) => Some((*local, Vec::new())),
            Kind::Field(base, field) => {
                let (local, mut fields) = base.path()?;
                if base.is_direct() {
                    fields.push(*field);
                }
                Some((local, fields))
            }
            Kind::Index(base, _) => base.path(),
            _ => None,
        }
    }

    /// Vrai si ces deux calculs désignent sûrement le même endroit : une variable, ses champs, et
    /// ses cases quand leur indice est lui-même un endroit ou s'écrit en toutes lettres.
    pub(crate) fn is_same_place(&self, other: &Expression) -> bool {
        match (&self.kind, &other.kind) {
            (Kind::Local(one), Kind::Local(two)) => one == two,
            (Kind::Field(one, field), Kind::Field(two, rank)) => {
                field == rank && one.is_same_place(two)
            }
            (Kind::Index(one, key), Kind::Index(two, rank)) => {
                let is_same_key = match (&key.kind, &rank.kind) {
                    (Kind::Integer(one), Kind::Integer(two)) => one == two,
                    (Kind::Text(one), Kind::Text(two)) => one == two,
                    _ => key.is_same_place(rank),
                };
                is_same_key && one.is_same_place(two)
            }
            _ => false,
        }
    }

    /// Vrai si aucun indice ne sépare cet endroit de sa variable.
    fn is_direct(&self) -> bool {
        match &self.kind {
            Kind::Local(_) => true,
            Kind::Field(base, _) => base.is_direct(),
            _ => false,
        }
    }

    /// Calculs dont celui-ci dépend directement, dans l'ordre où ils se font.
    pub(crate) fn operands(&self) -> Vec<&Expression> {
        match &self.kind {
            Kind::Integer(_)
            | Kind::Real(_)
            | Kind::Boolean(_)
            | Kind::Text(_)
            | Kind::Constant(_)
            | Kind::Local(_)
            | Kind::Empty
            | Kind::Rule(_)
            | Kind::Action(_) => Vec::new(),
            Kind::Field(one, _)
            | Kind::Measure(_, one)
            | Kind::Negate(one)
            | Kind::Not(one)
            | Kind::Try(one)
            | Kind::Lambda(_, one) => vec![one],
            Kind::Index(left, right)
            | Kind::Calculate(_, left, right)
            | Kind::Range(left, right, _) => vec![left, right],
            Kind::Choose(parts) => parts.iter().collect(),
            Kind::Call(_, parts)
            | Kind::Invoke(_, parts)
            | Kind::Primitive(_, parts)
            | Kind::List(parts)
            | Kind::Filled(parts)
            | Kind::Variant(_, parts)
            | Kind::Join(parts) => parts.iter().collect(),
            Kind::Record(fields) => fields.iter().map(|(_, value)| value).collect(),
            Kind::With(base, fields) => {
                let fields = fields.iter().map(|(_, value)| value);
                [&**base].into_iter().chain(fields).collect()
            }
        }
    }
}

impl Rule {
    /// Règles que celle-ci appelle ou donne comme action, avec leurs répétitions.
    pub(crate) fn called(&self) -> Vec<usize> {
        let mut called = Vec::new();
        for statement in &self.body {
            statement.visit(&mut |value| match value.kind {
                Kind::Call(rule, _) | Kind::Rule(rule) => called.push(rule),
                _ => {}
            });
        }
        called
    }
}

impl Statement {
    /// Présente chaque calcul, de l'extérieur vers l'intérieur.
    pub(crate) fn visit(&self, see: &mut impl FnMut(&Expression)) {
        let block = |body: &[Statement], see: &mut _| {
            for statement in body {
                statement.visit(see);
            }
        };
        match self {
            Statement::Change { target, value } => {
                target.visit(see);
                value.visit(see);
            }
            Statement::Declare { value, .. }
            | Statement::Evaluate(value)
            | Statement::Give { value: Some(value) } => value.visit(see),
            Statement::Give { value: None } | Statement::Stop | Statement::Skip => {}
            Statement::When {
                branches,
                otherwise,
            } => {
                for (condition, body) in branches {
                    condition.visit(see);
                    block(body, see);
                }
                block(otherwise, see);
            }
            Statement::While {
                condition, body, ..
            } => {
                condition.visit(see);
                block(body, see);
            }
            Statement::Each(each) => {
                each.source.visit(see);
                block(&each.body, see);
            }
            Statement::Inspect(inspect) => {
                inspect.subject.visit(see);
                for case in &inspect.cases {
                    block(&case.body, see);
                }
                block(inspect.otherwise.as_deref().unwrap_or_default(), see);
            }
        }
    }
}

impl Expression {
    pub(crate) fn visit(&self, see: &mut impl FnMut(&Expression)) {
        see(self);
        for operand in self.operands() {
            operand.visit(see);
        }
    }
}
