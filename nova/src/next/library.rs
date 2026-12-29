//! Opérations fournies par le langage. Leur signature est écrite en NOVA et lue par la même
//! analyse que celle des programmes. Ce qui peut s'écrire en NOVA est dans `library.nova`.

use super::types::{Kind, Ty, Types};

/// Règles écrites en NOVA, disponibles partout.
pub(crate) const SOURCE: &str = include_str!("library.nova");

/// Dossier réservé aux modules du langage : `bring nova.files` ne lit rien sur le disque.
pub(crate) const FOLDER: &str = "nova/";

/// Ces modules, écrits en NOVA.
const MODULES: [(&str, &str); 13] = [
    ("base64", include_str!("modules/base64.nova")),
    ("bytes", include_str!("modules/bytes.nova")),
    ("csv", include_str!("modules/csv.nova")),
    ("digest", include_str!("modules/digest.nova")),
    ("files", include_str!("modules/files.nova")),
    ("frames", include_str!("modules/frames.nova")),
    ("http", include_str!("modules/http.nova")),
    ("json", include_str!("modules/json.nova")),
    ("net", include_str!("modules/net.nova")),
    ("options", include_str!("modules/options.nova")),
    ("tables", include_str!("modules/tables.nova")),
    ("websocket", include_str!("modules/websocket.nova")),
    ("window", include_str!("modules/window.nova")),
];

/// Fichiers que ces modules embarquent.
const RESOURCES: [(&str, &str); 1] = [("window.html", include_str!("modules/window.html"))];

/// Contenu du fichier du langage que désigne ce chemin, ou les modules qui existent. Rien si ce
/// chemin est celui d'un fichier du programme.
pub(crate) fn file(path: &str) -> Option<Result<&'static str, String>> {
    let name = path.strip_prefix(FOLDER)?;
    let module = name.strip_suffix(".nova");
    let found = MODULES.iter().find(|(known, _)| Some(*known) == module);
    let found = found.or_else(|| RESOURCES.iter().find(|(known, _)| *known == name));
    Some(found.map(|(_, source)| *source).ok_or_else(|| {
        let known: Vec<String> = MODULES
            .iter()
            .map(|(name, _)| format!("nova.{name}"))
            .collect();
        format!("le langage a : {}", known.join(", "))
    }))
}

/// Mots d'autres langages, et l'opération de NOVA qui dit la même chose.
pub(crate) const FAMILIAR: &[(&str, &str)] = &[
    ("print", "show"),
    ("assert", "expect"),
    ("require", "expect"),
    ("println", "show"),
    ("echo", "show"),
    ("append", "add"),
    ("filter", "keep"),
    ("where", "keep"),
    ("select", "map"),
    ("each", "map"),
    ("fold", "reduce"),
    ("exists", "any"),
    ("every", "all"),
    ("includes", "contains"),
    ("indexOf", "find"),
    ("search", "find"),
    ("substring", "slice"),
    ("concat", "joined"),
    ("strip", "trim"),
    ("toUpperCase", "upper"),
    ("toLowerCase", "lower"),
    ("parse", "decimal"),
    ("parseInt", "decimal"),
    ("toString", "text"),
    ("str", "text"),
    ("string", "text"),
    ("float", "real"),
    ("sqrt", "squareRoot"),
    ("pop", "removeLast"),
    ("delete", "remove"),
    ("dequeue", "pull"),
    ("enqueue", "push"),
    ("unwrap", "otherwise"),
    ("now", "nanoseconds"),
    ("encode", "utf8"),
    ("decode", "decodeUtf8"),
];

/// Module des opérations qui touchent au système. Seuls les modules du langage l'emploient.
pub(crate) const HOST: &str = "host";

macro_rules! library {
    ($($module:literal { $($primitive:ident $signature:literal)* })*) => {
        /// Opération que chaque moteur réalise lui-même.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
        pub(crate) enum Primitive {
            $($($primitive,)*)*
        }

        /// Module, signature et opération. Un module vide n'a pas à être écrit.
        pub(crate) const PRIMITIVES: &[(&str, &str, Primitive)] = &[
            $($(($module, $signature, Primitive::$primitive),)*)*
        ];
    };
}

