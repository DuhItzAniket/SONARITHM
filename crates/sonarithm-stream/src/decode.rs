// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Payload decoders: untrusted bytes in, one JSON object per message out, then a row that
//! fits a [`MessageSchema`]. They never panic and refuse oversized input; each has a fuzz
//! target (`crates/sonarithm-stream/fuzz`).
//!
//! | Transport | Payload | Object |
//! |---|---|---|
//! | WebSocket, MQTT | A JSON object (text) | As sent |
//! | OSC | An OSC 1.0 packet; bundles are flattened | `address`, then `v0`, `v1`, … for numbers, strings and booleans |
//! | Serial | One line: a JSON object, or numbers separated by commas, semicolons, tabs or spaces | As sent, or `v0`, `v1`, … |
//! | File tail | CSV by the file importer's rules ([`crate::tail`]), or a line as from a serial port | The columns' names |

use std::fmt;

use serde::de::{Deserialize, Deserializer, MapAccess, Visitor};
use serde_json::{Map, Number, Value};

use crate::StreamError;
use crate::schema::{FieldKind, MessageSchema, positional};

/// The largest message decoded, in bytes; larger ones are refused.
pub const MAX_MESSAGE: usize = 1 << 20;

/// The most messages one OSC packet (with nested bundles) may hold.
pub const MAX_OSC_MESSAGES: usize = 1024;

/// One value of a row.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Cell {
    /// A finite number.
    Number(f64),
    /// Text.
    Text(String),
    /// A boolean.
    Bool(bool),
    /// No value.
    Null,
}

/// One decoded message.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Message {
    /// Its values by field name.
    pub object: Map<String, Value>,
    /// The names in the order they were sent, which `object` does not keep; empty when that
    /// is not known ([`json_message`]).
    pub names: Vec<String>,
    /// Something was changed to fit the columns: a value that does not fit is missing, or
    /// fields were added or left out.
    pub repaired: bool,
}

impl From<Map<String, Value>> for Message {
    fn from(object: Map<String, Value>) -> Self {
        Self {
            object,
            names: Vec::new(),
            repaired: false,
        }
    }
}

/// What a transport received since it was last asked.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Received {
    /// The messages, in order.
    pub messages: Vec<Message>,
    /// The stream's fields, in order, where the transport knows them better than its first
    /// message shows. Used only when the stream has no schema yet.
    pub fields: Option<Vec<(String, FieldKind)>>,
    /// Lines that could not be read.
    pub unreadable: u64,
    /// A followed file's columns are no longer those the stream started with.
    pub columns_changed: bool,
    /// Columns of a followed file found since the last call to hold numbers such as
    /// `1,234`, which could be 1234 or 1.234, so they are not read as numbers.
    pub unsettled: Vec<String>,
}

impl Received {
    /// Whether nothing was received.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.messages.is_empty()
            && self.fields.is_none()
            && self.unreadable == 0
            && !self.columns_changed
            && self.unsettled.is_empty()
    }

    /// Adds one line ([`line()`]), or counts it as unreadable. Numbers without names give the
    /// stream its fields, so that a cell that is empty in the first line has one too.
    pub fn push_line(&mut self, text: &str) {
        let Ok(message) = line_message(text) else {
            self.unreadable += 1;
            return;
        };
        if self.messages.is_empty() && self.fields.is_none() && !text.trim_start().starts_with('{')
        {
            self.fields = Some(
                (0..message.object.len())
                    .map(|index| (positional(index), FieldKind::Number))
                    .collect(),
            );
        }
        self.messages.push(message);
    }
}

impl From<Vec<Message>> for Received {
    fn from(messages: Vec<Message>) -> Self {
        Self {
            messages,
            ..Self::default()
        }
    }
}

impl From<Vec<Map<String, Value>>> for Received {
    fn from(objects: Vec<Map<String, Value>>) -> Self {
        Self {
            messages: objects.into_iter().map(Message::from).collect(),
            ..Self::default()
        }
    }
}

