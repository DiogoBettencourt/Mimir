//! Reads the planets of a system with the browser's own JSON parser. A parser in this crate would add a
//! third to the size of the whole map.

use js_sys::{Array, JSON, Reflect};
use shared::{Planet, PlanetKind};
use wasm_bindgen::{JsCast, JsValue};

use crate::{fleet::War, hull::Class, look::light};

struct Fields(JsValue);

impl Fields {
    fn get(&self, name: &str) -> Result<JsValue, String> {
        Reflect::get(&self.0, &name.into()).map_err(|_| missing(name))
    }

    fn text(&self, name: &str) -> Result<String, String> {
        self.get(name)?.as_string().ok_or_else(|| missing(name))
    }

    fn number(&self, name: &str) -> Result<f64, String> {
        self.get(name)?.as_f64().ok_or_else(|| missing(name))
    }
}

fn missing(name: &str) -> String {
    format!("The map has no usable {name}.")
}

pub fn planets(json: &str) -> Result<Vec<Planet>, String> {
    let list = JSON::parse(json).ok().and_then(|list| list.dyn_into().ok());
    let list: Array = list.ok_or("The map is not a list of planets.")?;
    list.iter().map(|item| planet(&Fields(item))).collect()
}

fn planet(from: &Fields) -> Result<Planet, String> {
    let number = |name| from.number(name).map(|number| number as f32);
    let kind = from.text("kind")?;
    Ok(Planet {
        name: from.text("name")?,
        kind: match kind.as_str() {
            "hive" => PlanetKind::Hive,
            "death" => PlanetKind::Death,
            "ice" => PlanetKind::Ice,
            "desert" => PlanetKind::Desert,
            "forge" => PlanetKind::Forge,
            _ => return Err(missing("kind")),
        },
        seed: from.number("seed")? as u32,
        x: number("x")?,
        y: number("y")?,
        z: number("z")?,
        radius: number("radius")?,
    })
}

/// Reads the planets that are fought over, each as `{ planet, colours, ships }`, with the place of
/// the planet in the list, two colours as in CSS, and the names of two classes of ships. Without the
/// last, both sides fly cathedrals.
pub fn wars(list: &Array) -> Result<Vec<War>, String> {
    list.iter().map(|item| war(&Fields(item))).collect()
}

fn war(from: &Fields) -> Result<War, String> {
    let colours: Array = from
        .get("colours")?
        .dyn_into()
        .map_err(|_| missing("colours"))?;
    let colour = |index| {
        let text = colours.get(index).as_string();
        let number = text.and_then(|text| u32::from_str_radix(text.strip_prefix('#')?, 16).ok());
        number.map(light).ok_or_else(|| missing("colours"))
    };
    let ships: Option<Array> = from.get("ships")?.dyn_into().ok();
    let class = |index| {
        let name = ships
            .as_ref()
            .and_then(|ships| ships.get(index).as_string());
        let known = Class::ALL
            .into_iter()
            .find(|(known, _)| Some(*known) == name.as_deref());
        known.map(|(_, class)| class).unwrap_or_default()
    };
    Ok(War {
        planet: from.number("planet")? as usize,
        colours: [colour(0)?, colour(1)?],
        classes: [class(0), class(1)],
    })
}
