//! Parts of a record that it keeps as JSON text in one column.

use serde::de::{self, DeserializeOwned};
use serde::{Deserialize, Deserializer, Serialize, Serializer, ser};

pub fn serialize<S: Serializer>(content: &impl Serialize, to: S) -> Result<S::Ok, S::Error> {
    to.serialize_str(&serde_json::to_string(content).map_err(ser::Error::custom)?)
}

pub fn deserialize<'de, D: Deserializer<'de>, T: DeserializeOwned>(from: D) -> Result<T, D::Error> {
    serde_json::from_str(&String::deserialize(from)?).map_err(de::Error::custom)
}
