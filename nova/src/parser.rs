//! Étape 3 : des jetons à l'arbre. Une fonction par règle de la grammaire, sauf pour
//! les opérateurs, décrits par la table des priorités.

use std::collections::BTreeSet;

use crate::ast::{
    Access, Binary, Content, Expression, File, Function, Guarded, Import, Located, Measure, Name,
    Need, Operation, Parameter, Sign, Simple, Statement, Type,
};
use crate::diagnostic::{Code, Diagnostic, Position};
use crate::lexer::{Token, TokenKind, unescape};
use TokenKind::{EndOfFile, Fixed, Integer, Text};
use nova_vm::Operator;

/// Borne des parenthèses et des crochets ouverts à la fois, et celle des blocs imbriqués.
pub const MAX_NESTING: usize = 64;

/// Opérateurs, de la priorité la plus faible à la plus forte.
const LEVELS: [&[Binary]; 5] = [
    &[Binary::Or],
    &[Binary::And],
    COMPARISONS,
    &[
        Binary::Calculate(Operator::Add),
        Binary::Calculate(Operator::Subtract),
    ],
    &[
        Binary::Calculate(Operator::Multiply),
        Binary::Calculate(Operator::Divide),
        Binary::Calculate(Operator::Remainder),
    ],
];

const COMPARISONS: &[Binary] = &[
    Binary::Calculate(Operator::Equal),
    Binary::Calculate(Operator::NotEqual),
    Binary::Calculate(Operator::Less),
    Binary::Calculate(Operator::LessOrEqual),
    Binary::Calculate(Operator::Greater),
    Binary::Calculate(Operator::GreaterOrEqual),
];

type Parsed<T> = Result<T, Diagnostic>;

/// `tokens` se termine par `EndOfFile`, comme le garantit `lexer::tokenize`.
pub(crate) fn parse(tokens: &[Token]) -> Parsed<File> {
    let texts: BTreeSet<_> = tokens
        .iter()
        .filter_map(|token| match token.kind {
            Text(written) => Some(unescape(written)),
            _ => None,
        })
        .collect();
    let mut parser = Parser {
        texts: texts.into_iter().collect(),
        ..Parser::new(tokens)
    };
    let mut imports = Vec::new();
    while parser.accept("import") {
        imports.push(parser.import()?);
    }
    let mut functions = Vec::new();
    while parser.accept("fn") {
        functions.push(parser.function()?);
    }
    let next = parser.peek();
    let mut statements = Vec::new();
    while parser.peek().kind != EndOfFile {
        statements.push(parser.statement()?);
    }
    Ok(File {
        imports,
        functions,
        start: (!statements.is_empty()).then_some(next.position),
        statements,
        texts: parser.texts,
    })
}

pub(crate) struct Parser<'t> {
    tokens: &'t [Token<'t>],
    /// Valeurs de tous les textes, dans l'ordre de leurs octets.
    texts: Vec<String>,
    index: usize,
    /// Parenthèses et crochets d'expression, blocs et boucles actuellement ouverts.
    parentheses: usize,
    blocks: usize,
    loops: usize,
    in_function: bool,
}

