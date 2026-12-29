//! Réunit les étapes d'une chaîne en un seul parcours, quand rien ne permet de voir la différence.
//!
//! `values : keep positive : map double : sum` veut dire : garder toutes les valeurs, puis les
//! doubler toutes, puis les ajouter. Un seul parcours fait passer chaque valeur par les trois
//! étapes avant la suivante. Le résultat est le même tant qu'une étape au plus peut s'arrêter sur
//! une faute ou agir hors du calcul : deux étapes de ce genre se verraient dans un autre ordre.
//! `sum` peut déborder sans rien gêner, car les étapes d'avant finissent alors leur travail
//! avant que la faute soit annoncée.

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;

use super::library::Primitive;
use super::syntax::{Operator, Place};
use super::typed::{Expression, Kind, Program, Statement};
use super::types;

/// Ce qui se verrait si l'ordre changeait : l'endroit, puis ce qui peut y arriver.
type Event = (Place, &'static str);

/// Étape d'une chaîne.
pub(crate) struct Stage<'p> {
    pub value: &'p Expression,
    pub primitive: Primitive,
    /// Ce que l'étape reçoit après la liste.
    pub given: &'p [Expression],
    pub event: Option<Event>,
    /// Vrai si l'étape attend que les précédentes aient fini leur parcours.
    pub starts_pass: bool,
}

/// Étapes qui se suivent, et la liste ou la suite d'entiers dont elles partent.
pub(crate) struct Chain<'p> {
    pub source: &'p Expression,
    pub stages: Vec<Stage<'p>>,
}

impl Chain<'_> {
    pub(crate) fn passes(&self) -> usize {
        self.stages.iter().filter(|stage| stage.starts_pass).count()
    }

    /// Vrai si un parcours réunit plusieurs étapes, ou part d'entiers qui n'ont pas à être rangés.
    pub(crate) fn is_joined(&self) -> bool {
        self.passes() < self.stages.len() || self.reads_integers()
    }

    pub(crate) fn reads_integers(&self) -> bool {
        matches!(self.source.kind, Kind::Primitive(Primitive::RangeList, _))
    }
}

/// Sait, pour chaque règle du programme, ce qu'elle fait de visible.
pub(crate) struct Events<'p> {
    program: &'p Program,
    rules: Vec<Option<Event>>,
}

impl<'p> Events<'p> {
    pub(crate) fn new(program: &'p Program) -> Self {
        let first = program.rules.iter().map(|rule| match rule.is_recursive {
            true => Some((rule.place, "la règle s'appelle elle-même")),
            false if rule.is_state => Some((rule.place, "la règle change ce qu'elle reçoit")),
            false => None,
        });
        let mut events = Events {
            program,
            rules: first.collect(),
        };
        // Une règle en appelle d'autres : ce qu'elles font remonte jusqu'à elle.
        loop {
            let ranks = 0..program.rules.len();
            let next: Vec<Option<Event>> = ranks
                .map(|rank| events.rules[rank].or_else(|| events.block(&program.rules[rank].body)))
                .collect();
            if next == events.rules {
                return events;
            }
            events.rules = next;
        }
    }