fn decode_error(why: impl Into<String>) -> StreamError {
    StreamError::Decode(why.into())
}

fn check_size(bytes: &[u8]) -> Result<(), StreamError> {
    if bytes.len() > MAX_MESSAGE {
        return Err(decode_error(format!(
            "a message of {} bytes is over the {MAX_MESSAGE}-byte limit",
            bytes.len()
        )));
    }
    Ok(())
}

/// A JSON object message.
///
/// # Errors
///
/// [`StreamError::Decode`] for oversized input, invalid JSON or JSON that is not an object.
pub fn json_object(bytes: &[u8]) -> Result<Map<String, Value>, StreamError> {
    json_message(bytes).map(|message| message.object)
}

/// A JSON object message with its names in the order they were sent, which a [`Map`] does
/// not keep. A name sent twice keeps its first place and its last value.
///
/// # Errors
///
/// As [`json_object`].
pub fn json_message(bytes: &[u8]) -> Result<Message, StreamError> {
    check_size(bytes)?;
    match serde_json::from_slice::<Sent>(bytes) {
        Ok(Sent(message)) => Ok(message),
        // Valid so far, but of another type than an object.
        Err(err) if err.is_data() => Err(decode_error("the message is JSON but not an object")),
        Err(err) => Err(decode_error(format!("the message is not JSON: {err}"))),
    }
}

/// Reads a JSON object into a [`Message`].
struct Sent(Message);

impl<'de> Deserialize<'de> for Sent {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Object;

        impl<'de> Visitor<'de> for Object {
            type Value = Sent;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an object")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut entries: A) -> Result<Sent, A::Error> {
                let mut message = Message::from(Map::new());
                while let Some((name, value)) = entries.next_entry::<String, Value>()? {
                    if message.object.insert(name.clone(), value).is_none() {
                        message.names.push(name);
                    }
                }
                Ok(Sent(message))
            }
        }

        deserializer.deserialize_map(Object)
    }
}

/// One line from a serial port or a followed file: a JSON object, or numbers called `v0`,
/// `v1`, … by position. Commas, semicolons and tabs separate cells, and an empty cell is a
/// missing value in its place (F-253). Spaces separate numbers and never make a cell.
///
/// # Errors
///
/// [`StreamError::Decode`] for an oversized or empty line, a line that is neither a JSON
/// object nor separated numbers, one without any number, or a number that is not finite.
pub fn line(text: &str) -> Result<Map<String, Value>, StreamError> {
    line_message(text).map(|message| message.object)
}

fn line_message(text: &str) -> Result<Message, StreamError> {
    check_size(text.as_bytes())?;
    if text.trim().is_empty() {
        return Err(decode_error("the line is empty"));
    }
    if text.trim_start().starts_with('{') {
        return json_message(text.trim().as_bytes());
    }
    let mut values = Vec::new();
    // A tab at either end is a separator too, so only line breaks go.
    for cell in text.trim_matches(['\r', '\n']).split([',', ';', '\t']) {
        if cell.trim().is_empty() {
            values.push(Value::Null);
        }
        for part in cell.split_whitespace() {
            let number: f64 = part
                .parse()
                .map_err(|_| decode_error(format!("`{part}` is not a number")))?;
            let number = Number::from_f64(number)
                .ok_or_else(|| decode_error(format!("`{part}` is not a finite number")))?;
            values.push(Value::Number(number));
        }
    }
    if values.iter().all(Value::is_null) {
        return Err(decode_error("the line has no number"));
    }
    let values = values.into_iter().enumerate();
    let object: Map<String, Value> = values
        .map(|(index, value)| (positional(index), value))
        .collect();
    Ok(Message::from(object))
}

