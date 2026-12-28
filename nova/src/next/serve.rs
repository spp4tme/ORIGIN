//! Services du système dans l'interpréteur : fichiers, dossiers, connexions et attente.

use super::interpreter::{Machine, Run, System, Unwind, fail};
use super::library::Primitive;
use super::runtime::{self as rt, MAX_LENGTH};
use super::services::{Answer, Event, Mode, Rows};
use super::syntax::Place;
use super::value::{Stream, Value};

/// `ok` avec la valeur, ou `fail` avec la raison.
fn outcome<'p, T>(answer: Answer<T>, value: impl FnOnce(T) -> Value<'p>) -> Value<'p> {
    match answer {
        Ok(found) => Value::data(0, vec![value(found)]),
        Err(reason) => Value::data(1, vec![Value::text(&reason)]),
    }
}

fn from_bytes<'p>(bytes: &[u8]) -> Value<'p> {
    let bytes = bytes.iter().map(|byte| Value::Int(i64::from(*byte)));
    Value::list(bytes.collect())
}

fn to_bytes(value: &Value<'_>) -> Vec<u8> {
    let bytes = value.as_list().iter();
    // Le contrôle des types garantit qu'un « byte » tient sur huit bits.
    bytes.map(|byte| byte.as_int() as u8).collect()
}

impl<'p, S: System> Machine<'p, S> {
    pub(super) fn serve(
        &mut self,
        primitive: Primitive,
        values: &[Value<'p>],
        place: Place,
    ) -> Run<'p, Value<'p>> {
        use Primitive::*;
        let text = |rank: usize| values[rank].as_text();
        let int = |rank: usize| values[rank].as_int();
        let limit = |rank: usize| {
            let limit = rt::length_of(int(rank), MAX_LENGTH);
            limit.map_err(|fault| fail(fault, place))
        };
        if primitive >= NetListen {
            self.is_connected = true;
        }
        if matches!(primitive, Sleep | NetConnect | NetNext) {
            // Ce qui attend d'être affiché l'est avant d'attendre autre chose.
            self.flush().map_err(Unwind::Output)?;
        }
        if primitive == FileRows {
            let limit = limit(1)?;
            let source = self.system().services().file_open(text(0));
            self.readers.push(Some(Rows::new(source, limit)));
            return Ok(Value::Stream(Stream::File(self.readers.len() - 1)));
        }
        if primitive == NetNext {
            self.event = self.system().services().net_next(int(0));
        }
        if let Some(value) = self.event_part(primitive) {
            return Ok(value);
        }
        let services = self.system().services();
        Ok(match primitive {
            Sleep => {
                services.sleep(int(0));
                Value::Nothing
            }
            FileKind => Value::Int(services.file_kind(text(0))),
            FileSame => Value::Bool(services.file_same(text(0), text(1))),
            FileSize => outcome(services.file_size(text(0)), Value::Int),
            FileRead => outcome(services.file_read(text(0), limit(1)?), |content| {
                from_bytes(&content)
            }),
            FileWrite => {
                let content = to_bytes(&values[1]);
                let written = services.file_write(text(0), &content, Mode::of(int(2)));
                outcome(written, |()| Value::Int(content.len() as i64))
            }
            FileMove => outcome(services.file_move(text(0), text(1)), |()| Value::Int(0)),
            FileRemove => outcome(services.file_remove(text(0)), |()| Value::Int(0)),
            FolderList => outcome(services.folder_list(text(0), limit(1)?), |names| {
                Value::list(names.iter().map(|name| Value::text(name)).collect())
            }),
            FolderCreate => outcome(services.folder_create(text(0)), Value::Bool),
            FolderTemporary => outcome(services.folder_temporary(text(0)), |path| {
                Value::text(&path)
            }),
            NetListen => outcome(services.net_listen(int(0)), Value::Int),
            NetStop => {
                services.net_stop();
                Value::Nothing
            }
            NetConnect => outcome(services.net_connect(int(0), int(1)), Value::Int),
            NetSend => {
                let content = to_bytes(&values[1]);
                let sent = services.net_send(int(0), &content);
                outcome(sent, |()| Value::Int(content.len() as i64))
            }
            NetClose => {
                services.net_close(int(0));
                Value::Nothing
            }
            other => unreachable!("{other:?} n'est pas un service"),
        })
    }

    /// Partie demandée du dernier événement. Un autre genre d'événement ne l'a pas.
    fn event_part(&mut self, primitive: Primitive) -> Option<Value<'p>> {
        Some(match primitive {
            Primitive::NetNext => Value::Int(match self.event {
                Event::Quiet => 0,
                Event::Opened(_) => 1,
                Event::Received(..) => 2,
                Event::Closed(..) => 3,
            }),
            Primitive::NetClient => Value::Int(match self.event {
                Event::Quiet => 0,
                Event::Opened(client) | Event::Received(client, _) | Event::Closed(client, _) => {
                    client
                }
            }),
            Primitive::NetContent => match &self.event {
                Event::Received(_, content) => from_bytes(content),
                _ => from_bytes(&[]),
            },
            Primitive::NetReason => match &self.event {
                Event::Closed(_, reason) => Value::text(reason),
                _ => Value::text(""),
            },
            _ => return None,
        })
    }
}