library! {
    "" {
        Show "value any T : show gives nothing"
        Warn "value any T : warn gives nothing"
        Ignore "value any T : ignore gives nothing"
        Expect "condition bool : expect reason text gives nothing"
        ToText "value any T : text gives text"

        Smaller "value any T : min other T gives T"
        Larger "value any T : max other T gives T"
        Magnitude "value any T : abs gives T"
        ToInt "value any T : int gives int"
        ToReal "value any T : real gives real"
        ToReal32 "value any T : real32 gives real32"
        ToByte "value any T : byte gives byte"
        ToNat16 "value any T : nat16 gives nat16"
        ToNat32 "value any T : nat32 gives nat32"
        WrapByte "value any T : wrapByte gives byte"
        WrapNat16 "value any T : wrapNat16 gives nat16"
        WrapNat32 "value any T : wrapNat32 gives nat32"
        WrapAdd "value any T : wrapAdd other T gives T"
        WrapMultiply "value any T : wrapMultiply other T gives T"
        BitAnd "value any T : bitAnd other T gives T"
        BitOr "value any T : bitOr other T gives T"
        BitXor "value any T : bitXor other T gives T"
        ShiftLeft "value any T : shiftLeft count int gives T"
        ShiftRight "value any T : shiftRight count int gives T"
        Floor "value any T : floor gives int"
        Ceiling "value any T : ceiling gives int"
        Round "value any T : round gives int"
        Truncate "value any T : truncate gives int"
        SquareRoot "value any T : squareRoot gives T"
        Sine "value any T : sine gives T"
        Cosine "value any T : cosine gives T"
        IsFinite "value any T : isFinite gives bool"
        Fixed "value any T : fixed digits int gives text"

        Starts "whole text : starts part text gives bool"
        Ends "whole text : ends part text gives bool"
        ContainsText "whole text : contains part text gives bool"
        IsPrintable "whole text : isPrintable gives bool"
        FindText "whole text : find part text gives maybe of int"
        Before "whole text : before part text gives maybe of text"
        After "whole text : after part text gives maybe of text"
        Split "whole text : split part text gives list of text"
        Trim "whole text : trim gives text"
        SliceText "whole text : slice start int, limit int gives text"
        Characters "whole text : characters gives list of text"
        Codes "whole text : codes gives list of int"
        DecodeCodes "content list of int : decodeCodes gives maybe of text"
        Decimal "whole text : decimal gives reading of int"
        DecimalReal "whole text : decimalReal gives reading of real"
        Utf8 "whole text : utf8 gives list of byte"
        DecodeUtf8 "content list of byte : decodeUtf8 gives maybe of text"
        Replace "whole text : replace part text, other text gives text"
        Repeat "whole text : repeat count int gives text"
        Upper "whole text : upper gives text"
        Lower "whole text : lower gives text"
        PadStart "whole text : padStart width int gives text"
        PadEnd "whole text : padEnd width int gives text"
        Joined "parts list of text : joined separator text gives text"

        Copies "value any T : copies count int gives list of T"
        Add "state items list of any T : add value T gives nothing"
        Insert "state items list of any T : insert rank int, value T gives nothing"
        Remove "state items list of any T : remove rank int gives T"
        RemoveLast "state items list of any T : removeLast gives maybe of T"
        Clear "state items list of any T : clear gives nothing"
        Reserve "state items list of any T : reserve count int gives nothing"
        Swap "state items list of any T : swap first int, second int gives nothing"
        SliceList "items list of any T : slice start int, limit int gives list of T"
        Reversed "items list of any T : reversed gives list of T"
        Contains "items list of any T : contains value T gives bool"
        Find "items list of any T : find value T gives maybe of int"
        Sorted "items list of any T : sorted gives list of T"
        SortedBy "items list of any T : sortedBy key (T gives any K) gives list of T"
        Keep "items list of any T : keep test (T gives bool) gives list of T"
        Map "items list of any T : map change (T gives any U) gives list of U"
        Reduce "items list of any T : reduce start any U, step (U, T gives U) gives U"
        Sum "items list of any T : sum gives T"
        Count "items list of any T : count test (T gives bool) gives int"
        Any "items list of any T : any test (T gives bool) gives bool"
        All "items list of any T : all test (T gives bool) gives bool"
        RangeList "items range : list gives list of int"

        Put "state table map of any K, any V : put key K, value V gives nothing"
        Get "table map of any K, any V : get key K gives maybe of V"
        HasKey "table map of any K, any V : has key K gives bool"
        RemoveKey "state table map of any K, any V : remove key K gives maybe of V"
        Keys "table map of any K, any V : keys gives list of K"
        Values "table map of any K, any V : values gives list of V"
        ClearMap "state table map of any K, any V : clear gives nothing"

        AddMember "state members set of any T : add value T gives nothing"
        HasMember "members set of any T : has value T gives bool"
        RemoveMember "state members set of any T : remove value T gives bool"
        Members "members set of any T : values gives list of T"
        ClearSet "state members set of any T : clear gives nothing"

        Push "state line queue of any T : push value T gives nothing"
        Pull "state line queue of any T : pull gives maybe of T"
        ClearQueue "state line queue of any T : clear gives nothing"
    }
    "console" {
        ConsoleLines ": lines gives stream of text"
        ConsoleRows ": rows limit int gives stream of row"
        ConsoleWrite "value text : write gives nothing"
        ConsoleWriteError "value text : writeError gives nothing"
    }
    "program" {
        Arguments ": arguments gives list of text"
        Exit "code int : exit gives nothing"
    }
    "clock" {
        Nanoseconds ": nanoseconds gives int"
        Sleep "milliseconds int : sleep gives nothing"
    }
    "host" {
        FileKind "path text : fileKind gives int"
        FileSame "path text : fileSame other text gives bool"
        FileSize "path text : fileSize gives outcome of int, text"
        FileRead "path text : fileRead limit int gives outcome of list of byte, text"
        FileRows "path text : fileRows limit int gives stream of row"
        FileWrite "path text : fileWrite content list of byte, mode int gives outcome of int, text"
        FileMove "path text : fileMove target text gives outcome of int, text"
        FileRemove "path text : fileRemove gives outcome of int, text"
        FolderList "path text : folderList limit int gives outcome of list of text, text"
        FolderCreate "path text : folderCreate gives outcome of bool, text"
        FolderTemporary "prefix text : folderTemporary gives outcome of text, text"
        NetListen "port int : netListen gives outcome of int, text"
        NetStop ": netStop gives nothing"
        NetConnect "port int : netConnect milliseconds int gives outcome of int, text"
        NetSend "client int : netSend content list of byte gives outcome of int, text"
        NetClose "client int : netClose gives nothing"
        NetNext ": netNext milliseconds int gives int"
        NetClient ": netClient gives int"
        NetContent ": netContent gives list of byte"
        NetReason ": netReason gives text"
    }
}