    /// Chaîne dont ce calcul est la dernière étape.
    pub(crate) fn chain(&self, value: &'p Expression) -> Option<Chain<'p>> {
        use Primitive::*;
        let mut stages = Vec::new();
        let mut current = value;
        while let Kind::Primitive(primitive, given) = &current.kind {
            let is_stage = match primitive {
                Keep | Map => true,
                Sum | Count | Any | All | Reduce => stages.is_empty(),
                _ => false,
            };
            if !is_stage {
                break;
            }
            let given_after = &given[1..];
            stages.push(Stage {
                value: current,
                primitive: *primitive,
                given: given_after,
                event: given_after.iter().find_map(|one| self.given(one)),
                starts_pass: false,
            });
            current = &given[0];
        }
        if stages.is_empty() {
            return None;
        }
        stages.reverse();
        let mut has_event = false;
        for (rank, stage) in stages.iter_mut().enumerate() {
            stage.starts_pass = rank == 0 || has_event && stage.event.is_some();
            has_event = stage.event.is_some() || has_event && !stage.starts_pass;
        }
        Some(Chain {
            source: current,
            stages,
        })
    }

    /// Vrai si faire ou non ce calcul ne se verrait pas.
    pub(crate) fn is_hidden(&self, value: &Expression) -> bool {
        self.value(value).is_none()
    }

    /// De même pour une valeur ou une action donnée à une étape.
    fn given(&self, value: &Expression) -> Option<Event> {
        match value.kind {
            Kind::Rule(rank) => self.rules[rank].map(|(_, reason)| (value.place, reason)),
            _ => self.value(value),
        }
    }

    fn block(&self, statements: &[Statement]) -> Option<Event> {
        statements.iter().find_map(|one| self.statement(one))
    }

    fn statement(&self, statement: &Statement) -> Option<Event> {
        match statement {
            Statement::Declare { value, .. }
            | Statement::Evaluate(value)
            | Statement::Give { value: Some(value) } => self.value(value),
            Statement::Change { target, value } => self.value(target).or_else(|| self.value(value)),
            Statement::Give { value: None } | Statement::Stop | Statement::Skip => None,
            Statement::When {
                branches,
                otherwise,
            } => {
                let found = branches.iter().find_map(|(condition, body)| {
                    self.value(condition).or_else(|| self.block(body))
                });
                found.or_else(|| self.block(otherwise))
            }
            Statement::While { place, .. } => Some((*place, "« while » peut ne pas finir")),
            Statement::Each(each) => match self.program.types.kind(each.source.ty) {
                types::Kind::Stream(_) => Some((each.place, "« each » lit une entrée")),
                _ => self.value(&each.source).or_else(|| self.block(&each.body)),
            },
            Statement::Inspect(inspect) => {
                let bodies = inspect.cases.iter().map(|case| &case.body);
                let found = self.value(&inspect.subject);
                found
                    .or_else(|| bodies.into_iter().find_map(|body| self.block(body)))
                    .or_else(|| self.block(inspect.otherwise.as_deref().unwrap_or_default()))
            }
        }
    }

    fn value(&self, value: &Expression) -> Option<Event> {
        let operands = value.operands();
        let inside = operands.into_iter().find_map(|one| self.value(one));
        inside.or_else(|| Some((value.place, self.reason(value)?)))
    }

    /// Ce que ce calcul peut faire de visible, une fois ce dont il dépend calculé.
    fn reason(&self, value: &Expression) -> Option<&'static str> {
        use Operator::*;
        let types = &self.program.types;
        Some(match &value.kind {
            Kind::Calculate(Add | Subtract | Multiply | Divide | Remainder, left, right) => {
                if types.is_real(value.ty) || types.bounds(left.ty).is_none() {
                    return None;
                }
                match (&value.kind, &right.kind) {
                    // Diviser par -1 peut déborder, par 0 est une faute.
                    (Kind::Calculate(Divide | Remainder, ..), Kind::Integer(right))
                        if !matches!(right, -1 | 0) =>
                    {
                        return None;
                    }
                    (Kind::Calculate(Divide | Remainder, ..), _) => {
                        "une division par zéro est possible"
                    }
                    _ => "le calcul peut dépasser son type",
                }
            }
            Kind::Negate(_) if !types.is_real(value.ty) => "le calcul peut dépasser son type",
            Kind::Index(..) => "la case peut manquer",
            Kind::Try(_) => "« try » peut finir la règle",
            Kind::Call(rank, _) | Kind::Rule(rank) => self.rules[*rank]?.1,
            Kind::Invoke(..) | Kind::Action(_) => "l'action reçue peut tout faire",
            Kind::Primitive(primitive, parts) => {
                let is_real = parts.first().is_some_and(|one| types.is_real(one.ty));
                Self::primitive(*primitive, is_real)?
            }
            _ => return None,
        })
    }

