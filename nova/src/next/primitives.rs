//! Opérations du langage, telles que l'interpréteur les réalise.

use std::collections::VecDeque;
use std::rc::Rc;

use super::interpreter::{Machine, System, Unwind};
use super::library::Primitive;
use super::runtime::{self as rt, Fault, MAX_LENGTH, MAX_TEXT};
use super::syntax::Place;
use super::types::{Kind, Ty};
use super::value::{Stream, Value, compare, sort_order};

type Run<'p, T> = Result<T, Unwind<'p>>;

/// Rang de la première valeur qui convient, comme réponse de `find`.
fn rank<'p>(found: Option<usize>) -> Value<'p> {
    Value::maybe(found.map(|rank| Value::Int(rank as i64)))
}

fn texts<'p>(parts: &[&str]) -> Value<'p> {
    Value::list(parts.iter().map(|part| Value::text(part)).collect())
}

/// Change une collection sur place. Les autres valeurs sont déjà calculées.
pub(super) fn change<'p>(
    primitive: Primitive,
    target: &mut Value<'p>,
    values: Vec<Value<'p>>,
) -> Result<Value<'p>, Fault> {
    let mut values = values.into_iter();
    let mut next = || values.next().unwrap_or(Value::Nothing);
    match target {
        Value::List(list) => {
            let list = Rc::make_mut(list);
            let cell = |index: i64, length: usize| {
                let rank = usize::try_from(index).ok().filter(|rank| *rank < length);
                rank.ok_or_else(|| rt::missing_cell(index, length))
            };
            match primitive {
                Primitive::Add => list.push(next()),
                Primitive::Insert => {
                    let index = next().as_int();
                    // Une case de plus : insérer à la fin est permis.
                    let rank = cell(index, list.len() + 1);
                    let rank = rank.map_err(|_| rt::missing_cell(index, list.len()))?;
                    list.insert(rank, next());
                }
                Primitive::Remove => return Ok(list.remove(cell(next().as_int(), list.len())?)),
                Primitive::RemoveLast => return Ok(Value::maybe(list.pop())),
                Primitive::Clear => list.clear(),
                Primitive::Reserve => {
                    let count = rt::length_of(next().as_int(), MAX_LENGTH)?;
                    list.reserve(count.saturating_sub(list.len()));
                }
                Primitive::Swap => {
                    let first = cell(next().as_int(), list.len())?;
                    let second = cell(next().as_int(), list.len())?;
                    list.swap(first, second);
                }
                other => unreachable!("{other:?} ne change pas une liste"),
            }
        }
        Value::Map(table) => {
            let table = Rc::make_mut(table);
            match primitive {
                Primitive::Put => {
                    let key = next();
                    table.insert(key, next());
                }
                Primitive::RemoveKey => return Ok(Value::maybe(table.remove(&next()))),
                _ => table.clear(),
            }
        }
        Value::Set(table) => {
            let table = Rc::make_mut(table);
            match primitive {
                Primitive::AddMember => {
                    let member = next();
                    if table.get(&member).is_none() {
                        table.insert(member, ());
                    }
                }
                Primitive::RemoveMember => {
                    return Ok(Value::Bool(table.remove(&next()).is_some()));
                }
                _ => table.clear(),
            }
        }
        Value::Queue(queue) => {
            let queue = Rc::make_mut(queue);
            match primitive {
                Primitive::Push => queue.push_back(next()),
                Primitive::Pull => return Ok(Value::maybe(queue.pop_front())),
                _ => queue.clear(),
            }
        }
        other => unreachable!("{other:?} ne change pas sur place"),
    }
    Ok(Value::Nothing)
}