/// Condition que remplit le type reçu, en plus de suivre la signature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Need {
    Data,
    Number,
    Integer,
    Real,
    Ordered,
    Key,
    Comparable,
}

impl Need {
    pub(crate) fn is_met(self, types: &mut Types, ty: Ty) -> bool {
        ty == Ty::UNKNOWN
            || match self {
                Need::Data | Need::Comparable => types.is_data(ty) || ty == Ty::RANGE,
                Need::Number => types.is_number(ty),
                Need::Integer => types.bounds(ty).is_some(),
                Need::Real => types.is_real(ty),
                Need::Ordered => types.is_ordered(ty),
                Need::Key => types.is_key(ty),
            }
    }

    /// Ce qui est attendu, dans un message.
    pub(crate) const fn describe(self) -> &'static str {
        match self {
            Need::Data | Need::Comparable => "une valeur",
            Need::Number => "un nombre",
            Need::Integer => "un entier",
            Need::Real => "un réel",
            Need::Ordered => "un nombre ou un texte",
            Need::Key => "un type sans réel, utilisable comme clé",
        }
    }
}

impl Primitive {
    /// Condition sur le type au choix de la signature : son rang, puis ce qu'il doit être.
    pub(crate) const fn need(self) -> Option<(usize, Need)> {
        use Primitive::*;
        Some(match self {
            Show | Warn | Ignore | ToText | Copies | Add | Insert | Push => (0, Need::Data),
            Smaller | Larger | Sorted => (0, Need::Ordered),
            SortedBy => (1, Need::Ordered),
            Magnitude | ToReal | ToReal32 | Sum => (0, Need::Number),
            ToInt | ToByte | ToNat16 | ToNat32 | WrapByte | WrapNat16 | WrapNat32 | WrapAdd
            | WrapMultiply | BitAnd | BitOr | BitXor | ShiftLeft | ShiftRight => (0, Need::Integer),
            Floor | Ceiling | Round | Truncate | SquareRoot | Sine | Cosine | IsFinite | Fixed => {
                (0, Need::Real)
            }
            Contains | Find => (0, Need::Comparable),
            Put | Get | HasKey | RemoveKey | AddMember | HasMember | RemoveMember => (0, Need::Key),
            _ => return None,
        })
    }

    /// Nom de l'opération, tel qu'il suit « : ».
    pub(crate) fn name(self) -> &'static str {
        let (_, signature, _) = PRIMITIVES[self as usize];
        let after = signature
            .split_once(": ")
            .map_or(signature, |(_, after)| after);
        after.split(' ').next().unwrap_or(after)
    }

    /// Vrai si l'opération change sur place la valeur qu'elle reçoit.
    pub(crate) fn changes_receiver(self) -> bool {
        let (_, signature, primitive) = PRIMITIVES[self as usize];
        debug_assert_eq!(primitive, self);
        signature.starts_with("state ")
    }

    /// Vrai si l'appel ne revient jamais.
    pub(crate) const fn is_final(self) -> bool {
        matches!(self, Primitive::Exit)
    }
}

/// Vrai si une liste peut remplacer ce type dans un parcours en chaîne : `1 to 10 : map f`.
pub(crate) fn reads_as_list(types: &mut Types, ty: Ty) -> Option<Ty> {
    matches!(types.kind(ty), Kind::Range).then(|| types.list(Ty::INT))
}