/// The messages of one OSC packet.
///
/// # Errors
///
/// [`StreamError::Decode`] for oversized input, a packet that is not OSC 1.0, or a
/// packet with more than [`MAX_OSC_MESSAGES`] messages.
#[cfg(feature = "osc")]
pub fn osc(bytes: &[u8]) -> Result<Vec<Map<String, Value>>, StreamError> {
    use rosc::{OscPacket, OscType};

    check_size(bytes)?;
    let (_, packet) = rosc::decoder::decode_udp(bytes)
        .map_err(|err| decode_error(format!("the packet is not OSC: {err:?}")))?;
    let mut messages = Vec::new();
    let mut pending = vec![packet];
    while let Some(packet) = pending.pop() {
        match packet {
            OscPacket::Message(message) => {
                if messages.len() >= MAX_OSC_MESSAGES {
                    return Err(decode_error("the packet holds too many messages"));
                }
                let mut object = Map::new();
                object.insert("address".into(), Value::String(message.addr));
                let mut index = 0;
                for arg in message.args {
                    let value = match arg {
                        OscType::Int(v) => Number::from_f64(f64::from(v)).map(Value::Number),
                        #[expect(clippy::cast_precision_loss, reason = "OSC longs as floats")]
                        OscType::Long(v) => Number::from_f64(v as f64).map(Value::Number),
                        OscType::Float(v) => Number::from_f64(f64::from(v)).map(Value::Number),
                        OscType::Double(v) => Number::from_f64(v).map(Value::Number),
                        OscType::String(v) => Some(Value::String(v)),
                        OscType::Bool(v) => Some(Value::Bool(v)),
                        _ => None,
                    };
                    if let Some(value) = value {
                        object.insert(format!("v{index}"), value);
                        index += 1;
                    }
                }
                messages.push(object);
            }
            OscPacket::Bundle(bundle) => {
                if pending.len() + bundle.content.len() > MAX_OSC_MESSAGES {
                    return Err(decode_error("the packet holds too many messages"));
                }
                // Reversed so messages keep their order when popped.
                pending.extend(bundle.content.into_iter().rev());
            }
        }
    }
    Ok(messages)
}