impl<'p, S: System> Machine<'p, S> {
    /// Applique une primitive à ses valeurs. `received` est le type de la première.
    pub(super) fn operate(
        &mut self,
        primitive: Primitive,
        received: Ty,
        result: Ty,
        values: Vec<Value<'p>>,
        place: Place,
    ) -> Run<'p, Value<'p>> {
        use Primitive::*;
        let types = &self.program().types;
        let stop = |fault: Fault| Unwind::Fault(Box::new((fault, place)));
        match primitive {
            Show => {
                self.show(&values[0], received)?;
                return Ok(Value::Nothing);
            }
            Warn => {
                let (mut text, mut line) = (String::new(), Vec::new());
                self.program().write(&values[0], received, &mut text);
                rt::write_line(&text, &mut line);
                self.write_error(&line)?;
                return Ok(Value::Nothing);
            }
            ConsoleWrite => {
                self.write(values[0].as_text())?;
                return Ok(Value::Nothing);
            }
            ConsoleWriteError => {
                self.write_error(values[0].as_text().as_bytes())?;
                return Ok(Value::Nothing);
            }
            Exit => {
                let code = values[0].as_int();
                let known = u8::try_from(code).map_err(|_| stop(rt::out_of_type(code, "byte")))?;
                return Err(Unwind::Exit(known));
            }
            Arguments => {
                let arguments: Vec<&str> = self.arguments().iter().map(|one| &**one).collect();
                return Ok(texts(&arguments));
            }
            Nanoseconds => return Ok(Value::Int(self.system().nanoseconds())),
            _ if primitive >= Sleep => return self.serve(primitive, &values, place),
            Keep | Map | Reduce | Count | Any | All | SortedBy => {
                return self.walk(primitive, values, place);
            }
            _ => {}
        }
        let is_other = matches!(primitive, Copies | ToText | ConsoleRows);
        if types.is_number(received) && !is_other {
            return self
                .calculate_with(primitive, received, &values)
                .map_err(stop);
        }
        self.transform(primitive, received, result, &values)
            .map_err(stop)
    }

    /// Nombres : conversions, bits et fonctions.
    fn calculate_with(
        &self,
        primitive: Primitive,
        ty: Ty,
        values: &[Value<'p>],
    ) -> Result<Value<'p>, Fault> {
        use Primitive::*;
        let types = &self.program().types;
        let second = values.get(1);
        match primitive {
            Ignore => return Ok(Value::Nothing),
            Smaller | Larger => {
                let other = second.unwrap_or(&values[0]);
                let order = compare(other, &values[0]);
                let is_better = match primitive {
                    Smaller => order.is_some_and(std::cmp::Ordering::is_lt),
                    _ => order.is_some_and(std::cmp::Ordering::is_gt),
                };
                return Ok(if is_better { other } else { &values[0] }.clone());
            }
            _ => {}
        }
        if types.is_real(ty) {
            let value = values[0].as_real();
            let is_short = *types.kind(ty) == Kind::Real32;
            let round = |value: f64| match is_short {
                true => Value::Real(f64::from(value as f32)),
                false => Value::Real(value),
            };
            // Une fonction sur 32 bits se calcule sur 32 bits, comme le fait le code natif.
            let each = |long: fn(f64) -> f64, short: fn(f32) -> f32| match is_short {
                true => Value::Real(f64::from(short(value as f32))),
                false => Value::Real(long(value)),
            };
            return Ok(match primitive {
                Magnitude => Value::Real(value.abs()),
                ToReal => Value::Real(value),
                ToReal32 => Value::Real(f64::from(value as f32)),
                Floor => Value::Int(rt::whole(value.floor())?),
                Ceiling => Value::Int(rt::whole(value.ceil())?),
                Round => Value::Int(rt::round(value)?),
                Truncate => Value::Int(rt::whole(value.trunc())?),
                SquareRoot => round(value.sqrt()),
                Sine => each(f64::sin, f32::sin),
                Cosine => each(f64::cos, f32::cos),
                IsFinite => Value::Bool(value.is_finite()),
                Fixed => {
                    let digits = second.map_or(0, Value::as_int);
                    Value::text(&rt::fixed(value, digits)?)
                }
                other => unreachable!("{other:?} ne s'applique pas à un réel"),
            });
        }
        let value = values[0].as_int();
        let (low, high) = types.bounds(ty).unwrap_or((i64::MIN, i64::MAX));
        let bits: u32 = match high {
            i64::MAX => 64,
            _ => 64 - high.leading_zeros(),
        };
        // Bits d'une largeur, relus comme un entier de ce type.
        let wrap = |value: i64, bits: u32| match bits {
            64 => value,
            _ => value & ((1 << bits) - 1),
        };
        let convert = |target: Ty| {
            let (low, high) = types.bounds(target).unwrap_or((low, high));
            let is_inside = (low..=high).contains(&value);
            let refused = || rt::out_of_type(value, &types.name(target));
            is_inside.then_some(Value::Int(value)).ok_or_else(refused)
        };
        let shift = || {
            let count = second.map_or(0, Value::as_int);
            let known = u32::try_from(count).ok().filter(|count| *count < bits);
            known.ok_or_else(|| rt::wrong_shift(count, bits))
        };
        let other = second.map_or(0, |value| match value {
            Value::Int(value) => *value,
            _ => 0,
        });
        Ok(match primitive {
            Magnitude => {
                let positive = value.checked_abs();
                Value::Int(positive.ok_or_else(rt::negation_overflow)?)
            }
            ToInt => Value::Int(value),
            ToReal => Value::Real(value as f64),
            ToReal32 => Value::Real(f64::from(value as f32)),
            ToByte => convert(Ty::BYTE)?,
            ToNat16 => convert(Ty::NAT16)?,
            ToNat32 => convert(Ty::NAT32)?,
            WrapByte => Value::Int(wrap(value, 8)),
            WrapNat16 => Value::Int(wrap(value, 16)),
            WrapNat32 => Value::Int(wrap(value, 32)),
            WrapAdd => Value::Int(wrap(value.wrapping_add(other), bits)),
            WrapMultiply => Value::Int(wrap(value.wrapping_mul(other), bits)),
            BitAnd => Value::Int(value & other),
            BitOr => Value::Int(value | other),
            BitXor => Value::Int(value ^ other),
            ShiftLeft => Value::Int(wrap(value.wrapping_shl(shift()?), bits)),
            ShiftRight => Value::Int(value >> shift()?),
            other => unreachable!("{other:?} ne s'applique pas à un entier"),
        })
    }

