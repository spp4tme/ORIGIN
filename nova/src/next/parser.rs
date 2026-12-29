//! Des jetons à l'arbre, pour l'édition moderne. La grammaire est dans `docs/NOVA-NEXT.md`.
//!
//! Aucune décision ne dépend d'un nom déclaré ailleurs. Une ligne se reconnaît à ses propres
//! mots : `is`, `becomes` ou `gives` hors de toute parenthèse. Après une faute, l'analyse
//! reprend à la ligne suivante.

use std::rc::Rc;

use super::lexer::{Kind, MAX_ERRORS, Part, Token, unescape};
use super::syntax::*;
use crate::diagnostic::{Code, Diagnostic};
use crate::parser::MAX_NESTING;

/// Opérations, étapes, valeurs ou accès qui se suivent sans parenthèses.
const MAX_SERIES: usize = 1000;

/// Une faute déjà notée.
#[derive(Debug)]
struct Failed;

type Parsed<T> = Result<T, Failed>;

/// Un fichier qui commence par `nova next`, ou ses fautes dans l'ordre du source.
pub(crate) fn parse(tokens: &[Token<'_>]) -> Result<Unit, Vec<Diagnostic>> {
    parse_with_calls(tokens).map(|(unit, _)| unit)
}

/// De même, avec le rang de chaque « : » qui commence une instruction. Les autres « : » en début
/// de ligne prolongent la ligne précédente.
pub(super) fn parse_with_calls(
    tokens: &[Token<'_>],
) -> Result<(Unit, Vec<usize>), Vec<Diagnostic>> {
    let mut parser = Parser::new(tokens, 0);
    let unit = parser.unit();
    if parser.errors.is_empty() {
        Ok((unit, parser.calls))
    } else {
        Err(parser.errors)
    }
}

/// Vrai si la ligne qui commence à ce jeton déclare une règle.
pub(super) fn is_rule(tokens: &[Token<'_>], at: usize) -> bool {
    Parser::new(tokens, at).is_rule_at(at)
}

/// Opérateurs par priorité, de la plus faible à la plus forte. `not` se place après `and`.
const LEVELS: [&[Operator]; 5] = [
    &[Operator::Or],
    &[Operator::And],
    &[
        Operator::Equal,
        Operator::Different,
        Operator::Less,
        Operator::AtMost,
        Operator::More,
        Operator::AtLeast,
    ],
    &[Operator::Add, Operator::Subtract],
    &[Operator::Multiply, Operator::Divide, Operator::Remainder],
];
const COMPARISONS: usize = 2;

struct Parser<'t, 's> {
    tokens: &'t [Token<'s>],
    at: usize,
    /// Blocs, parenthèses et crochets ouverts.
    depth: usize,
    errors: Vec<Diagnostic>,
    /// Vrai après une faute qui empêche de lire la suite.
    is_abandoned: bool,
    /// Rang de chaque « : » qui commence une instruction.
    calls: Vec<usize>,
}

impl Token<'_> {
    fn place(&self) -> Place {
        Place {
            position: self.position,
            width: self.width,
        }
    }

    /// Vrai si une valeur peut commencer ici.
    fn starts_value(&self) -> bool {
        match self.kind {
            Kind::Fixed(word) => matches!(word, "(" | "[" | "-" | "not" | "true" | "false"),
            Kind::Text(_, part) => matches!(part, Part::Whole | Part::Start),
            Kind::Integer(_) | Kind::Real(_) | Kind::Name(_) | Kind::TypeName(_) => true,
            Kind::NewLine | Kind::End => false,
        }
    }
}

impl<'t, 's> Parser<'t, 's> {
    fn new(tokens: &'t [Token<'s>], at: usize) -> Self {
        Parser {
            tokens,
            at,
            depth: 0,
            errors: Vec::new(),
            is_abandoned: false,
            calls: Vec::new(),
        }
    }

    fn peek(&self) -> Token<'s> {
        self.peek_at(0)
    }

    fn peek_at(&self, distance: usize) -> Token<'s> {
        self.tokens[(self.at + distance).min(self.tokens.len() - 1)]
    }

    fn advance(&mut self) -> Token<'s> {
        let token = self.peek();
        if token.kind != Kind::End {
            self.at += 1;
        }
        token
    }

    fn next_is(&self, word: &str) -> bool {
        self.peek().is(word)
    }

    fn accept(&mut self, word: &str) -> Option<Place> {
        self.next_is(word).then(|| self.advance().place())
    }

    /// Du début donné au dernier jeton lu, s'ils sont sur la même ligne.
    fn since(&self, first: Token<'_>) -> Place {
        let last = self.tokens[self.at.saturating_sub(1)];
        let mut place = first.place();
        if last.position.line == first.position.line {
            place.width = last.position.column + last.width - first.position.column;
        }
        place
    }

    fn fail(&mut self, error: Diagnostic) -> Failed {
        if !self.is_abandoned && self.errors.len() < MAX_ERRORS {
            self.errors.push(error);
        }
        Failed
    }

    /// Refuse le jeton rencontré.
    fn unexpected<T>(&mut self, code: Code, expected: &str, help: &str) -> Parsed<T> {
        let token = self.peek();
        let message = format!("{expected}, trouvé {}", token.kind);
        let mut error = token.place().error(code, message);
        if !help.is_empty() {
            error = error.with_help(help);
        }
        Err(self.fail(error))
    }

    fn expect(&mut self, word: &str, help: &str) -> Parsed<Place> {
        match self.accept(word) {
            Some(place) => Ok(place),
            None => self.unexpected(Code::MissingSymbol, &format!("« {word} » attendu"), help),
        }
    }

    fn skip_line(&mut self) {
        while !matches!(self.advance().kind, Kind::NewLine | Kind::End) {}
    }

    fn end_line(&mut self) -> Parsed<()> {
        let token = self.peek();
        if matches!(token.kind, Kind::NewLine | Kind::End) {
            self.advance();
            return Ok(());
        }
        let previous = self.tokens[self.at.saturating_sub(1)].kind;
        let help = match (previous, token.kind) {
            (_, Kind::Fixed("=")) => {
                "pour donner une valeur, écrivez « x is 5 » ou « x becomes 5 »"
            }
            (_, Kind::Fixed("gives")) => {
                "une règle s'écrit comme : rounds int : points rate int gives int"
            }
            (_, Kind::Fixed("when")) => {
                "une valeur au choix s'écrit : a when condition else b. Un bloc when va à la ligne"
            }
            (_, Kind::Fixed(")" | "]")) => "retirez ce signe, ou ouvrez-le avant",
            (_, Kind::Fixed(",")) => {
                "une étape prend plusieurs valeurs : x : operation a, b. Sinon, une par ligne"
            }
            (Kind::Name(_), _) if token.starts_value() => {
                "une opération suit sa valeur : x : operation. Une variante et sa valeur se \
                 mettent entre parenthèses, comme (ok 5)"
            }
            _ => "une instruction par ligne",
        };
        self.unexpected(Code::MissingSymbol, "fin de ligne attendue", help)
    }

    fn end_line_or_skip(&mut self) {
        if self.end_line().is_err() {
            self.skip_line();
        }
    }

    /// Mots de la ligne, hors de toute parenthèse, à partir de ce jeton.
    fn line_from(&self, at: usize) -> Vec<&'static str> {
        let line = self.tokens[at.min(self.tokens.len())..].iter();
        let line = line.take_while(|token| !matches!(token.kind, Kind::NewLine | Kind::End));
        let mut depth = 0_usize;
        let words = line.filter_map(move |token| {
            let Kind::Fixed(word) = token.kind else {
                return None;
            };
            match word {
                "(" | "[" => depth += 1,
                ")" | "]" => depth = depth.saturating_sub(1),
                _ if depth == 0 => return Some(word),
                _ => {}
            }
            None
        });
        words.collect()
    }

    /// Vrai si cette ligne commence une règle : une valeur et son type, « : », puis `gives`.
    fn is_rule_at(&self, at: usize) -> bool {
        let words = self.line_from(at).into_iter();
        let mut words = words.skip_while(|word| matches!(*word, "state" | "of" | "," | "."));
        words.next() == Some(":") && words.any(|word| word == "gives")
    }

    fn starts_declaration(&self) -> bool {
        let declares = ["bring", "constant", "shape", "choice"];
        declares.iter().any(|word| self.next_is(word)) || self.is_rule_at(self.at)
    }

    // --- Fichier et déclarations ---

    fn unit(&mut self) -> Unit {
        let mut unit = Unit::default();
        self.skip_line();
        while self.peek().kind != Kind::End {
            let first = self.peek();
            if !self.starts_declaration() {
                if let Ok(statement) = self.statement() {
                    unit.script.push(statement);
                }
                continue;
            }
            let has_declared =
                unit.constants.len() + unit.shapes.len() + unit.choices.len() + unit.rules.len()
                    > 0;
            let help = match first.kind {
                Kind::Fixed("bring") if has_declared || !unit.script.is_empty() => {
                    Some("les lignes bring viennent en premier, juste après « nova next »")
                }
                _ if !unit.script.is_empty() => Some(
                    "déclarez formes, choix, constantes et règles avant la première instruction",
                ),
                _ => None,
            };
            if let Some(help) = help {
                let error = first
                    .place()
                    .error(Code::MisplacedWord, "déclaration mal placée");
                self.fail(error.with_help(help));
            }
            let declared = match first.kind {
                Kind::Fixed("bring") if matches!(self.peek_at(1).kind, Kind::Text(..)) => {
                    self.embed().map(|one| unit.embeds.push(one))
                }
                Kind::Fixed("bring") => self.bring().map(|one| unit.brings.push(one)),
                Kind::Fixed("constant") => self.constant().map(|one| unit.constants.push(one)),
                Kind::Fixed("shape") => self.shape().map(|one| unit.shapes.push(one)),
                Kind::Fixed("choice") => self.choice().map(|one| unit.choices.push(one)),
                _ => self.rule().map(|one| unit.rules.push(one)),
            };
            if declared.is_err() {
                self.skip_line();
            }
        }
        unit
    }

    fn bring(&mut self) -> Parsed<Bring> {
        self.advance();
        let mut path = vec![self.name("nom de module attendu")?];
        while self.accept(".").is_some() {
            path.push(self.name("nom de module attendu")?);
        }
        self.end_line()?;
        Ok(Bring { path })
    }

    /// `bring "page.html" as page`.
    fn embed(&mut self) -> Parsed<Embed> {
        self.advance();
        let token = self.peek();
        let Kind::Text(written, Part::Whole) = token.kind else {
            let help = "le nom d'un fichier embarqué est connu d'avance, sans accolades";
            return self.unexpected(Code::ExpectedName, "nom de fichier attendu", help);
        };
        self.advance();
        if self.peek().kind != Kind::Name("as") {
            let help = "donnez un nom à ce contenu, comme : bring \"page.html\" as page";
            return self.unexpected(Code::MissingSymbol, "« as » attendu", help);
        }
        self.advance();
        let name = self.name("nom de constante attendu")?;
        self.end_line()?;
        Ok(Embed {
            path: Rc::from(unescape(written)),
            place: token.place(),
            name,
        })
    }

    fn constant(&mut self) -> Parsed<Constant> {
        self.advance();
        let name = self.name("nom de constante attendu")?;
        let kind = self.annotation()?;
        self.expect("is", "une constante s'écrit : constant limit is 100")?;
        let value = self.expression(true)?;
        self.end_line()?;
        Ok(Constant { name, kind, value })
    }

    /// Type écrit entre un nom et `is`, s'il y en a un.
    fn annotation(&mut self) -> Parsed<Option<Type>> {
        if self.next_is("is") {
            return Ok(None);
        }
        self.type_name().map(Some)
    }

    fn shape(&mut self) -> Parsed<Shape> {
        let opening = self.advance().place();
        let name = self.declared_type()?;
        let parameters = self.type_parameters()?;
        self.end_line()?;
        let known_errors = self.errors.len();
        let mut fields = Vec::new();
        while !self.closes_declaration() {
            let field = self
                .field()
                .and_then(|field| self.end_line().map(|()| field));
            match field {
                Ok(field) => fields.push(field),
                Err(Failed) => self.skip_line(),
            }
        }
        self.close(opening, "shape");
        if fields.is_empty() && self.errors.len() == known_errors {
            let error = name
                .place
                .error(Code::ExpectedName, "une forme a au moins un champ");
            return Err(self.fail(error.with_help("écrivez un champ par ligne, comme : x int")));
        }
        Ok(Shape {
            name,
            parameters,
            fields,
        })
    }

    fn choice(&mut self) -> Parsed<Choice> {
        let opening = self.advance().place();
        let name = self.declared_type()?;
        let parameters = self.type_parameters()?;
        self.end_line()?;
        let known_errors = self.errors.len();
        let mut variants = Vec::new();
        while !self.closes_declaration() {
            match self.variant_declaration() {
                Ok(variant) => variants.push(variant),
                Err(Failed) => self.skip_line(),
            }
        }
        self.close(opening, "choice");
        if variants.is_empty() && self.errors.len() == known_errors {
            let error = name
                .place
                .error(Code::ExpectedName, "un choix a au moins une variante");
            let help = "écrivez une variante par ligne, comme : moved x int, y int";
            return Err(self.fail(error.with_help(help)));
        }
        Ok(Choice {
            name,
            parameters,
            variants,
        })
    }

    fn variant_declaration(&mut self) -> Parsed<Variant> {
        let name = self.name("nom de variante attendu")?;
        let mut fields = Vec::new();
        if !matches!(self.peek().kind, Kind::NewLine | Kind::End) {
            fields.push(self.variant_field()?);
            while self.accept(",").is_some() {
                fields.push(self.variant_field()?);
            }
        }
        self.end_line()?;
        Ok(Variant { name, fields })
    }

    /// Champ d'une variante, dont le nom est facile à oublier.
    fn variant_field(&mut self) -> Parsed<Field> {
        let (word, next) = (self.peek(), self.peek_at(1));
        let is_alone = matches!(next.kind, Kind::NewLine | Kind::End);
        if matches!(word.kind, Kind::Name(_)) && (is_alone || next.is(",") || next.is("of")) {
            let error = word
                .place()
                .error(Code::ExpectedName, "cette valeur n'a pas de nom");
            let help = "chaque valeur d'une variante a un nom, puis un type : moved x int, y int";
            return Err(self.fail(error.with_help(help)));
        }
        self.field()
    }

    fn field(&mut self) -> Parsed<Field> {
        let name = self.name("nom de champ attendu")?;
        let kind = self.type_name()?;
        Ok(Field { name, kind })
    }

    fn closes_declaration(&self) -> bool {
        self.next_is("end") || self.peek().kind == Kind::End || self.starts_declaration()
    }

    fn type_parameters(&mut self) -> Parsed<Vec<Word>> {
        let mut names = Vec::new();
        if self.accept("of").is_some() {
            names.push(self.declared_type()?);
            while self.accept(",").is_some() {
                names.push(self.declared_type()?);
            }
        }
        Ok(names)
    }

    fn rule(&mut self) -> Parsed<Rule> {
        let opening = self.peek().place();
        let receiver = if self.next_is(":") {
            None
        } else {
            Some(self.parameter()?)
        };
        self.expect(
            ":",
            "une règle s'écrit : rounds int : points rate int gives int",
        )?;
        let name = self.name("nom d'opération attendu")?;
        let mut parameters = Vec::new();
        if !self.next_is("gives") {
            parameters.push(self.parameter()?);
            while self.accept(",").is_some() {
                parameters.push(self.parameter()?);
            }
        }
        for parameter in parameters.iter().filter(|parameter| parameter.is_state) {
            let message = "« state » ne vaut que pour la valeur écrite avant « : »";
            let error = parameter.name.place.error(Code::MisplacedWord, message);
            self.fail(error.with_help("les autres valeurs sont lues sans être changées"));
        }
        self.expect(
            "gives",
            "le type du résultat suit gives, ou nothing s'il n'y en a pas",
        )?;
        let result = match self.peek().kind {
            Kind::Name("nothing") => {
                self.advance();
                None
            }
            _ => Some(self.type_name()?),
        };
        self.end_line()?;
        let body = self.block();
        let end = self.close(opening, &name.text);
        Ok(Rule {
            receiver,
            name,
            parameters,
            result,
            body,
            end,
        })
    }

    fn parameter(&mut self) -> Parsed<Parameter> {
        let is_state = self.accept("state").is_some();
        let name = self.name("nom de valeur attendu")?;
        let kind = self.type_name()?;
        Ok(Parameter {
            is_state,
            name,
            kind,
        })
    }

    // --- Noms et types ---

    /// Nom qui commence par une minuscule.
    fn name(&mut self, expected: &str) -> Parsed<Word> {
        let token = self.peek();
        match token.kind {
            Kind::Name(name) => {
                self.advance();
                Ok(word(name, token))
            }
            Kind::TypeName(_) => {
                let help = "une majuscule annonce une forme, un choix ou un type au choix";
                self.unexpected(Code::ExpectedName, expected, help)
            }
            Kind::Fixed(fixed) if fixed.starts_with(|c: char| c.is_ascii_lowercase()) => {
                let help = "ce mot a déjà un rôle dans NOVA, choisissez-en un autre";
                self.unexpected(Code::ExpectedName, expected, help)
            }
            _ => self.unexpected(Code::ExpectedName, expected, ""),
        }
    }

    /// Nom de forme, de choix ou de type au choix, là où il est déclaré.
    fn declared_type(&mut self) -> Parsed<Word> {
        let token = self.peek();
        if let Kind::TypeName(name) = token.kind {
            self.advance();
            return Ok(word(name, token));
        }
        let help = "ce nom commence par une majuscule, comme Body";
        self.unexpected(Code::ExpectedName, "nom de type attendu", help)
    }

    fn type_name(&mut self) -> Parsed<Type> {
        let first = self.peek();
        let kind = match (first.kind, self.peek_at(1).kind) {
            (Kind::Fixed("("), _) => self.nested(Self::action_type)?,
            (Kind::Name("any"), Kind::TypeName(name)) => {
                self.advance();
                TypeKind::Any(word(name, self.advance()))
            }
            (Kind::Name(module), Kind::Fixed(".")) => {
                let module = word(module, self.advance());
                self.advance();
                let name = self.declared_type()?;
                self.named_type(Some(module), name)?
            }
            (Kind::Name(name) | Kind::TypeName(name), _) => {
                self.advance();
                self.named_type(None, word(name, first))?
            }
            _ => {
                let help = "les types sont int, real, bool, text, list of int, ou une forme";
                return self.unexpected(Code::ExpectedType, "type attendu", help);
            }
        };
        Ok(Type {
            kind,
            place: self.since(first),
        })
    }

    fn named_type(&mut self, module: Option<Word>, name: Word) -> Parsed<TypeKind> {
        let mut arguments = Vec::new();
        if self.accept("of").is_some() {
            let is_group = self.next_is("(") && !self.words_in_group().contains(&"gives");
            if is_group {
                self.advance();
                arguments.push(self.nested(Self::type_name)?);
                while self.accept(",").is_some() {
                    arguments.push(self.nested(Self::type_name)?);
                }
                self.expect(")", "")?;
            } else {
                arguments.push(self.nested(Self::type_name)?);
                if matches!(&*name.text, "map" | "outcome") {
                    let help = "ce type en demande deux, comme : map of text, int";
                    self.expect(",", help)?;
                    arguments.push(self.nested(Self::type_name)?);
                }
            }
        }
        Ok(TypeKind::Named {
            module,
            name,
            arguments,
        })
    }

    /// Mots du groupe qui s'ouvre ici, sans ceux des groupes qu'il contient.
    fn words_in_group(&self) -> Vec<&'static str> {
        let mut depth = 0_usize;
        let mut words = Vec::new();
        for token in &self.tokens[self.at..] {
            match token.kind {
                Kind::Fixed("(" | "[") => depth += 1,
                Kind::Fixed(")" | "]") => depth -= 1,
                Kind::Fixed(word) if depth == 1 => words.push(word),
                Kind::NewLine | Kind::End => break,
                _ => {}
            }
            if depth == 0 {
                break;
            }
        }
        words
    }

    /// `(int, int gives bool)`.
    fn action_type(&mut self) -> Parsed<TypeKind> {
        self.advance();
        let mut parameters = Vec::new();
        if !self.next_is("gives") {
            parameters.push(self.type_name()?);
            while self.accept(",").is_some() {
                parameters.push(self.type_name()?);
            }
        }
        self.expect("gives", "une action s'écrit : (int gives bool)")?;
        let result = match self.peek().kind {
            Kind::Name("nothing") => {
                self.advance();
                None
            }
            _ => Some(Box::new(self.type_name()?)),
        };
        self.expect(")", "")?;
        Ok(TypeKind::Action { parameters, result })
    }

    /// Lit une construction un cran plus bas.
    fn nested<T>(&mut self, read: impl FnOnce(&mut Self) -> Parsed<T>) -> Parsed<T> {
        if self.depth == MAX_NESTING {
            let message = format!("plus de {MAX_NESTING} blocs ou parenthèses imbriqués");
            let error = self.peek().place().error(Code::NestingTooDeep, message);
            let error =
                error.with_help("donnez un nom à une partie du calcul, ou une règle au bloc");
            self.fail(error);
            // Lire la suite ne montrerait que les conséquences de cette faute.
            self.is_abandoned = true;
            self.at = self.tokens.len() - 1;
            return Err(Failed);
        }
        self.depth += 1;
        let result = read(self);
        self.depth -= 1;
        result
    }

    // --- Blocs et instructions ---

    /// Instructions jusqu'à un mot qui ferme ou partage un bloc.
    fn block(&mut self) -> Vec<Statement> {
        let read = |parser: &mut Self| {
            let mut statements = Vec::new();
            loop {
                let is_over = matches!(parser.peek().kind, Kind::End)
                    || ["end", "else", "case"]
                        .iter()
                        .any(|word| parser.next_is(word))
                    || parser.starts_declaration();
                if is_over {
                    return Ok(statements);
                }
                if let Ok(statement) = parser.statement() {
                    statements.push(statement);
                }
            }
        };
        self.nested(read).unwrap_or_default()
    }

    /// Le `end` d'un bloc. S'il manque, la suite est lue comme s'il était là.
    fn close(&mut self, opening: Place, name: &str) -> Place {
        loop {
            let token = self.peek();
            match token.kind {
                Kind::Fixed("end") => {
                    let place = self.advance().place();
                    self.end_line_or_skip();
                    return place;
                }
                Kind::Fixed(word @ ("else" | "case")) => {
                    let line = opening.position.line;
                    let message = format!("« {word} » ne suit pas « {name} », ligne {line}");
                    let error = token.place().error(Code::MisplacedWord, message);
                    self.fail(error);
                    self.skip_line();
                    self.block();
                }
                _ => {
                    let line = opening.position.line;
                    let message = format!("« end » manquant pour « {name} », ligne {line}");
                    let place = token.place();
                    let is_known = self.errors.last().is_some_and(|last| {
                        last.position == place.position && last.message.starts_with("« end »")
                    });
                    if !is_known {
                        let error = place.error(Code::MissingSymbol, message);
                        self.fail(error.with_help("chaque bloc se ferme par « end »"));
                    }
                    return place;
                }
            }
        }
    }

    /// Une expression, puis la fin de sa ligne. Le bloc qui suit est lu même si elle est fausse.
    fn heading(&mut self) -> Expression {
        let place = self.peek().place();
        let value = self.expression(true);
        let value = value.and_then(|value| self.end_line().map(|()| value));
        value.unwrap_or_else(|Failed| {
            self.skip_line();
            placeholder(place)
        })
    }

    /// Une instruction et sa fin de ligne. Après une faute, passe la ligne.
    fn statement(&mut self) -> Parsed<Statement> {
        let first = self.peek();
        if first.is(":") {
            self.calls.push(self.at);
        }
        let kind = match first.kind {
            Kind::Fixed("when") => Ok(self.when()),
            Kind::Fixed("while") => {
                self.advance();
                let condition = self.heading();
                let body = self.block();
                self.close(first.place(), "while");
                Ok(StatementKind::While { condition, body })
            }
            Kind::Fixed("each") => self.each(),
            Kind::Fixed("inspect") => Ok(self.inspect()),
            _ => self.line().and_then(|kind| self.end_line().map(|()| kind)),
        };
        match kind {
            Ok(kind) => {
                let place = match &kind {
                    StatementKind::Evaluate(value) => value.place,
                    _ => first.place(),
                };
                Ok(Statement { kind, place })
            }
            Err(Failed) => {
                self.skip_line();
                Err(Failed)
            }
        }
    }

    /// Instruction qui tient sur une ligne.
    fn line(&mut self) -> Parsed<StatementKind> {
        let first = self.peek();
        match first.kind {
            Kind::Fixed("give") => {
                self.advance();
                let is_alone = matches!(self.peek().kind, Kind::NewLine | Kind::End);
                let value = (!is_alone).then(|| self.expression(true));
                value.transpose().map(StatementKind::Give)
            }
            Kind::Fixed("stop") => {
                self.advance();
                Ok(StatementKind::Stop)
            }
            Kind::Fixed("skip") => {
                self.advance();
                Ok(StatementKind::Skip)
            }
            Kind::Fixed("state") => {
                self.advance();
                self.declare(true)
            }
            Kind::Fixed(word @ ("end" | "else" | "case")) => {
                let message = format!("« {word} » sans bloc auquel appartenir");
                let error = first.place().error(Code::MisplacedWord, message);
                Err(self.fail(error.with_help("retirez ce mot, ou ouvrez son bloc avant")))
            }
            _ => match self.changing_word() {
                Some("is") => self.declare(false),
                Some(_) => {
                    let target = self.accessed()?;
                    let help = "seul un nom, un champ ou une case peut changer de valeur";
                    self.expect("becomes", help)?;
                    let value = self.expression(true)?;
                    Ok(StatementKind::Change { target, value })
                }
                None => self.expression(true).map(StatementKind::Evaluate),
            },
        }
    }

    /// Mot qui dit ce que fait cette ligne d'un nom, s'il y en a un.
    fn changing_word(&self) -> Option<&'static str> {
        let words = self.line_from(self.at);
        words
            .into_iter()
            .find(|word| matches!(*word, "is" | "becomes"))
    }

    fn declare(&mut self, is_state: bool) -> Parsed<StatementKind> {
        let name = self.name("nom de variable attendu")?;
        let kind = self.annotation()?;
        self.expect("is", "une valeur se nomme ainsi : total is 5")?;
        let value = self.expression(true)?;
        Ok(StatementKind::Declare {
            is_state,
            name,
            kind,
            value,
        })
    }

    fn when(&mut self) -> StatementKind {
        let opening = self.advance().place();
        let mut branches = vec![(self.heading(), self.block())];
        let mut otherwise = None;
        while otherwise.is_none() && self.accept("else").is_some() {
            if self.accept("when").is_some() {
                branches.push((self.heading(), self.block()));
            } else {
                self.end_line_or_skip();
                otherwise = Some(self.block());
            }
        }
        self.close(opening, "when");
        StatementKind::When {
            branches,
            otherwise,
        }
    }

    fn each(&mut self) -> Parsed<StatementKind> {
        let opening = self.advance().place();
        let is_state = self.accept("state").is_some();
        let names = self.binders().and_then(|names| {
            self.expect("in", "un parcours s'écrit : each value in values")?;
            Ok(names)
        });
        let (names, source) = match names {
            Ok(names) => (names, self.heading()),
            Err(Failed) => {
                self.skip_line();
                (Vec::new(), placeholder(opening))
            }
        };
        let body = self.block();
        self.close(opening, "each");
        Ok(StatementKind::Each {
            is_state,
            names,
            source,
            body,
        })
    }

    /// Noms séparés par des virgules. `_` ne nomme rien.
    fn binders(&mut self) -> Parsed<Vec<Option<Word>>> {
        let mut names = Vec::new();
        loop {
            names.push(match self.accept("_") {
                Some(_) => None,
                None => Some(self.name("nom de valeur attendu")?),
            });
            if self.accept(",").is_none() {
                return Ok(names);
            }
        }
    }

    fn inspect(&mut self) -> StatementKind {
        let opening = self.advance().place();
        let subject = self.heading();
        if !self.next_is("case") && !self.next_is("end") && !self.next_is("else") {
            let help = "après inspect, chaque réponse possible a sa ligne case";
            let _ = self.unexpected::<()>(Code::MissingSymbol, "« case » attendu", help);
            self.block();
        }
        let mut cases = Vec::new();
        while self.next_is("case") {
            self.advance();
            let patterns = self.patterns();
            let patterns = patterns.and_then(|patterns| self.end_line().map(|()| patterns));
            if patterns.is_err() {
                self.skip_line();
            }
            let body = self.block();
            if let Ok(patterns) = patterns {
                cases.push(Case { patterns, body });
            }
        }
        let otherwise = self.accept("else").map(|word| {
            self.end_line_or_skip();
            (word, self.block())
        });
        self.close(opening, "inspect");
        StatementKind::Inspect {
            subject,
            cases,
            otherwise,
        }
    }

    fn patterns(&mut self) -> Parsed<Vec<Pattern>> {
        let mut patterns = vec![self.pattern()?];
        while let Some(word) = self.accept("or") {
            patterns.push(self.pattern()?);
            self.bound(patterns.len(), word)?;
        }
        Ok(patterns)
    }

    fn pattern(&mut self) -> Parsed<Pattern> {
        if let Kind::Name(name) = self.peek().kind {
            let name = word(name, self.advance());
            let is_alone = matches!(self.peek().kind, Kind::NewLine | Kind::End);
            let names = if is_alone || self.next_is("or") {
                Vec::new()
            } else {
                self.binders()?
            };
            return Ok(Pattern::Variant { name, names });
        }
        // Dans un cas, « or » sépare deux cas.
        let mut values = vec![self.range(COMPARISONS + 1)?];
        while self.accept(",").is_some() {
            values.push(self.range(COMPARISONS + 1)?);
        }
        Ok(Pattern::Values(values))
    }

    // --- Calculs ---

    /// Une valeur, puis ses étapes. `commas` dit si une virgule appartient encore à ce calcul.
    fn expression(&mut self, commas: bool) -> Parsed<Expression> {
        let start = self.peek();
        let first = if start.is(":") {
            None
        } else {
            Some(Box::new(self.operand(commas)?))
        };
        let mut stages = Vec::new();
        loop {
            // Une ligne qui commence par « : » continue le calcul, sauf si elle ouvre une règle.
            let continues = self.peek().kind == Kind::NewLine
                && self.peek_at(1).is(":")
                && !self.is_rule_at(self.at + 1);
            if continues {
                self.advance();
            }
            let Some(colon) = self.accept(":") else {
                break;
            };
            let mut stage = self.stage(colon)?;
            stage.starts_line = continues;
            stages.push(stage);
            self.bound(stages.len(), colon)?;
        }
        match first {
            Some(first) if stages.is_empty() => Ok(*first),
            first => Ok(Expression {
                kind: ExpressionKind::Chain { first, stages },
                place: self.since(start),
            }),
        }
    }

    /// Refuse une série démesurée, qui demanderait trop de place pour être contrôlée.
    fn bound(&mut self, length: usize, place: Place) -> Parsed<()> {
        if length <= MAX_SERIES {
            return Ok(());
        }
        let message = format!("plus de {MAX_SERIES} opérations à la suite");
        let error = place.error(Code::NestingTooDeep, message);
        Err(self.fail(error.with_help("donnez un nom à une partie du calcul")))
    }

    fn stage(&mut self, colon: Place) -> Parsed<Stage> {
        let first = self.peek();
        let kind = match first.kind {
            Kind::Fixed("try") => {
                self.advance();
                StageKind::Try
            }
            Kind::Name(name) => {
                self.advance();
                let mut path = (None, word(name, first));
                if self.accept(".").is_some() {
                    let operation = self.name("nom d'opération attendu")?;
                    path = (Some(path.1), operation);
                }
                let place = self.since(first);
                let mut arguments = Vec::new();
                if self.peek().starts_value() {
                    loop {
                        arguments.push(self.operand(false)?);
                        self.bound(arguments.len(), place)?;
                        if self.accept(",").is_none() {
                            break;
                        }
                    }
                }
                let (module, name) = path;
                return Ok(Stage {
                    kind: StageKind::Operation {
                        module,
                        name,
                        arguments,
                    },
                    place,
                    starts_line: false,
                });
            }
            Kind::NewLine | Kind::End => {
                let message = "opération attendue après « : »";
                let error = colon.after().error(Code::ExpectedOperation, message);
                return Err(self.fail(error.with_help("écrivez-en une, comme : show")));
            }
            _ => {
                let help = "après « : » vient le nom d'une opération, puis ses valeurs";
                return self.unexpected(Code::ExpectedOperation, "opération attendue", help);
            }
        };
        Ok(Stage {
            kind,
            place: first.place(),
            starts_line: false,
        })
    }

    /// Tout calcul sans étape, y compris `value when condition else other`.
    fn operand(&mut self, commas: bool) -> Parsed<Expression> {
        let start = self.peek();
        let value = self.built(commas)?;
        if self.accept("when").is_none() {
            return Ok(value);
        }
        let condition = self.operations(0)?;
        let help = "les deux réponses sont attendues : a when condition else b";
        self.expect("else", help)?;
        let other = self.nested(|parser| parser.operand(commas))?;
        Ok(Expression {
            kind: ExpressionKind::Choose {
                condition: Box::new(condition),
                value: Box::new(value),
                other: Box::new(other),
            },
            place: self.since(start),
        })
    }

    /// Une construction ou un calcul simple. Sans virgule permise, une construction qui en
    /// emploie demande des parenthèses.
    fn built(&mut self, commas: bool) -> Parsed<Expression> {
        let start = self.peek();
        let next = self.peek_at(1);
        let is_shape = match (start.kind, next.kind) {
            (Kind::TypeName(_), _) => true,
            (Kind::Name(_), Kind::Fixed(".")) => {
                matches!(self.peek_at(2).kind, Kind::TypeName(_))
            }
            _ => false,
        };
        let has_payload = match next.kind {
            Kind::Fixed("-") => false,
            Kind::Fixed("[") => next.position != start.end(),
            _ => next.starts_value(),
        };
        let mut value = match start.kind {
            _ if is_shape => self.build(commas)?,
            Kind::Name("list" | "map" | "set" | "queue") if next.is("of") => {
                let kind = self.type_name()?;
                Expression {
                    place: kind.place,
                    kind: ExpressionKind::Empty(kind),
                }
            }
            Kind::Name("map" | "set" | "queue") if has_payload && next.is("[") => self.filled()?,
            Kind::Name(name) if has_payload => {
                let name = word(name, self.advance());
                let mut values = vec![self.nested(|parser| parser.built(false))?];
                while commas && self.accept(",").is_some() {
                    values.push(self.built(false)?);
                }
                Expression {
                    kind: ExpressionKind::Variant { name, values },
                    place: self.since(start),
                }
            }
            _ => self.range(0)?,
        };
        if let Some(place) = self.accept("with") {
            self.allow_fields(commas, place)?;
            let fields = self.fields()?;
            value = Expression {
                kind: ExpressionKind::With {
                    base: Box::new(value),
                    fields,
                },
                place: self.since(start),
            };
        }
        Ok(value)
    }

    fn allow_fields(&mut self, commas: bool, place: Place) -> Parsed<()> {
        if commas {
            return Ok(());
        }
        let message = "parenthèses attendues autour de cette construction";
        let error = place.error(Code::MissingSymbol, message);
        let help = "ses virgules se confondraient avec celles qui séparent les valeurs";
        Err(self.fail(error.with_help(help)))
    }

    /// `Body at x = 1.0, speed = 2.0`.
    fn build(&mut self, commas: bool) -> Parsed<Expression> {
        let start = self.peek();
        let module = match start.kind {
            Kind::Name(module) => {
                self.advance();
                self.advance();
                Some(word(module, start))
            }
            _ => None,
        };
        let name = self.declared_type()?;
        let help = format!("une forme se construit ainsi : {} at x = 1", name.text);
        let place = self.expect("at", &help)?;
        self.allow_fields(commas, place)?;
        let fields = self.fields()?;
        Ok(Expression {
            kind: ExpressionKind::Build {
                module,
                name,
                fields,
            },
            place: self.since(start),
        })
    }

    fn fields(&mut self) -> Parsed<Vec<(Word, Expression)>> {
        let mut fields = Vec::new();
        loop {
            let name = self.name("nom de champ attendu")?;
            self.expect("=", "chaque champ s'écrit : nom = valeur")?;
            fields.push((name, self.built(false)?));
            if self.accept(",").is_none() {
                return Ok(fields);
            }
        }
    }

    /// `start to end`, borne comprise, ou `start until end`, borne exclue. `level` est la plus
    /// faible priorité permise à chaque borne.
    fn range(&mut self, level: usize) -> Parsed<Expression> {
        let start = self.peek();
        let first = self.operations(level)?;
        let is_inclusive = self.next_is("to");
        if !is_inclusive && !self.next_is("until") {
            return Ok(first);
        }
        self.advance();
        let end = self.operations(level)?;
        Ok(Expression {
            kind: ExpressionKind::Range {
                start: Box::new(first),
                end: Box::new(end),
                is_inclusive,
            },
            place: self.since(start),
        })
    }

    fn operations(&mut self, level: usize) -> Parsed<Expression> {
        let Some(operators) = LEVELS.get(level) else {
            return self.negated();
        };
        let start = self.peek();
        if level == COMPARISONS {
            if let Some(place) = self.accept("not") {
                let operand = self.nested(|parser| parser.operations(COMPARISONS))?;
                return Ok(self.signed(start, Sign::Not, place, operand));
            }
        }
        let first = self.operations(level + 1)?;
        let mut rest = Vec::new();
        loop {
            let token = self.peek();
            let mut known = operators.iter();
            let Some(&operator) = known.find(|operator| token.is(operator.symbol())) else {
                break;
            };
            let place = self.advance().place();
            if level == COMPARISONS && !rest.is_empty() {
                let message = "deux comparaisons à la suite";
                let error = place.error(Code::MissingSymbol, message);
                return Err(self.fail(error.with_help("écrivez a < b and b < c")));
            }
            rest.push(Operation {
                operator,
                place,
                operand: self.operations(level + 1)?,
            });
            self.bound(rest.len(), place)?;
        }
        if rest.is_empty() {
            return Ok(first);
        }
        Ok(Expression {
            kind: ExpressionKind::Operations {
                first: Box::new(first),
                rest,
            },
            place: self.since(start),
        })
    }

    fn negated(&mut self) -> Parsed<Expression> {
        let start = self.peek();
        if start.is("not") {
            let help = "écrivez a = (not b)";
            return self.unexpected(Code::MissingSymbol, "parenthèses attendues", help);
        }
        match self.accept("-") {
            Some(place) => {
                let operand = self.nested(Self::negated)?;
                Ok(self.signed(start, Sign::Minus, place, operand))
            }
            None => self.accessed(),
        }
    }

    fn signed(
        &self,
        start: Token<'_>,
        sign: Sign,
        place: Place,
        operand: Expression,
    ) -> Expression {
        Expression {
            kind: ExpressionKind::Signed {
                sign,
                place,
                operand: Box::new(operand),
            },
            place: self.since(start),
        }
    }

    /// Une valeur simple, puis ses champs et ses cases. Le crochet d'une case touche ce qui le
    /// précède : `ok [1]` donne une liste à `ok`, `values[1]` lit une case.
    fn accessed(&mut self) -> Parsed<Expression> {
        let start = self.peek();
        let mut value = self.atom()?;
        for length in 1.. {
            let previous = self.tokens[self.at.saturating_sub(1)];
            let token = self.peek();
            let kind = if self.accept(".").is_some() {
                let name = self.name("nom de champ attendu")?;
                ExpressionKind::Field {
                    base: Box::new(value),
                    name,
                }
            } else if token.is("[") && token.position == previous.end() {
                let bracket = self.advance().place();
                let index = self.nested(|parser| parser.expression(false))?;
                self.expect("]", "une seule case se lit à la fois")?;
                ExpressionKind::Index {
                    base: Box::new(value),
                    bracket,
                    index: Box::new(index),
                }
            } else {
                break;
            };
            self.bound(length, token.place())?;
            value = Expression {
                kind,
                place: self.since(start),
            };
        }
        Ok(value)
    }

    fn atom(&mut self) -> Parsed<Expression> {
        let start = self.peek();
        let kind = match start.kind {
            Kind::Integer(value) => {
                self.advance();
                ExpressionKind::Integer(value)
            }
            Kind::Real(value) => {
                self.advance();
                ExpressionKind::Real(value)
            }
            Kind::Fixed(word @ ("true" | "false")) => {
                self.advance();
                ExpressionKind::Boolean(word == "true")
            }
            Kind::Name(name) => {
                self.advance();
                let next = self.peek();
                let is_operator = matches!(next.kind, Kind::Fixed("-" | "[" | "not"));
                if next.starts_value() && !is_operator {
                    let message = format!("« {name} » et sa valeur demandent ici des parenthèses");
                    let error = start.place().error(Code::MissingSymbol, message);
                    let help = format!("écrivez par exemple : x = ({name} 5)");
                    return Err(self.fail(error.with_help(help)));
                }
                ExpressionKind::Name(word(name, start))
            }
            Kind::Text(_, Part::Whole | Part::Start) => self.nested(Self::text)?,
            Kind::Fixed("(") => return self.nested(Self::group),
            Kind::Fixed("[") => self.nested(Self::list)?,
            Kind::TypeName(_) => {
                let help = "mettez cette construction entre parenthèses : (Body at x = 1)";
                return self.unexpected(Code::ExpectedExpression, "valeur attendue", help);
            }
            Kind::Fixed(":") => {
                let help = "une étape sans valeur se met entre parenthèses : (: console.lines)";
                return self.unexpected(Code::ExpectedExpression, "valeur attendue", help);
            }
            _ => return self.unexpected(Code::ExpectedExpression, "valeur attendue", ""),
        };
        Ok(Expression {
            kind,
            place: self.since(start),
        })
    }

    /// Un texte et les calculs écrits entre ses accolades.
    fn text(&mut self) -> Parsed<ExpressionKind> {
        let mut pieces = Vec::new();
        loop {
            let token = self.peek();
            let Kind::Text(written, part) = token.kind else {
                let help = "un calcul entre accolades finit avec « } »";
                return self.unexpected(Code::MissingSymbol, "« } » attendu", help);
            };
            self.advance();
            if !written.is_empty() {
                pieces.push(Piece::Written(Rc::from(unescape(written))));
            }
            if matches!(part, Part::Whole | Part::End) {
                return Ok(ExpressionKind::Text(pieces));
            }
            pieces.push(Piece::Value(self.expression(true)?));
        }
    }

    /// Un calcul entre parenthèses, ou une action comme `(n gives n > 10)`.
    fn group(&mut self) -> Parsed<Expression> {
        let start = self.advance();
        if self.is_action() {
            let mut parameters = Vec::new();
            while !self.next_is("gives") {
                parameters.push(self.name("nom de valeur attendu")?);
                self.accept(",");
            }
            self.advance();
            let body = Box::new(self.expression(true)?);
            self.expect(")", "une action finit avec sa parenthèse")?;
            return Ok(Expression {
                kind: ExpressionKind::Action { parameters, body },
                place: self.since(start),
            });
        }
        let mut value = self.expression(true)?;
        let help = if self.next_is(",") {
            "une parenthèse contient un seul calcul"
        } else {
            "refermez la parenthèse ouverte avant"
        };
        self.expect(")", help)?;
        value.place = self.since(start);
        Ok(value)
    }

    /// Vrai si les prochains jetons sont des noms, puis `gives`.
    fn is_action(&self) -> bool {
        let mut rest = self.tokens[self.at..].iter();
        let after = rest.find(|token| !matches!(token.kind, Kind::Name(_) | Kind::Fixed(",")));
        after.is_some_and(|token| token.is("gives"))
    }

    /// `map ["a" = 1, "b" = 2]`, `set [1, 2]` ou `queue [1, 2]`.
    fn filled(&mut self) -> Parsed<Expression> {
        let start = self.peek();
        let text = if let Kind::Name(name) = start.kind {
            name
        } else {
            ""
        };
        let kind = word(text, self.advance());
        let (mut members, mut values) = (Vec::new(), Vec::new());
        if text != "map" {
            if let ExpressionKind::List(listed) = self.nested(|parser| parser.list())? {
                members = listed;
            }
        } else {
            self.advance();
            while !self.next_is("]") {
                // « = » sépare ici la clé de sa valeur, il ne les compare pas.
                members.push(self.nested(|parser| parser.operations(COMPARISONS + 1))?);
                self.expect("=", "chaque clé est suivie de sa valeur, comme \"a\" = 1")?;
                values.push(self.nested(|parser| parser.operand(false))?);
                if self.accept(",").is_none() {
                    break;
                }
            }
            let help = "séparez les couples par des virgules, puis fermez le crochet";
            self.expect("]", help)?;
        }
        Ok(Expression {
            kind: ExpressionKind::Filled {
                kind,
                members,
                values,
            },
            place: self.since(start),
        })
    }

    fn list(&mut self) -> Parsed<ExpressionKind> {
        let opening = self.advance().place();
        let mut values = Vec::new();
        while !self.next_is("]") {
            values.push(self.operand(false)?);
            if self.accept(",").is_none() {
                break;
            }
        }
        let help = match self.peek().kind {
            Kind::Fixed(":") => "mettez cette suite d'étapes entre parenthèses",
            _ => "séparez les valeurs par des virgules, puis fermez le crochet",
        };
        self.expect("]", help)?;
        if values.len() > MAX_VALUES {
            let message = format!("plus de {MAX_VALUES} valeurs entre crochets");
            let error = opening.error(Code::TooManyVariables, message);
            return Err(self.fail(error.with_help("lisez ces valeurs dans un fichier")));
        }
        Ok(ExpressionKind::List(values))
    }
}

/// Valeurs écrites entre deux crochets.
const MAX_VALUES: usize = 65_536;

impl Token<'_> {
    fn is(&self, word: &str) -> bool {
        matches!(self.kind, Kind::Fixed(fixed) if fixed == word)
    }
}

fn word(text: &str, token: Token<'_>) -> Word {
    Word {
        text: Rc::from(text),
        place: token.place(),
    }
}

fn placeholder(place: Place) -> Expression {
    Expression {
        kind: ExpressionKind::Boolean(false),
        place,
    }
}