/// The row of `message` for `schema`, cells in the schema's field order. Fields the
/// message lacks are null; extra keys are ignored.
///
/// # Errors
///
/// [`StreamError::Decode`] when a required field is missing or null, or a value has
/// another type than its field.
pub fn row(message: &Map<String, Value>, schema: &MessageSchema) -> Result<Vec<Cell>, StreamError> {
    schema
        .fields()
        .iter()
        .map(|(name, kind, required)| match (message.get(name), kind) {
            (None | Some(Value::Null), _) if *required => Err(decode_error(format!(
                "the required field `{name}` is missing"
            ))),
            (None | Some(Value::Null), _) => Ok(Cell::Null),
            (Some(Value::Number(n)), FieldKind::Number) => n
                .as_f64()
                .filter(|v| v.is_finite())
                .map(Cell::Number)
                .ok_or_else(|| decode_error(format!("`{name}` is not a finite number"))),
            (Some(Value::String(s)), FieldKind::Text) => Ok(Cell::Text(s.clone())),
            (Some(Value::Bool(b)), FieldKind::Boolean) => Ok(Cell::Bool(*b)),
            (Some(_), _) => Err(decode_error(format!(
                "`{name}` has the wrong type for the schema"
            ))),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn json_messages_keep_the_order_they_were_sent_in() {
        let sent = json_message(br#"{"time": 1, "temp": 2, "hum": 3, "temp": 4}"#).unwrap();
        assert_eq!(sent.names, ["time", "temp", "hum"]);
        assert_eq!(sent.object["temp"], json!(4), "the last value, as in a Map");
        // Only the message's own names, and none in an empty one.
        let nested = json_message(br#"{"b": {"z": 1, "y": 2}, "a": [{"x": 1}]}"#).unwrap();
        assert_eq!(nested.names, ["b", "a"]);
        assert_eq!(json_message(b"{}").unwrap().names, Vec::<String>::new());
        // What is no JSON object says which of the two is wrong.
        let why = |text: &str| json_message(text.as_bytes()).unwrap_err().to_string();
        for other in ["[1, 2]", "3", r#""a""#, "null", "true"] {
            assert!(why(other).contains("not an object"), "{other}");
        }
        for broken in ["{ nope", "", "{} {}", r#"{"a": 1e999}"#] {
            assert!(why(broken).contains("not JSON"), "{broken}");
        }
    }

    fn schema() -> MessageSchema {
        MessageSchema::from_json_schema(&json!({
            "type": "object",
            "properties": { "t": { "type": "number" }, "host": { "type": "string" }, "up": { "type": "boolean" } },
            "required": ["t"]
        }))
        .unwrap()
    }

    #[test]
    fn json_messages_become_rows_in_field_order() {
        let message = json_object(br#"{"up": true, "t": 2.5, "extra": [1]}"#).unwrap();
        let row = row(&message, &schema()).unwrap();
        assert_eq!(row, [Cell::Null, Cell::Number(2.5), Cell::Bool(true)]);
    }

    #[test]
    fn invalid_messages_are_refused() {
        assert!(json_object(b"[1, 2]").is_err());
        assert!(json_object(b"{ nope").is_err());
        assert!(json_object(&vec![b' '; MAX_MESSAGE + 1]).is_err());
        let missing = json_object(br#"{"host": "a"}"#).unwrap();
        assert!(row(&missing, &schema()).is_err());
        let wrong = json_object(br#"{"t": "soon"}"#).unwrap();
        assert!(row(&wrong, &schema()).is_err());
    }

    #[test]
    fn lines_are_json_or_separated_numbers() {
        assert_eq!(line("1.5, 2;3\t4 5").unwrap().len(), 5);
        assert_eq!(line(r#"{"t": 1}"#).unwrap()["t"], json!(1));
        assert!(line("  ").is_err());
        assert!(line("1, two").is_err());
        assert!(line("1e999").is_err());
    }

    /// F-253: only a comma, a semicolon or a tab makes an empty cell; spaces never do.
    #[test]
    fn f_253_an_empty_cell_keeps_its_place() {
        assert_eq!(
            Value::Object(line("1,,3").unwrap()),
            json!({ "v0": 1.0, "v1": null, "v2": 3.0 })
        );
        assert_eq!(
            Value::Object(line("1; ;3\t\t5").unwrap()),
            json!({ "v0": 1.0, "v1": null, "v2": 3.0, "v3": null, "v4": 5.0 })
        );
        assert_eq!(
            Value::Object(line("1  3").unwrap()),
            json!({ "v0": 1.0, "v1": 3.0 })
        );
        assert_eq!(
            Value::Object(line(" 1 , 3 \r\n").unwrap()),
            json!({ "v0": 1.0, "v1": 3.0 })
        );
        assert!(line(",,").is_err(), "a line without any value");
    }

    #[cfg(feature = "osc")]
    #[test]
    fn osc_bundles_flatten_in_order() {
        use rosc::{OscBundle, OscMessage, OscPacket, OscTime, OscType};
        let message = |addr: &str, v: f32| {
            OscPacket::Message(OscMessage {
                addr: addr.to_owned(),
                args: vec![OscType::Float(v), OscType::String("x".into())],
            })
        };
        let packet = OscPacket::Bundle(OscBundle {
            timetag: OscTime::from((0, 1)),
            content: vec![message("/a", 1.0), message("/b", 2.0)],
        });
        let bytes = rosc::encoder::encode(&packet).unwrap();
        let objects = osc(&bytes).unwrap();
        assert_eq!(objects.len(), 2);
        assert_eq!(objects[0]["address"], "/a");
        assert_eq!(objects[1]["v0"], json!(2.0));
        assert_eq!(objects[1]["v1"], "x");
        assert!(osc(b"not osc").is_err());
    }
}
