//! Opérations du langage, telles que `support.rs` les réalise.

use super::body::{Body, matched};
use crate::next::fusion::Chain;
use crate::next::library::Primitive;
use crate::next::typed::{Expression, Kind};
use crate::next::types::{self, Ty};

impl<'p> Body<'_, 'p> {
    /// Applique une primitive. `value` est le calcul entier, pour son type et son endroit.
    pub(super) fn operate(
        &mut self,
        value: &'p Expression,
        primitive: Primitive,
        arguments: &'p [Expression],
    ) -> String {
        use Primitive::*;
        if primitive.changes_receiver() {
            return self.operate_on(value, primitive, arguments);
        }
        let chain = self.emitter.events.and_then(|events| events.chain(value));
        if let Some(chain) = chain.filter(Chain::is_joined) {
            return self.join_passes(&chain);
        }
        let types = self.emitter.types();
        let first = arguments.first();
        let ty = first.map_or(Ty::NOTHING, |one| one.ty);
        let is_real = types.is_real(ty);
        macro_rules! own {
            ($rank:literal) => {
                self.own(&arguments[$rank])
            };
        }
        macro_rules! view {
            ($rank:literal) => {
                self.sequence(&arguments[$rank])
            };
        }
        macro_rules! text {
            ($rank:literal) => {
                self.text(&arguments[$rank])
            };
        }
        macro_rules! site {
            () => {
                self.site(value.place)
            };
        }
        match primitive {
            Show if ty == Ty::INT => format!("show_int({})", own!(0)),
            Show => self.display("show", &arguments[0]),
            Warn => self.display("warn", &arguments[0]),
            Ignore => format!("{{ let _ = {}; }}", own!(0)),
            Expect => {
                let (condition, reason) = (own!(0), text!(1));
                let site = site!();
                // La raison ne se calcule que si elle sert, quand personne ne peut le voir.
                let is_hidden = self
                    .emitter
                    .events
                    .is_some_and(|e| e.is_hidden(&arguments[1]));
                if is_hidden {
                    format!("{{ if !{condition} {{ stop(rt::unmet({reason}), {site}); }} }}")
                } else {
                    let name = self.fresh("c");
                    format!(
                        "{{ let {name}: bool = {condition}; let reason: &str = {reason}; \
                         if !{name} {{ stop(rt::unmet(reason), {site}); }} }}"
                    )
                }
            }
            ToText if ty == Ty::TEXT => own!(0),
            ToText => format!("Text::Owned({})", self.join(arguments)),

            Smaller => format!("smaller({}, {})", own!(0), own!(1)),
            Larger => format!("larger({}, {})", own!(0), own!(1)),
            Magnitude if is_real => format!("({}).abs()", own!(0)),
            Magnitude => format!("({}).magnitude({})", own!(0), site!()),
            ToInt => self.wide(&arguments[0]),
            ToReal => match types.kind(ty) {
                types::Kind::Real => own!(0),
                _ => format!("({} as f64)", own!(0)),
            },
            ToReal32 => format!("({} as f32)", own!(0)),
            ToByte => format!("narrow::<u8>({}, {})", self.wide(&arguments[0]), site!()),
            ToNat16 => format!("narrow::<u16>({}, {})", self.wide(&arguments[0]), site!()),
            ToNat32 => format!("narrow::<u32>({}, {})", self.wide(&arguments[0]), site!()),
            WrapByte => format!("({} as u8)", own!(0)),
            WrapNat16 => format!("({} as u16)", own!(0)),
            WrapNat32 => format!("({} as u32)", own!(0)),
            WrapAdd => format!("({}).wrapping_add({})", own!(0), own!(1)),
            WrapMultiply => format!("({}).wrapping_mul({})", own!(0), own!(1)),
            BitAnd => format!("({} & {})", own!(0), own!(1)),
            BitOr => format!("({} | {})", own!(0), own!(1)),
            BitXor => format!("({} ^ {})", own!(0), own!(1)),
            ShiftLeft => format!("({}).left({}, {})", own!(0), own!(1), site!()),
            ShiftRight => format!("({}).right({}, {})", own!(0), own!(1), site!()),
            Floor => format!(
                "or_stop(rt::whole({}.floor()), {})",
                self.long(&arguments[0]),
                site!()
            ),
            Ceiling => format!(
                "or_stop(rt::whole({}.ceil()), {})",
                self.long(&arguments[0]),
                site!()
            ),
            Truncate => format!(
                "or_stop(rt::whole({}.trunc()), {})",
                self.long(&arguments[0]),
                site!()
            ),
            Round => format!(
                "or_stop(rt::round({}), {})",
                self.long(&arguments[0]),
                site!()
            ),
            SquareRoot => format!("({}).sqrt()", own!(0)),
            Sine => format!("({}).sin()", own!(0)),
            Cosine => format!("({}).cos()", own!(0)),
            IsFinite => format!("({}).is_finite()", own!(0)),
            Fixed => {
                let (long, digits) = (self.long(&arguments[0]), own!(1));
                format!(
                    "Text::Owned(or_stop(rt::fixed({long}, {digits}), {}))",
                    site!()
                )
            }

            Starts => format!("starts({}, {})", text!(0), text!(1)),
            Ends => format!("ends({}, {})", text!(0), text!(1)),
            ContainsText => format!("find_text({}, {}).is_some()", text!(0), text!(1)),
            IsPrintable => format!("rt::is_printable({})", text!(0)),
            FindText => format!("find_text({}, {})", text!(0), text!(1)),
            Before => format!("before({}, {})", view!(0), text!(1)),
            After => format!("after({}, {})", view!(0), text!(1)),
            Split => format!("split({}, {})", view!(0), text!(1)),
            Trim => format!("trim({})", view!(0)),
            SliceText => {
                format!(
                    "slice_text({}, {}, {}, {})",
                    view!(0),
                    own!(1),
                    own!(2),
                    site!()
                )
            }
            Characters => format!("characters({})", view!(0)),
            Codes => format!("codes({})", text!(0)),
            DecodeCodes => format!("decode_codes({})", view!(0)),
            Decimal => format!("rt::decimal({})", text!(0)),
            DecimalReal => format!("rt::decimal_real({})", text!(0)),
            Utf8 => format!("bytes({}).to_vec()", text!(0)),
            DecodeUtf8 => format!("decode_utf8({})", view!(0)),
            Replace => {
                format!(
                    "Text::Owned(rt::replace({}, {}, {}))",
                    text!(0),
                    text!(1),
                    text!(2)
                )
            }
            Repeat => {
                let repeated = format!("rt::repeat({}, {})", text!(0), own!(1));
                format!("Text::Owned(or_stop({repeated}, {}))", site!())
            }
            Upper => format!("Text::Owned(({}).to_uppercase())", text!(0)),
            Lower => format!("Text::Owned(({}).to_lowercase())", text!(0)),
            PadStart => format!("pad_start({}, {}, {})", text!(0), own!(1), site!()),
            PadEnd => format!("pad_end({}, {}, {})", text!(0), own!(1), site!()),
            Joined => format!("joined({}, {}, {})", view!(0), text!(1), site!()),

            Copies => format!("copies({}, {}, {})", own!(0), own!(1), site!()),
            SliceList => {
                format!(
                    "slice_list({}, {}, {}, {})",
                    view!(0),
                    own!(1),
                    own!(2),
                    site!()
                )
            }
            Reversed => format!("reversed({})", view!(0)),
            Contains => format!("({}).contains({})", view!(0), self.key(&arguments[1])),
            Find => format!("find({}, {})", view!(0), self.key(&arguments[1])),
            Sorted => format!("sorted({})", own!(0)),
            SortedBy => {
                let list = own!(0);
                format!(
                    "sorted_by({list}, {})",
                    self.element_action(&arguments[1], None)
                )
            }
            Keep | Map | Count | Any | All => self.walk(primitive, arguments),
            Reduce => {
                let (list, start) = (view!(0), own!(1));
                let action = self.element_action(&arguments[2], Some(arguments[1].ty));
                format!("reduce({list}, {start}, {action})")
            }
            Sum if value.ty == Ty::REAL => format!("sum_real({})", view!(0)),
            Sum if types.is_real(value.ty) => format!("sum_real32({})", view!(0)),
            Sum => format!("sum({}, {})", view!(0), site!()),
            RangeList => format!("({}).list({})", own!(0), site!()),

            Get => format!("({}).get({}).cloned()", view!(0), self.key(&arguments[1])),
            HasKey | HasMember => {
                format!("({}).get({}).is_some()", view!(0), self.key(&arguments[1]))
            }
            Keys | Members => format!("keys({})", view!(0)),
            Values => format!("values({})", view!(0)),

            ConsoleWrite => self.display("write", &arguments[0]),
            ConsoleWriteError => self.display("write_error", &arguments[0]),
            Arguments => "arguments()".to_string(),
            Exit => format!("exit({}, {})", own!(0), site!()),
            Nanoseconds => "nanoseconds()".to_string(),

            ConsoleLines => "Stream::Lines".to_string(),
            ConsoleRows => format!("rows({}, {})", own!(0), site!()),
            Sleep => format!("sleep({})", own!(0)),
            FileKind => format!("file_kind({})", text!(0)),
            FileSame => format!("file_same({}, {})", text!(0), text!(1)),
            FileSize => format!("file_size({})", text!(0)),
            FileRead => format!("file_read({}, {}, {})", text!(0), own!(1), site!()),
            FileRows => format!("file_rows({}, {}, {})", text!(0), own!(1), site!()),
            FileWrite => format!("file_write({}, {}, {})", text!(0), view!(1), own!(2)),
            FileMove => format!("file_move({}, {})", text!(0), text!(1)),
            FileRemove => format!("file_remove({})", text!(0)),
            FolderList => format!("folder_list({}, {}, {})", text!(0), own!(1), site!()),
            FolderCreate => format!("folder_create({})", text!(0)),
            FolderTemporary => format!("folder_temporary({})", text!(0)),
            NetListen => format!("net_listen({})", own!(0)),
            NetStop => "net_stop()".to_string(),
            NetConnect => format!("net_connect({}, {})", own!(0), own!(1)),
            NetSend => format!("net_send({}, {})", own!(0), view!(1)),
            NetClose => format!("net_close({})", own!(0)),
            NetNext => format!("net_next({})", own!(0)),
            NetClient => "net_client()".to_string(),
            NetContent => "net_content()".to_string(),
            NetReason => "net_reason()".to_string(),
            other => unreachable!("{other:?} est traitée ailleurs"),
        }
    }

    /// Entier de n'importe quelle largeur, sur 64 bits.
    fn wide(&mut self, value: &'p Expression) -> String {
        let written = self.own(value);
        match value.ty {
            Ty::INT => written,
            _ => format!("i64::from({written})"),
        }
    }

    /// Réel de n'importe quelle largeur, sur 64 bits.
    pub(super) fn long(&mut self, value: &'p Expression) -> String {
        let written = self.own(value);
        match value.ty {
            Ty::REAL => format!("({written})"),
            _ => format!("f64::from({written})"),
        }
    }

    /// Donne à `operation` le texte que `show` écrit pour cette valeur.
    fn display(&mut self, operation: &str, value: &'p Expression) -> String {
        match &value.kind {
            Kind::Join(parts) => self.passing(operation, parts),
            _ if value.ty == Ty::TEXT => format!("{operation}({})", self.text(value)),
            _ => self.passing(operation, std::slice::from_ref(value)),
        }
    }

    /// Change une collection sur place. Tout le reste est calculé avant.
    fn operate_on(
        &mut self,
        value: &'p Expression,
        primitive: Primitive,
        arguments: &'p [Expression],
    ) -> String {
        use Primitive::*;
        let (target, rest) = (&arguments[0], &arguments[1..]);
        let (mut names, mut values) = self.indices(target);
        let place = self.path(target, &mut names.clone().into_iter());
        let mut given = Vec::new();
        for argument in rest {
            // Une clé cherchée se lit, une valeur ajoutée se donne.
            let is_read = matches!(primitive, RemoveKey | RemoveMember);
            values.push(if is_read {
                self.key(argument)
            } else {
                self.own(argument)
            });
            names.push(self.fresh("a"));
            given.push(names[names.len() - 1].clone());
        }
        let site = self.site(value.place);
        let call = match primitive {
            Add => format!("{place}.push({})", given[0]),
            Insert => format!("insert(&mut {place}, {}, {}, {site})", given[0], given[1]),
            Remove => format!("remove(&mut {place}, {}, {site})", given[0]),
            RemoveLast => format!("{place}.pop()"),
            Clear | ClearMap | ClearSet | ClearQueue => format!("{place}.clear()"),
            Reserve => format!("reserve(&mut {place}, {}, {site})", given[0]),
            Swap => format!("swap(&mut {place}, {}, {}, {site})", given[0], given[1]),
            Put => format!("{{ {place}.insert({}, {}); }}", given[0], given[1]),
            RemoveKey => format!("{place}.remove({})", given[0]),
            AddMember => format!("add_member(&mut {place}, {})", given[0]),
            RemoveMember => format!("{place}.remove({}).is_some()", given[0]),
            Push => format!("{place}.push_back({})", given[0]),
            Pull => format!("{place}.pop_front()"),
            other => unreachable!("{other:?} ne change rien sur place"),
        };
        matched(&names, &values, &call)
    }

    /// Parcours d'une liste avec une action. Une liste qui vient d'être calculée est réemployée.
    fn walk(&mut self, primitive: Primitive, arguments: &'p [Expression]) -> String {
        let (list, action) = (&arguments[0], &arguments[1]);
        let is_kept = self.is_place(list) && !self.leaves_as(list);
        let owner = match is_kept {
            true => self.sequence(list),
            false => self.own(list),
        };
        let action = self.element_action(action, None);
        match (primitive, is_kept) {
            (Primitive::Keep, true) => format!("keep({owner}, {action})"),
            (Primitive::Keep, false) => format!("keep_own({owner}, {action})"),
            (Primitive::Map, true) => format!("map({owner}, {action})"),
            (Primitive::Map, false) => format!("map_own({owner}, {action})"),
            (Primitive::Count, true) => format!("count({owner}, {action})"),
            (Primitive::Count, false) => format!("count(&{owner}, {action})"),
            (Primitive::Any, _) => format!("({owner}).iter().any({action})"),
            _ => format!("({owner}).iter().all({action})"),
        }
    }

    /// Une chaîne d'étapes, réunies en aussi peu de parcours que `fusion.rs` le permet.
    fn join_passes(&mut self, chain: &Chain<'p>) -> String {
        let source = chain.source;
        // Vrai si le parcours donne les valeurs elles-mêmes, et non des références.
        let mut is_own = true;
        let mut items = match &source.kind {
            Kind::Primitive(Primitive::RangeList, span) => {
                let (span, site) = (self.own(&span[0]), self.site(source.place));
                format!("({span}).counted({site})")
            }
            _ if self.is_place(source) && !self.leaves_as(source) => {
                is_own = false;
                format!("({}).iter()", self.sequence(source))
            }
            _ => format!("({}).into_iter()", self.own(source)),
        };
        let mut has_event = false;
        for (rank, stage) in chain.stages.iter().enumerate() {
            if rank > 0 && stage.starts_pass {
                items = format!("{}.into_iter()", gathered(&items, is_own));
                (is_own, has_event) = (true, false);
            }
            items = match stage.primitive {
                Primitive::Keep => {
                    let action = self.element_action(&stage.given[0], None);
                    format!("keep_each({items}, {action})")
                }
                Primitive::Map => {
                    is_own = true;
                    let action = self.element_action(&stage.given[0], None);
                    format!("map_each({items}, {action})")
                }
                Primitive::Sum => {
                    let copied = if is_own { "" } else { ".copied()" };
                    if self.emitter.types().is_real(stage.value.ty) {
                        return format!("{items}{copied}.fold(0.0, |total, value| total + value)");
                    }
                    let site = self.site(stage.value.place);
                    return format!("sum_each({items}{copied}, {site})");
                }
                Primitive::Reduce => {
                    let start = self.own(&stage.given[0]);
                    let total = Some(stage.given[0].ty);
                    let action = self.element_action(&stage.given[1], total);
                    return format!("reduce_each({items}, {start}, {action})");
                }
                Primitive::Count => {
                    let action = self.element_action(&stage.given[0], None);
                    return format!("(keep_each({items}, {action}).count() as i64)");
                }
                primitive => {
                    let is_any = primitive == Primitive::Any;
                    let action = self.element_action(&stage.given[0], None);
                    return format!("is_met({items}, {action}, {is_any}, {has_event})");
                }
            };
            has_event |= stage.event.is_some();
        }
        gathered(&items, is_own)
    }

    /// Action appliquée à chaque élément, reçu par référence. `total` est le type d'une première
    /// valeur, donnée d'une étape à la suivante.
    fn element_action(&mut self, action: &'p Expression, total: Option<Ty>) -> String {
        let types::Kind::Action(parameters, result) = self.emitter.types().kind(action.ty) else {
            unreachable!("une action a le type d'une action");
        };
        let mut written = Vec::new();
        let mut text = String::new();
        let mut names = Vec::new();
        for (rank, ty) in parameters.iter().enumerate() {
            let (name, kind) = (self.fresh("p"), self.emitter.type_name(*ty));
            let is_total = rank == 0 && total.is_some();
            let is_scalar = self.emitter.is_scalar(*ty);
            written.push(match is_total {
                true => format!("{name}: {kind}"),
                false => format!("{name}: &{kind}"),
            });
            if is_total != is_scalar {
                let sign = if is_scalar { "*" } else { "&" };
                text += &format!("let {name} = {sign}{name}; ");
            }
            names.push(name);
        }
        let result = self.emitter.type_name(*result);
        let body = self.applied(action, &names);
        format!("|{}| -> {result} {{ {text}{body} }}", written.join(", "))
    }

    /// Vrai si ce sont les instructions du programme, et non une règle.
    pub(super) fn is_script(&self) -> bool {
        std::ptr::eq(self.rule, &self.emitter.program.script)
    }
}

/// Liste des valeurs d'un parcours.
fn gathered(items: &str, is_own: bool) -> String {
    let cloned = if is_own { "" } else { ".cloned()" };
    format!("{items}{cloned}.collect::<Vec<_>>()")
}