    fn primitive(primitive: Primitive, is_real: bool) -> Option<&'static str> {
        use Primitive::*;
        match primitive {
            Magnitude | Sum if is_real => None,
            Smaller | Larger | ToInt | ToReal | ToReal32 | WrapByte | WrapNat16 | WrapNat32
            | WrapAdd | WrapMultiply | BitAnd | BitOr | BitXor | SquareRoot | Sine | Cosine
            | IsFinite | ToText | Starts | Ends | ContainsText | IsPrintable | FindText
            | Before | After | Split | Trim | Characters | Codes | DecodeCodes | Decimal
            | DecimalReal | Utf8 | DecodeUtf8 | Upper | Lower | Reversed | Contains | Find
            | Sorted | SortedBy | Keep | Map | Reduce | Count | Any | All | Get | HasKey
            | HasMember | Keys | Values | Members => None,
            Magnitude | Sum | ToByte | ToNat16 | ToNat32 | ShiftLeft | ShiftRight | Floor
            | Ceiling | Round | Truncate => Some("le résultat peut dépasser son type"),
            SliceText | SliceList => Some("la tranche peut sortir de la valeur"),
            Expect => Some("la condition peut ne pas être remplie"),
            Fixed | Replace | Repeat | PadStart | PadEnd | Joined | Copies | RangeList => {
                Some("la valeur demandée peut être trop grande")
            }
            _ => Some("l'opération agit hors du calcul"),
        }
    }
}

/// Une ligne pour chaque chaîne du programme, dans l'ordre du source. `path` nomme un fichier
/// d'après son rang.
pub fn describe(program: &Program, path: impl Fn(usize) -> String) -> String {
    let events = Events::new(program);
    let mut lines = BTreeMap::new();
    let mut inner = HashSet::new();
    let mut see = |value: &'_ Expression, lines: &mut BTreeMap<_, String>| {
        let at = value.place.position;
        // Une étape du milieu est décrite avec la dernière, qui est vue avant elle.
        if inner.contains(&std::ptr::from_ref(value)) || program.is_library(value.place) {
            return;
        }
        // Le visiteur ne prête chaque calcul que le temps de le montrer.
        let Some(chain) = events.chain_of(value) else {
            return;
        };
        inner.extend(chain.stages.iter().map(|one| std::ptr::from_ref(one.value)));
        if chain.stages.len() == 1 && !chain.reads_integers() {
            return;
        }
        // Une règle à types ouverts existe une fois par emploi : une ligne suffit.
        lines
            .entry((at.file, at.line, at.column))
            .or_insert_with(|| line(&chain, &path));
    };
    for rule in program.rules.iter().chain([&program.script]) {
        for statement in &rule.body {
            statement.visit(&mut |value| see(value, &mut lines));
        }
    }
    lines.into_values().collect()
}

impl Events<'_> {
    /// Comme `chain`, pour un calcul qui n'est prêté qu'un instant.
    fn chain_of<'v>(&'v self, value: &'v Expression) -> Option<Chain<'v>> {
        let shorter: &Events<'v> = self;
        shorter.chain(value)
    }
}

fn line(chain: &Chain<'_>, path: &impl Fn(usize) -> String) -> String {
    let at = |place: Place| {
        let position = place.position;
        let file = path(position.file.into());
        format!("{file}:{}:{}", position.line, position.column)
    };
    let mut names = String::new();
    for (rank, stage) in chain.stages.iter().enumerate() {
        names += match (rank, stage.starts_pass) {
            (0, _) => "",
            (_, true) => " | ",
            _ => " + ",
        };
        names += stage.primitive.name();
    }
    let last = &chain.stages[chain.stages.len() - 1];
    let passes = chain.passes();
    let plural = if chain.stages.len() > 1 { "s" } else { "" };
    let mut text = format!(
        "{} : {} étape{plural} en {passes} parcours, {names}.",
        at(last.value.place),
        chain.stages.len(),
    );
    text += match passes - 1 {
        0 => " Aucune liste intermédiaire.\n",
        1 => " 1 liste intermédiaire.\n",
        _ => " Des listes intermédiaires.\n",
    };
    let mut before: Option<(&Stage<'_>, Event)> = None;
    for stage in &chain.stages {
        if let (true, Some((earlier, (place, reason))), Some((own, other))) =
            (stage.starts_pass, before, stage.event)
        {
            let (own_name, earlier) = (stage.primitive.name(), earlier.primitive.name());
            let _ = writeln!(
                text,
                "    « {own_name} » attend la fin de « {earlier} », car leur ordre se verrait :\n      \
                 {} : dans « {earlier} », {reason}\n      \
                 {} : dans « {own_name} », {other}",
                at(place),
                at(own),
            );
        }
        if let Some(event) = stage.event {
            before = Some((stage, event));
        }
    }
    text
}
