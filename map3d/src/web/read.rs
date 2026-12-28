//! Reads a campaign's map with the browser's own JSON parser. A parser in this crate would add a
//! third to the size of the whole map.

use js_sys::{Array, JSON, Reflect};
use shared::{CampaignMap, Faction, Planet, PlanetKind, Route, System};
use wasm_bindgen::{JsCast, JsValue};

use crate::{fleet::War, look::light};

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

    fn place(&self) -> Result<[f32; 3], String> {
        let [x, y, z] = ["x", "y", "z"].map(|name| self.number(name));
        Ok([x? as f32, y? as f32, z? as f32])
    }

    fn list<T>(
        &self,
        name: &str,
        read: fn(&Fields) -> Result<T, String>,
    ) -> Result<Vec<T>, String> {
        let list: Array = self.get(name)?.dyn_into().map_err(|_| missing(name))?;
        list.iter().map(|item| read(&Fields(item))).collect()
    }
}

fn missing(name: &str) -> String {
    format!("The campaign's map has no usable {name}.")
}

pub fn campaign_map(json: &str) -> Result<CampaignMap, String> {
    let map = Fields(JSON::parse(json).map_err(|_| "The campaign's map is not JSON.")?);
    Ok(CampaignMap {
        factions: map.list("factions", faction)?,
        systems: map.list("systems", system)?,
        planets: map.list("planets", planet)?,
        routes: map.list("routes", route)?,
    })
}

fn faction(from: &Fields) -> Result<Faction, String> {
    Ok(Faction {
        id: from.text("id")?,
        campaign_id: from.text("campaign_id")?,
        name: from.text("name")?,
        colour: from.text("colour")?,
    })
}

fn system(from: &Fields) -> Result<System, String> {
    let [x, y, z] = from.place()?;
    Ok(System {
        id: from.text("id")?,
        campaign_id: from.text("campaign_id")?,
        name: from.text("name")?,
        x,
        y,
        z,
    })
}

fn planet(from: &Fields) -> Result<Planet, String> {
    let [x, y, z] = from.place()?;
    let kind = from.text("kind")?;
    Ok(Planet {
        id: from.text("id")?,
        campaign_id: from.text("campaign_id")?,
        system_id: from.text("system_id")?,
        controller_id: from.get("controller_id")?.as_string(),
        // The map shows only the faction.
        holding_team_id: None,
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
        x,
        y,
        z,
        radius: from.number("radius")? as f32,
    })
}

fn route(from: &Fields) -> Result<Route, String> {
    Ok(Route {
        campaign_id: from.text("campaign_id")?,
        system_a_id: from.text("system_a_id")?,
        system_b_id: from.text("system_b_id")?,
    })
}

/// Reads the planets that are fought over, each as `{ planet, colours }`, with the place of the
/// planet in the list and two colours as in CSS.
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
    Ok(War {
        planet: from.number("planet")? as usize,
        colours: [colour(0)?, colour(1)?],
    })
}