    /// Textes et collections, lus sans être changés.
    fn transform(
        &mut self,
        primitive: Primitive,
        received: Ty,
        result: Ty,
        values: &[Value<'p>],
    ) -> Result<Value<'p>, Fault> {
        use Primitive::*;
        let first = values.first().unwrap_or(&Value::Nothing);
        let text = |rank: usize| values[rank].as_text();
        let int = |rank: usize| values[rank].as_int();
        Ok(match primitive {
            Ignore => Value::Nothing,
            Expect if first.as_bool() => Value::Nothing,
            Expect => return Err(rt::unmet(text(1))),
            ToText => {
                let mut text = String::new();
                self.program().write(first, received, &mut text);
                Value::text(&text)
            }
            Copies => Value::list(vec![first.clone(); self.length(&values[1])?]),
            Smaller | Larger => {
                let order = compare(&values[1], first);
                let is_better = match primitive {
                    Smaller => order.is_some_and(std::cmp::Ordering::is_lt),
                    _ => order.is_some_and(std::cmp::Ordering::is_gt),
                };
                if is_better { &values[1] } else { first }.clone()
            }

            Starts => Value::Bool(text(0).starts_with(text(1))),
            Ends => Value::Bool(text(0).ends_with(text(1))),
            ContainsText => Value::Bool(rt::find(text(0), text(1)).is_some()),
            IsPrintable => Value::Bool(rt::is_printable(text(0))),
            FindText => rank(rt::find(text(0), text(1))),
            Before => Value::maybe(rt::cut(text(0), text(1)).map(|(one, _)| Value::text(one))),
            After => Value::maybe(rt::cut(text(0), text(1)).map(|(_, one)| Value::text(one))),
            Split => texts(&rt::split(text(0), text(1))),
            Trim => Value::text(rt::trim(text(0))),
            SliceText => Value::text(rt::slice(text(0), int(1), int(2))?),
            Characters => {
                let mut buffer = [0; 4];
                let characters = text(0).chars();
                let characters = characters.map(|c| Value::text(c.encode_utf8(&mut buffer)));
                Value::list(characters.collect())
            }
            Codes => {
                let codes = text(0).chars().map(|c| Value::Int(i64::from(u32::from(c))));
                Value::list(codes.collect())
            }
            DecodeCodes => {
                let codes = first.as_list().iter().map(Value::as_int);
                Value::maybe(rt::from_codes(codes).map(|text| Value::text(&text)))
            }
            Decimal => Value::maybe(rt::decimal(text(0)).map(Value::Int)),
            DecimalReal => Value::maybe(rt::decimal_real(text(0)).map(Value::Real)),
            Utf8 => {
                let bytes = text(0).bytes().map(|byte| Value::Int(i64::from(byte)));
                Value::list(bytes.collect())
            }
            DecodeUtf8 => {
                let bytes = first.as_list().iter().map(|byte| byte.as_int() as u8);
                let text = String::from_utf8(bytes.collect()).ok();
                Value::maybe(text.map(|text| Value::text(&text)))
            }
            Replace => Value::text(&rt::replace(text(0), text(1), text(2))),
            Repeat => Value::text(&rt::repeat(text(0), int(1))?),
            Upper => Value::text(&text(0).to_uppercase()),
            Lower => Value::text(&text(0).to_lowercase()),
            PadStart => Value::text(&(rt::padding(text(0), int(1))? + text(0))),
            PadEnd => Value::text(&(text(0).to_string() + &rt::padding(text(0), int(1))?)),
            Joined => {
                let parts: Vec<&str> = first.as_list().iter().map(Value::as_text).collect();
                let length: usize = parts.iter().map(|part| part.len()).sum();
                let separators = text(1).len().saturating_mul(parts.len());
                if length.saturating_add(separators) > MAX_TEXT {
                    return Err(rt::wrong_length(length as i64, MAX_TEXT));
                }
                Value::text(&parts.join(text(1)))
            }

            SliceList => {
                let list = first.as_list();
                Value::list(list[rt::part_of(int(1), int(2), list.len())?].to_vec())
            }
            Reversed => Value::list(first.as_list().iter().rev().cloned().collect()),
            Contains => Value::Bool(first.as_list().contains(&values[1])),
            Find => rank(first.as_list().iter().position(|one| *one == values[1])),
            Sorted => {
                let mut list = first.as_list().to_vec();
                list.sort_by(sort_order);
                Value::list(list)
            }
            Sum => {
                let start = match self.program().types.is_real(result) {
                    true => Value::Real(0.0),
                    false => Value::Int(0),
                };
                let mut list = first.as_list().iter();
                list.try_fold(start, |total, value| self.add(total, value.clone(), result))?
            }
            RangeList => match first {
                Value::Range(start, end, is_inclusive) => {
                    let end = i128::from(*end) + i128::from(*is_inclusive);
                    let count = (end - i128::from(*start)).max(0);
                    let count = i64::try_from(count).unwrap_or(i64::MAX);
                    let count = rt::length_of(count, MAX_LENGTH)? as i64;
                    Value::list((0..count).map(|rank| Value::Int(start + rank)).collect())
                }
                other => unreachable!("intervalle attendu, {other:?} trouvé"),
            },

            Get | HasKey => match first {
                Value::Map(table) if primitive == Get => {
                    Value::maybe(table.get(&values[1]).cloned())
                }
                Value::Map(table) => Value::Bool(table.get(&values[1]).is_some()),
                other => unreachable!("dictionnaire attendu, {other:?} trouvé"),
            },
            Keys | Values => match first {
                Value::Map(table) => {
                    let pairs = table.iter();
                    let pairs =
                        pairs.map(|(key, value)| if primitive == Keys { key } else { value });
                    Value::list(pairs.cloned().collect())
                }
                other => unreachable!("dictionnaire attendu, {other:?} trouvé"),
            },
            HasMember | Members => match first {
                Value::Set(table) if primitive == Members => {
                    Value::list(table.iter().map(|(value, ())| value.clone()).collect())
                }
                Value::Set(table) => Value::Bool(table.get(&values[1]).is_some()),
                other => unreachable!("ensemble attendu, {other:?} trouvé"),
            },

            ConsoleLines => Value::Stream(Stream::Lines),
            ConsoleRows => Value::Stream(Stream::Rows(self.length(first)?)),
            other => unreachable!("{other:?} est traitée avant"),
        })
    }

