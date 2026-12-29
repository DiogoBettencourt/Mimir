//! Lists that a record keeps as JSON text in one column. An empty list is no text at all.

use serde::de::{self, DeserializeOwned};
use serde::{Deserialize, Deserializer, Serialize, Serializer, ser};

pub fn serialize<S: Serializer>(list: &[impl Serialize], to: S) -> Result<S::Ok, S::Error> {
    let text = match list.is_empty() {
        true => None,
        false => Some(serde_json::to_string(list).map_err(ser::Error::custom)?),
    };
    text.serialize(to)
}

pub fn deserialize<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    from: D,
) -> Result<Vec<T>, D::Error> {
    match Option::<String>::deserialize(from)? {
        None => Ok(Vec::new()),
        Some(text) => serde_json::from_str(&text).map_err(de::Error::custom),
    }
}
