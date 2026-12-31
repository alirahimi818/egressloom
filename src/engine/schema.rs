//! Trusted, closed record layouts. Never take the schema from the document.
use crate::{decode, Denial};
use serde_json::Value;
use std::collections::BTreeMap;

pub struct RecordSchema(Node);

enum Node {
    Object(BTreeMap<String, Node>),
    List(Box<Node>),
    Field(Field),
}

#[derive(Clone, Copy)]
pub(super) enum Field {
    Scan,
    Mask,
    Ask,
    Deny,
}

impl RecordSchema {
    pub fn new(source: &str) -> Result<Self, Denial> {
        let value = decode::parse(source).map_err(|_| Denial::Configuration)?;
        if !value.is_object() {
            return Err(Denial::Configuration);
        }
        Ok(Self(Node::compile(&value)?))
    }

    pub(super) fn transform(
        &self,
        mut value: Value,
        mut rewrite: impl FnMut(&str, Field) -> Result<String, Denial>,
    ) -> Result<Value, Denial> {
        self.0.apply(&mut value, &mut rewrite)?;
        Ok(value)
    }
}

impl Node {
    fn compile(value: &Value) -> Result<Self, Denial> {
        match value {
            Value::Object(map) if !map.is_empty() => {
                let mut fields = BTreeMap::new();
                for (key, child) in map {
                    if key.trim().is_empty() {
                        return Err(Denial::Configuration);
                    }
                    fields.insert(key.clone(), Self::compile(child)?);
                }
                Ok(Self::Object(fields))
            }
            Value::Array(items) if items.len() == 1 => {
                Ok(Self::List(Box::new(Self::compile(&items[0])?)))
            }
            Value::String(action) => Ok(Self::Field(match action.as_str() {
                "scan" => Field::Scan,
                "mask" => Field::Mask,
                "ask" => Field::Ask,
                "deny" => Field::Deny,
                _ => return Err(Denial::Configuration),
            })),
            _ => Err(Denial::Configuration),
        }
    }

    fn apply(
        &self,
        value: &mut Value,
        rewrite: &mut impl FnMut(&str, Field) -> Result<String, Denial>,
    ) -> Result<(), Denial> {
        match (self, value) {
            (Self::Object(fields), Value::Object(map)) if fields.len() == map.len() => {
                for (key, node) in fields {
                    node.apply(map.get_mut(key).ok_or(Denial::Unsupported)?, rewrite)?;
                }
            }
            (Self::List(node), Value::Array(items)) => {
                for item in items {
                    node.apply(item, rewrite)?;
                }
            }
            (Self::Field(action), Value::String(text)) => *text = rewrite(text, *action)?,
            _ => return Err(Denial::Unsupported),
        }
        Ok(())
    }
}