impl<'t> Parser<'t> {
    /// Prêt à lire le premier de ces jetons, sans connaître la valeur d'aucun texte.
    pub(crate) fn new(tokens: &'t [Token<'t>]) -> Self {
        Parser {
            tokens,
            texts: Vec::new(),
            index: 0,
            parentheses: 0,
            blocks: 0,
            loops: 0,
            in_function: false,
        }
    }

    pub(crate) fn peek(&self) -> Token<'t> {
        self.tokens[self.index]
    }

    /// Dernier jeton lu, s'il y en a un.
    pub(crate) fn previous(&self) -> Token<'t> {
        self.tokens[self.index.saturating_sub(1)]
    }

    /// Consomme le jeton courant, sauf la fin du fichier qui reste en place.
    pub(crate) fn advance(&mut self) -> Token<'t> {
        let token = self.peek();
        if token.kind != EndOfFile {
            self.index += 1;
        }
        token
    }

    /// Consomme ce mot ou ce symbole s'il est le prochain.
    fn accept(&mut self, text: &'static str) -> bool {
        let found = self.peek().kind == Fixed(text);
        if found {
            self.advance();
        }
        found
    }

    /// Exige ce symbole et renvoie son emplacement.
    pub(crate) fn expect(&mut self, symbol: &'static str) -> Parsed<Position> {
        let position = self.peek().position;
        if self.accept(symbol) {
            Ok(position)
        } else {
            Err(self.missing(symbol))
        }
    }

    /// Symbole absent, signalé juste après le dernier jeton lu.
    fn missing(&self, symbol: &str) -> Diagnostic {
        let next = self.peek().kind;
        // Un symbole n'est jamais exigé avant d'avoir lu au moins un jeton.
        let insertion = self.previous().end();
        let message = format!("« {symbol} » attendu avant {next}");
        let error = Diagnostic::new(Code::MissingSymbol, insertion, 0, message);
        if next == Fixed("=") {
            error.with_help("pour comparer deux valeurs, écrivez ==")
        } else if operator_among(COMPARISONS, next).is_some() {
            error.with_help("une comparaison ne s'enchaîne pas, reliez-en deux avec && ou ||")
        } else {
            error
        }
    }

    /// La suite d'un import, après ce mot.
    fn import(&mut self) -> Parsed<Import> {
        const HELP: &str = "un module se nomme comme calculs.vagues, à partir de la racine";
        let name = |parser: &mut Self| {
            let error = |error: Diagnostic| match error.help {
                Some(_) => error,
                None => error.with_help(HELP),
            };
            parser.name().map_err(error)
        };
        let (mut folders, mut module) = (Vec::new(), name(self)?);
        while self.accept(".") {
            folders.push(module);
            module = name(self)?;
        }
        let is_slash = self.peek().kind == Fixed("/");
        self.expect(";").map_err(|error| {
            if is_slash {
                error.with_help("les dossiers se séparent par un point")
            } else {
                error
            }
        })?;
        Ok(Import { folders, module })
    }

    /// La suite d'une fonction, après le mot `fn`.
    fn function(&mut self) -> Parsed<Function> {
        let name = self.name()?;
        let opening = self.expect("(")?;
        let parameters = self.list(opening, ")", "une virgule", Self::parameter)?;
        self.expect("->").map_err(|error| {
            error.with_help("une fonction annonce le type de son résultat, par exemple -> int")
        })?;
        let result = self.simple("une fonction rend un int, un bool ou un text")?;
        self.in_function = true;
        let body = self.block()?;
        self.in_function = false;
        Ok(Function {
            name,
            parameters,
            result,
            body,
            end: self.tokens[self.index - 1].position,
            variables: 0,
            need: Need::default(),
        })
    }

    /// Éléments séparés par des virgules, jusqu'au symbole `end` qui referme `opening`.
    /// `forgotten` nomme ce qui manque sans doute s'il n'y est pas.
    pub(crate) fn list<T>(
        &mut self,
        opening: Position,
        end: &'static str,
        forgotten: &str,
        element: impl Fn(&mut Self) -> Parsed<T>,
    ) -> Parsed<Vec<T>> {
        let mut elements = Vec::new();
        if self.peek().kind != Fixed(end) {
            elements.push(element(self)?);
            while self.accept(",") {
                elements.push(element(self)?);
            }
        }
        self.close(end, opening, forgotten)?;
        Ok(elements)
    }

    fn parameter(&mut self) -> Parsed<Parameter> {
        let name = self.name()?;
        self.expect(":").map_err(|error| {
            error.with_help("un paramètre annonce son type, par exemple n: int")
        })?;
        let kind = if self.accept("[") {
            let simple = self.simple("un tableau contient des int, des bool ou des text")?;
            self.expect("]")?;
            Type::Array(simple)
        } else {
            Type::Simple(self.simple("écrivez int, bool, text, ou [int] pour un tableau")?)
        };
        Ok(Parameter { name, kind })
    }

    /// Type qui n'est pas un tableau.
    fn simple(&mut self, help: &str) -> Parsed<Simple> {
        let token = self.peek();
        let simple = match token.kind {
            TokenKind::Name("int") => Simple::Integer,
            TokenKind::Name("bool") => Simple::Boolean,
            TokenKind::Name("text") => Simple::Text,
            _ => {
                let error = unexpected(Code::ExpectedType, "type attendu", token);
                return Err(error.with_help(help));
            }
        };
        self.advance();
        Ok(simple)
    }

    /// Refuse un mot qui n'a pas sa place ici, avant de lire ce qui le suit.
    fn check_place(&self, token: Token) -> Parsed<()> {
        let (word, place, help) = match token.kind {
            Fixed(word @ ("break" | "continue")) if self.loops == 0 => (
                word,
                "hors d'une boucle",
                "ce mot n'a de sens que dans le bloc d'un while",
            ),
            Fixed(word @ "return") if !self.in_function => (
                word,
                "hors d'une fonction",
                "ce mot n'a de sens que dans le corps d'une fonction",
            ),
            Fixed(word @ "print") if self.in_function => (
                word,
                "dans une fonction",
                "une fonction rend sa valeur avec return, le programme l'affiche",
            ),
            Fixed(word @ "fn") => (
                word,
                "après une instruction ou dans un bloc",
                "les fonctions s'écrivent avant la première instruction",
            ),
            Fixed(word @ "import") => (
                word,
                "après une fonction, une instruction ou dans un bloc",
                "les imports s'écrivent au début du fichier",
            ),
            _ => return Ok(()),
        };
        let message = format!("« {word} » {place}");
        let error = Diagnostic::new(Code::MisplacedWord, token.position, token.width, message);
        Err(error.with_help(help))
    }

    fn statement(&mut self) -> Parsed<Statement> {
        let token = self.peek();
        self.check_place(token)?;
        let statement = match token.kind {
            Fixed("if") => return self.choice(),
            Fixed("while") => {
                self.loops += 1;
                let guarded = self.guarded()?;
                self.loops -= 1;
                return Ok(Statement::While(guarded));
            }
            TokenKind::Name(_) => {
                let name = self.name()?;
                if self.peek().kind == Fixed("[") {
                    let (_, index) = self.index()?;
                    self.expect("=").map_err(|error| {
                        error.with_help("pour changer une case, écrivez nom[indice] = expression;")
                    })?;
                    let value = self.expression(0)?;
                    self.expect(";")?;
                    return Ok(Statement::Store { name, index, value });
                }
                let is_call = self.peek().kind == Fixed("(") || self.is_function_of_module();
                self.expect("=").map_err(|error| {
                    error.with_help(if is_call {
                        "un appel est une valeur, gardez-la dans une variable ou affichez-la"
                    } else {
                        "pour changer une variable, écrivez nom = expression;"
                    })
                })?;
                let value = self.expression(0)?;
                Statement::Assign { name, value }
            }
            Fixed("let") => {
                self.advance();
                let mutable = self.accept("mut");
                let name = self.name()?;
                self.expect("=")?;
                let value = self.expression(0)?;
                Statement::Let {
                    name,
                    mutable,
                    value,
                }
            }
            Fixed("print") => {
                self.advance();
                let opening = self.expect("(")?;
                let value = self.expression(0)?;
                self.close(")", opening, "un opérateur")?;
                Statement::Print {
                    position: token.position,
                    value,
                    kind: Simple::Integer,
                }
            }
            Fixed("break") => {
                self.advance();
                Statement::Break
            }
            Fixed("continue") => {
                self.advance();
                Statement::Continue
            }
            Fixed("return") => {
                self.advance();
                let value = self.expression(0)?;
                Statement::Return {
                    position: token.position,
                    value,
                }
            }
            kind => {
                let error = unexpected(Code::ExpectedStatement, "instruction attendue", token);
                return Err(error.with_help(match kind {
                    Fixed("}") => "cette accolade ne ferme aucun bloc",
                    Fixed("else") => "« else » suit directement le bloc d'un if",
                    Fixed("{") => "un bloc suit toujours if, else ou while",
                    Fixed(";") => "« ; » termine une instruction, jamais un bloc",
                    _ if self.in_function => {
                        "ici, une instruction commence par let, if, while, return ou un nom"
                    }
                    _ => "une instruction commence par let, print, if, while ou un nom",
                }));
            }
        };
        self.expect(";")?;
        Ok(statement)
    }

    /// Une suite de `else if` reste une liste et ne creuse pas l'arbre.
    fn choice(&mut self) -> Parsed<Statement> {
        let mut branches = vec![self.guarded()?];
        let mut otherwise = None;
        while otherwise.is_none() && self.accept("else") {
            if self.peek().kind == Fixed("if") {
                branches.push(self.guarded()?);
            } else {
                otherwise = Some(self.block()?);
            }
        }
        Ok(Statement::If {
            branches,
            otherwise,
        })
    }

    /// Le mot `if` ou `while`, sa condition et son bloc.
    fn guarded(&mut self) -> Parsed<Guarded> {
        Ok(Guarded {
            position: self.advance().position,
            condition: self.expression(0)?,
            body: self.block()?,
        })
    }

    fn block(&mut self) -> Parsed<Vec<Statement>> {
        let opening = self.expect("{")?;
        if self.blocks == MAX_NESTING {
            let message = format!("plus de {MAX_NESTING} blocs imbriqués");
            return Err(Diagnostic::new(Code::TooManyBlocks, opening, 1, message));
        }
        self.blocks += 1;
        let mut statements = Vec::new();
        while !self.accept("}") {
            if self.peek().kind == EndOfFile {
                return Err(opened(self.missing("}"), "accolade ouverte", opening));
            }
            statements.push(self.statement()?);
        }
        self.blocks -= 1;
        Ok(statements)
    }

    fn name(&mut self) -> Parsed<Name> {
        let token = self.peek();
        let TokenKind::Name(text) = token.kind else {
            let error = unexpected(Code::ExpectedName, "nom attendu", token);
            let is_word =
                matches!(token.kind, Fixed(text) if text.starts_with(|c: char| c.is_alphabetic()));
            return Err(if is_word {
                error.with_help("ce mot est réservé, choisissez un autre nom")
            } else {
                error
            });
        };
        self.advance();
        Ok(Name {
            text: text.into(),
            position: token.position,
            number: 0,
        })
    }

    /// Calcul dont les opérateurs sont au moins de priorité `level`.
    fn expression(&mut self, level: usize) -> Parsed<Expression> {
        let Some(&operators) = LEVELS.get(level) else {
            return self.factor();
        };
        let first = self.expression(level + 1)?;
        let mut rest = Vec::new();
        while let Some(operator) = operator_among(operators, self.peek().kind) {
            rest.push(Operation {
                operator,
                position: self.advance().position,
                operand: self.expression(level + 1)?,
            });
            if operators == COMPARISONS {
                break;
            }
        }
        if rest.is_empty() {
            return Ok(first);
        }
        Ok(Expression::Chain {
            first: Box::new(first),
            rest,
        })
    }

    fn factor(&mut self) -> Parsed<Expression> {
        let sign = match self.peek().kind {
            Fixed("-") => Sign::Minus,
            Fixed("!") => Sign::Not,
            _ => return self.value(),
        };
        Ok(Expression::Signed {
            sign,
            position: self.advance().position,
            operand: Box::new(self.value()?),
        })
    }

    /// Une base, puis les crochets et les points qui la suivent.
    fn value(&mut self) -> Parsed<Expression> {
        let base = self.base()?;
        let mut accesses = Vec::new();
        loop {
            match self.peek().kind {
                Fixed("[") => {
                    let (bracket, index) = self.index()?;
                    accesses.push(Access::Cell { bracket, index });
                }
                Fixed(".") => {
                    self.advance();
                    accesses.push(self.measure()?);
                }
                _ if accesses.is_empty() => return Ok(base),
                _ => break,
            }
        }
        Ok(Expression::Access {
            base: Box::new(base),
            accesses,
        })
    }

    /// Un indice entre ses crochets, avec l'emplacement du premier.
    fn index(&mut self) -> Parsed<(Position, Located)> {
        let opening = self.open()?;
        let index = self.located()?;
        self.close("]", opening, "un opérateur")?;
        self.parentheses -= 1;
        Ok((opening, index))
    }

    /// Le mot qui suit un point.
    fn measure(&mut self) -> Parsed<Access> {
        let token = self.peek();
        let is_named = |measure: &Measure| token.kind == TokenKind::Name(measure.word());
        let Some(measure) = Measure::ALL.into_iter().find(is_named) else {
            let expected = "bytes, chars ou length attendu";
            let error = unexpected(Code::ExpectedMeasure, expected, token);
            return Err(error.with_help(match token.kind {
                Integer(_) => "un nombre à virgule n'existe pas en NOVA",
                _ => "un texte a deux longueurs, .bytes et .chars, un tableau en a une, .length",
            }));
        };
        self.advance();
        Ok(Access::Measure {
            measure,
            position: token.position,
        })
    }

    fn base(&mut self) -> Parsed<Expression> {
        let token = self.peek();
        let (value, kind) = match token.kind {
            Integer(value) => (value, Simple::Integer),
            Fixed("true") => (1, Simple::Boolean),
            Fixed("false") => (0, Simple::Boolean),
            Text(written) => {
                // Tous les textes du source sont dans cette liste.
                let rank = self.texts.binary_search(&unescape(written));
                (rank.unwrap_or_default() as i64, Simple::Text)
            }
            TokenKind::Name(_) => {
                let name = self.name()?;
                return if self.peek().kind == Fixed("(") {
                    self.call(None, name)
                } else if self.is_function_of_module() {
                    self.advance();
                    let function = self.name()?;
                    self.call(Some(Box::new(name)), function)
                } else {
                    Ok(Expression::Variable(name))
                };
            }
            Fixed("(") => return self.parenthesized(),
            Fixed("[") => return self.array(),
            kind => {
                let error = unexpected(Code::ExpectedExpression, "expression attendue", token);
                return Err(match kind {
                    Fixed("-" | "!") => {
                        error.with_help("un seul signe par valeur, ajoutez des parenthèses")
                    }
                    _ => error,
                });
            }
        };
        self.advance();
        Ok(Expression::Constant {
            value,
            kind,
            position: token.position,
        })
    }

    /// Vrai si un point, un nom et une parenthèse suivent le nom déjà lu.
    fn is_function_of_module(&self) -> bool {
        let mut next = self.tokens[self.index..].iter().map(|token| token.kind);
        next.next() == Some(Fixed("."))
            && matches!(next.next(), Some(TokenKind::Name(_)))
            && next.next() == Some(Fixed("("))
    }

    fn call(&mut self, module: Option<Box<Name>>, function: Name) -> Parsed<Expression> {
        let opening = self.open()?;
        let arguments = self.list(opening, ")", "une virgule ou un opérateur", Self::located)?;
        self.parentheses -= 1;
        Ok(Expression::Call {
            module,
            function,
            arguments,
        })
    }

    /// Une expression, avec l'emplacement de son premier jeton.
    fn located(&mut self) -> Parsed<Located> {
        let Token {
            position, width, ..
        } = self.peek();
        let value = self.expression(0)?;
        Ok(Located {
            position,
            width,
            value,
        })
    }

    /// Un tableau, à partir de son crochet ouvrant.
    fn array(&mut self) -> Parsed<Expression> {
        let position = self.open()?;
        let is_empty = self.peek().kind == Fixed("]");
        let first = self.located().map_err(|error| {
            if is_empty {
                error.with_help("un tableau vide montre le type de ses cases, comme [0; 0]")
            } else {
                error
            }
        })?;
        let content = if self.accept(";") {
            Content::Same {
                value: Box::new(first),
                length: self.length()?,
            }
        } else {
            let mut values = vec![first];
            while self.accept(",") {
                values.push(self.located()?);
            }
            Content::Each(values)
        };
        self.close("]", position, "une virgule")?;
        self.parentheses -= 1;
        Ok(Expression::Array {
            position,
            content,
            number: 0,
        })
    }

    /// Nombre de cases d'un tableau rempli d'une même valeur.
    fn length(&mut self) -> Parsed<usize> {
        let token = self.peek();
        let Integer(length) = token.kind else {
            let error = unexpected(Code::ExpectedLength, "nombre de cases attendu", token);
            return Err(error.with_help("il s'écrit en chiffres, il est fixé avant l'exécution"));
        };
        self.advance();
        // Trop grand pour cette machine, il le serait aussi pour le contrôle des places.
        Ok(usize::try_from(length).unwrap_or(usize::MAX))
    }

    fn parenthesized(&mut self) -> Parsed<Expression> {
        let opening = self.open()?;
        let inner = self.expression(0)?;
        self.close(")", opening, "un opérateur")?;
        self.parentheses -= 1;
        Ok(inner)
    }

    /// Ouvre une parenthèse ou un crochet d'expression, s'il en reste un de permis.
    fn open(&mut self) -> Parsed<Position> {
        let opening = self.advance().position;
        if self.parentheses == MAX_NESTING {
            let message =
                format!("plus de {MAX_NESTING} parenthèses et crochets ouverts à la fois");
            let error = Diagnostic::new(Code::NestingTooDeep, opening, 1, message);
            return Err(error.with_help("passez par une variable intermédiaire"));
        }
        self.parentheses += 1;
        Ok(opening)
    }

    /// Exige la parenthèse ou le crochet qui referme celui situé en `opening`.
    fn close(&mut self, symbol: &'static str, opening: Position, forgotten: &str) -> Parsed<()> {
        if self.accept(symbol) {
            return Ok(());
        }
        let error = self.missing(symbol);
        Err(match self.peek().kind {
            _ if error.help.is_some() => error,
            Integer(_) | Text(_) | TokenKind::Name(_) | Fixed("(" | "true" | "false") => {
                error.with_help(format!("il manque peut-être {forgotten}"))
            }
            _ if symbol == "]" => opened(error, "crochet ouvert", opening),
            _ => opened(error, "parenthèse ouverte", opening),
        })
    }
}

fn operator_among(operators: &[Binary], kind: TokenKind) -> Option<Binary> {
    let matches = |operator: &&Binary| kind == Fixed(operator.symbol());
    operators.iter().find(matches).copied()
}

pub(crate) fn unexpected(code: Code, expected: &str, token: Token) -> Diagnostic {
    let message = format!("{expected} avant {}", token.kind);
    Diagnostic::new(code, token.position, token.width, message)
}

/// Rappelle où s'ouvre ce qui n'est pas refermé.
fn opened(error: Diagnostic, what: &str, opening: Position) -> Diagnostic {
    let Position { line, column, .. } = opening;
    error.with_help(format!("{what} ligne {line}, colonne {column}"))
}
