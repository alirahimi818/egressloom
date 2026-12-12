//! Strict JSON boundary shared by outer messages and encoded tool arguments.
use crate::Denial;
use serde::de::{Deserialize, Deserializer, Error, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};
use std::fmt;

pub const MAX_BYTES: usize = 64 * 1024;

/// Keep serde_json's default recursion limit. Only integer numbers are supported:
/// a floating-point conversion can silently alter decimals or oversized integers.
pub fn parse(input: &str) -> Result<Value, Denial> {
    if input.len() > MAX_BYTES {
        return Err(Denial::Unsupported);
    }
    serde_json::from_str::<Strict>(input)
        .map(|v| v.0)
        .map_err(|_| Denial::Unsupported)
}

struct Strict(Value);
struct StrictVisitor;

impl<'de> Deserialize<'de> for Strict {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_any(StrictVisitor)
    }
}

impl<'de> Visitor<'de> for StrictVisitor {
    type Value = Strict;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("JSON with unique keys and integer numbers")
    }

    fn visit_unit<E>(self) -> Result<Strict, E> {
        Ok(Strict(Value::Null))
    }

    fn visit_bool<E>(self, value: bool) -> Result<Strict, E> {
        Ok(Strict(value.into()))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Strict, E> {
        Ok(Strict(value.into()))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Strict, E> {
        Ok(Strict(value.into()))
    }

    fn visit_str<E>(self, value: &str) -> Result<Strict, E> {
        Ok(Strict(value.into()))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Strict, A::Error> {
        let mut items = Vec::new();
        while let Some(Strict(value)) = seq.next_element()? {
            items.push(value);
        }
        Ok(Strict(Value::Array(items)))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Strict, A::Error> {
        let mut fields = Map::new();
        while let Some(key) = map.next_key::<String>()? {
            if fields.contains_key(&key) {
                return Err(A::Error::custom("duplicate key"));
            }
            fields.insert(key, map.next_value::<Strict>()?.0);
        }
        Ok(Strict(Value::Object(fields)))
    }
}

#[cfg(test)]
#[path = "../../tests/unit/adapters/decode.rs"]
mod tests;