    /// Parcours qui appliquent une action à chaque valeur, dans l'ordre.
    fn walk(
        &mut self,
        primitive: Primitive,
        values: Vec<Value<'p>>,
        place: Place,
    ) -> Run<'p, Value<'p>> {
        let list = values[0].as_list().clone();
        let action = values[values.len() - 1].as_action();
        match primitive {
            Primitive::Map => {
                let mut changed = Vec::with_capacity(list.len());
                for value in list.iter() {
                    changed.push(self.apply(action, vec![value.clone()], place)?);
                }
                Ok(Value::list(changed))
            }
            Primitive::Reduce => {
                let mut total = values[1].clone();
                for value in list.iter() {
                    total = self.apply(action, vec![total, value.clone()], place)?;
                }
                Ok(total)
            }
            Primitive::SortedBy => {
                let mut keyed = Vec::with_capacity(list.len());
                for value in list.iter() {
                    let key = self.apply(action, vec![value.clone()], place)?;
                    keyed.push((key, value.clone()));
                }
                keyed.sort_by(|(left, _), (right, _)| sort_order(left, right));
                Ok(Value::list(
                    keyed.into_iter().map(|(_, value)| value).collect(),
                ))
            }
            _ => {
                let mut kept = VecDeque::new();
                for value in list.iter() {
                    let is_kept = self.apply(action, vec![value.clone()], place)?.as_bool();
                    match (primitive, is_kept) {
                        (Primitive::Any, true) => return Ok(Value::Bool(true)),
                        (Primitive::All, false) => return Ok(Value::Bool(false)),
                        (_, true) => kept.push_back(value.clone()),
                        _ => {}
                    }
                }
                Ok(match primitive {
                    Primitive::Any => Value::Bool(false),
                    Primitive::All => Value::Bool(true),
                    Primitive::Count => Value::Int(kept.len() as i64),
                    _ => Value::list(kept.into()),
                })
            }
        }
    }
}
