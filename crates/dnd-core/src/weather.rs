//! The day's weather: temperature, wind and precipitation rolled on a
//! book's tables (a pack's `weather.toml`, the Dungeon Master's Guide's in
//! `homebrew/DMG`), or set by hand, and what it does in play. Hot and cold
//! enough, it asks for saving throws each hour.
//!
//! The tables:
//!
//! ```toml
//! name = "A book"
//! [[temperature]]
//! roll = [1, 15]
//! text = "Normal for the season"
//! [[temperature]]
//! roll = [16, 20]
//! text = "Warmer"
//! change = "+1d6x5"        # degrees Fahrenheit from the normal
//! [[wind]]
//! roll = [1, 20]
//! wind = "light"           # none | light | moderate | strong
//! [[precipitation]]
//! roll = [1, 20]
//! precipitation = "none"   # none | light | heavy
//! [[effects]]
//! id = "baking"
//! name = "Baking heat"
//! heat_at = 90             # at or above this temperature (cold_at: at or below)
//! save = "con"             # a saving throw at the end of each hour
//! save_dc = 8
//! dc_step = 2              # the DC goes up by this each hour after the first
//! safe = "fire"            # resistance or immunity to this damage passes it
//! disadvantage = "heavy armor"
//! summary = "What it does."
//! ```
//!
//! An effect may also need `wind`, `precipitation`, `rain = true` (above
//! freezing), `desert = true` or `altitude = true`; all it names must hold.

use crate::rng::Rng;
use crate::setting::GameDate;
use crate::World;
use serde::{Deserialize, Serialize};

pub const TABLE_FILE: &str = "weather.toml";

/// At or below this (°F) it snows instead of raining.
pub const FREEZING: i32 = 32;

pub const WINDS: [&str; 4] = ["none", "light", "moderate", "strong"];
pub const PRECIPITATION: [&str; 3] = ["none", "light", "heavy"];

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct WeatherTables {
    pub name: String,
    pub temperature: Vec<Row>,
    pub wind: Vec<Row>,
    pub precipitation: Vec<Row>,
    pub effects: Vec<Effect>,
}

/// One line of a table, on a d20.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Row {
    pub roll: (u32, u32),
    pub text: String,
    /// Temperature: degrees from the normal, as dice ("-1d4x10").
    pub change: String,
    pub wind: String,
    pub precipitation: String,
}

/// What weather does in play, and when.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Effect {
    pub id: String,
    pub name: String,
    pub cold_at: Option<i32>,
    pub heat_at: Option<i32>,
    pub wind: String,
    pub precipitation: String,
    pub rain: bool,
    pub desert: bool,
    pub altitude: bool,
    /// A saving throw at the end of each hour, or none.
    pub save: String,
    pub save_dc: i32,
    pub dc_step: i32,
    pub safe: String,
    pub disadvantage: String,
    pub summary: String,
    /// "Full text: …" (a book's page).
    pub page: String,
}

/// The weather of a day, kept with the campaign.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Weather {
    /// The day it is for (the campaign's date when it was set).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<GameDate>,
    /// Normal for the season, °F (when no month says).
    pub normal: i32,
    pub temperature: i32,
    pub wind: String,
    pub precipitation: String,
    pub desert: bool,
    pub altitude: bool,
    /// Hours of hourly saves gone by today.
    #[serde(skip_serializing_if = "is_zero")]
    pub hours: u32,
    /// The dice behind it, for the DM.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rolls: Vec<String>,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

impl WeatherTables {
    pub fn parse(text: &str) -> anyhow::Result<Self> {
        let t: WeatherTables = toml::from_str(text)?;
        anyhow::ensure!(!t.temperature.is_empty() || !t.wind.is_empty() || !t.precipitation.is_empty() || !t.effects.is_empty(), "it has no [[temperature]], [[wind]], [[precipitation]] or [[effects]]");
        for (what, rows) in [("temperature", &t.temperature), ("wind", &t.wind), ("precipitation", &t.precipitation)] {
            for r in rows {
                if !r.change.is_empty() {
                    anyhow::ensure!(change(&r.change, &mut Rng::seeded(1)).is_some(), "{what} {}-{}: can't read the change \"{}\"", r.roll.0, r.roll.1, r.change);
                }
            }
        }
        Ok(t)
    }

    /// Roll the day: a d20 on each table that has rows.
    pub fn roll(&self, normal: i32, rng: &mut Rng) -> Weather {
        let mut w = Weather { normal, temperature: normal, wind: "none".into(), precipitation: "none".into(), ..Default::default() };
        let on = |rows: &[Row], what: &str, rolls: &mut Vec<String>, rng: &mut Rng| -> Option<Row> {
            if rows.is_empty() {
                return None;
            }
            let d = rng.roll_die(20);
            let row = rows.iter().find(|r| (r.roll.0..=r.roll.1).contains(&d)).cloned();
            rolls.push(format!("{what} d20 {d}{}", row.as_ref().map(|r| if r.text.is_empty() { String::new() } else { format!(": {}", r.text) }).unwrap_or_default()));
            row
        };
        let mut rolls = Vec::new();
        if let Some(r) = on(&self.temperature, "temperature", &mut rolls, rng) {
            if let Some((by, dice)) = change(&r.change, rng).filter(|_| !r.change.is_empty()) {
                w.temperature = normal + by;
                rolls.push(format!("{} ({dice:?}) = {by:+} °F", r.change));
            }
        }
        if let Some(r) = on(&self.wind, "wind", &mut rolls, rng) {
            w.wind = if r.wind.is_empty() { "none".into() } else { r.wind };
        }
        if let Some(r) = on(&self.precipitation, "precipitation", &mut rolls, rng) {
            w.precipitation = if r.precipitation.is_empty() { "none".into() } else { r.precipitation };
        }
        w.rolls = rolls;
        w
    }
}

/// Degrees from a change like "-1d4x10" or "+5": (degrees, dice rolled).
pub fn change(text: &str, rng: &mut Rng) -> Option<(i32, Vec<i32>)> {
    let t = text.replace(' ', "").to_lowercase();
    if t.is_empty() {
        return Some((0, Vec::new()));
    }
    let (sign, t) = match t.strip_prefix('-') {
        Some(rest) => (-1, rest.to_string()),
        None => (1, t.trim_start_matches('+').to_string()),
    };
    let (dice, times) = match t.split_once(['x', '*', '×']) {
        Some((d, m)) => (d.to_string(), m.parse::<i32>().ok()?),
        None => (t.clone(), 1),
    };
    let (total, rolled) = match dice.split_once('d') {
        Some((n, s)) => {
            let n: i32 = if n.is_empty() { 1 } else { n.parse().ok()? };
            let s: i32 = s.parse().ok()?;
            let rolled: Vec<i32> = (0..n).map(|_| rng.roll_die(s as u32) as i32).collect();
            (rolled.iter().sum(), rolled)
        }
        None => (dice.parse::<i32>().ok()?, Vec::new()),
    };
    Some((sign * total * times, rolled))
}

impl Weather {
    /// Above freezing it rains; at or below, it snows.
    pub fn rains(&self) -> bool {
        self.temperature > FREEZING
    }

    /// "Heavy rain", "Light snowfall", or empty.
    pub fn precipitation_text(&self) -> String {
        match (self.precipitation.as_str(), self.rains()) {
            ("light", true) => "light rain".into(),
            ("light", false) => "light snowfall".into(),
            ("heavy", true) => "heavy rain".into(),
            ("heavy", false) => "heavy snowfall".into(),
            _ => String::new(),
        }
    }

    /// "45 °F, strong wind, heavy rain".
    pub fn summary(&self) -> String {
        let mut parts = vec![format!("{} °F", self.temperature)];
        match self.wind.as_str() {
            "light" => parts.push("light wind".into()),
            "moderate" => parts.push("moderate wind".into()),
            "strong" => parts.push(if self.desert { "sandstorm".into() } else { "strong wind".into() }),
            _ => parts.push("still".into()),
        }
        let p = self.precipitation_text();
        parts.push(if p.is_empty() { "dry".into() } else { p });
        parts.join(", ")
    }

    /// The effects the weather has now.
    pub fn effects<'a>(&self, tables: &'a WeatherTables) -> Vec<&'a Effect> {
        tables.effects.iter().filter(|e| e.applies(self)).collect()
    }
}

impl Effect {
    pub fn applies(&self, w: &Weather) -> bool {
        self.cold_at.is_none_or(|t| w.temperature <= t)
            && self.heat_at.is_none_or(|t| w.temperature >= t)
            && (self.wind.is_empty() || self.wind == w.wind)
            && (self.precipitation.is_empty() || self.precipitation == w.precipitation)
            && (!self.rain || w.rains())
            && (!self.desert || w.desert)
            && (!self.altitude || w.altitude)
    }

    /// When it happens: "0 °F or colder", "strong wind, in a desert".
    pub fn when(&self) -> String {
        let mut v = Vec::new();
        if let Some(t) = self.cold_at {
            v.push(format!("{t} °F or colder"));
        }
        if let Some(t) = self.heat_at {
            v.push(format!("{t} °F or hotter"));
        }
        if !self.wind.is_empty() {
            v.push(format!("{} wind", self.wind));
        }
        if !self.precipitation.is_empty() {
            v.push(format!("{} {}", self.precipitation, if self.rain { "rain" } else { "rain or snow" }));
        }
        if self.desert {
            v.push("in a desert".into());
        }
        if self.altitude {
            v.push("at high altitude".into());
        }
        v.join(", ")
    }

    /// The DC of the save at the end of hour `hour` (1 for the first).
    pub fn dc(&self, hour: u32) -> i32 {
        self.save_dc + self.dc_step * hour.saturating_sub(1) as i32
    }
}

/// One character facing an hourly save.
#[derive(Debug, Clone, PartialEq)]
pub struct Facing {
    pub id: String,
    pub name: String,
    /// Why they pass without rolling ("resists cold"), or empty.
    pub safe: String,
    /// Why they roll with disadvantage ("heavy armor"), or empty.
    pub disadvantage: String,
}

impl World {
    /// The normal temperature for today: the month's, or the weather's own.
    pub fn normal_temperature(&self) -> Option<i32> {
        let date = self.campaign.date.as_ref()?;
        self.setting.as_ref()?.calendar.month(&date.month)?.normal_temperature
    }

    /// The party's characters against an hourly save.
    pub fn weather_facing(&self, effect: &Effect) -> Vec<Facing> {
        let safe = effect.safe.to_lowercase();
        self.campaign
            .characters
            .iter()
            .map(|c| {
                let sheet = self.sheet(&c.id);
                let mut f = Facing { id: c.id.clone(), name: c.name.clone(), safe: String::new(), disadvantage: String::new() };
                if let Some(s) = &sheet {
                    if !safe.is_empty() {
                        let has = |v: &[String]| v.iter().any(|t| t.to_lowercase().starts_with(&safe));
                        if has(&s.damage_immunities) {
                            f.safe = format!("immune to {safe}");
                        } else if has(&s.damage_resistances) {
                            f.safe = format!("resists {safe}");
                        }
                    }
                }
                if effect.disadvantage.to_lowercase().contains("armor") {
                    let heavy = c.inventory.iter().filter(|i| i.equipped).filter_map(|i| self.library.item_for(i)).find_map(|it| it.armor.as_ref().filter(|a| a.category == "medium" || a.category == "heavy").map(|a| a.category.clone()));
                    if let Some(cat) = heavy {
                        f.disadvantage = format!("{cat} armor");
                    }
                }
                f
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_effect_says_when_it_happens() {
        let e = Effect { cold_at: Some(-5), ..Default::default() };
        assert_eq!(e.when(), "-5 °F or colder");
        let e = Effect { wind: "strong".into(), desert: true, ..Default::default() };
        assert_eq!(e.when(), "strong wind, in a desert");
        let e = Effect { precipitation: "heavy".into(), ..Default::default() };
        assert_eq!(e.when(), "heavy rain or snow");
        assert_eq!(Effect::default().when(), "");
    }

    const FILE: &str = r#"
name = "Made up"
[[temperature]]
roll = [1, 10]
text = "Normal"
[[temperature]]
roll = [11, 20]
text = "Colder"
change = "-2d6x5"
[[wind]]
roll = [1, 20]
wind = "strong"
[[precipitation]]
roll = [1, 20]
precipitation = "heavy"
[[effects]]
id = "gale"
name = "Gale"
wind = "strong"
summary = "Hats fly off."
[[effects]]
id = "frost"
name = "Frost"
cold_at = 10
save = "con"
save_dc = 8
dc_step = 2
safe = "cold"
[[effects]]
id = "downpour"
name = "Downpour"
precipitation = "heavy"
rain = true
"#;

    #[test]
    fn a_day_is_rolled_on_the_tables() {
        let t = WeatherTables::parse(FILE).unwrap();
        for seed in 0..50 {
            let w = t.roll(40, &mut Rng::seeded(seed));
            assert!(w.temperature == 40 || (w.temperature <= 30 && w.temperature >= -20), "{}", w.temperature);
            assert_eq!((w.wind.as_str(), w.precipitation.as_str()), ("strong", "heavy"));
            assert!(w.rolls.len() >= 3);
        }
        assert!(WeatherTables::parse("name = \"x\"\n[[temperature]]\nroll = [1, 20]\nchange = \"lots\"").is_err());
    }

    #[test]
    fn changes_read_dice_and_numbers() {
        let mut rng = Rng::seeded(3);
        let (d, rolled) = change("-1d4x10", &mut rng).unwrap();
        assert!(rolled.len() == 1 && d == -10 * rolled[0]);
        assert_eq!(change("+5", &mut rng).unwrap().0, 5);
        assert_eq!(change("", &mut rng).unwrap().0, 0);
        assert!(change("warm", &mut rng).is_none());
    }

    #[test]
    fn snow_below_freezing_and_effects_by_the_weather() {
        let t = WeatherTables::parse(FILE).unwrap();
        let mut w = Weather { temperature: 50, wind: "strong".into(), precipitation: "heavy".into(), ..Default::default() };
        assert_eq!(w.summary(), "50 °F, strong wind, heavy rain");
        let ids: Vec<&str> = w.effects(&t).iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["gale", "downpour"]);
        w.temperature = 5;
        assert_eq!(w.precipitation_text(), "heavy snowfall");
        let ids: Vec<&str> = w.effects(&t).iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["gale", "frost"]);
        w.desert = true;
        assert!(w.summary().contains("sandstorm"));
    }

    #[test]
    fn the_hourly_dc_climbs() {
        let t = WeatherTables::parse(FILE).unwrap();
        let frost = &t.effects[1];
        assert_eq!((frost.dc(1), frost.dc(2), frost.dc(4)), (8, 10, 14));
    }

    #[test]
    fn resistance_passes_the_save() {
        let mut w = World::new(Vec::new());
        let mut a = crate::model::Character::new("a", "Ash");
        a.modifiers.push(crate::model::Modifier { target: "resistance.cold".into(), op: crate::model::ModOp::Grant, ..Default::default() });
        w.campaign.characters.push(a);
        w.campaign.characters.push(crate::model::Character::new("b", "Bo"));
        let t = WeatherTables::parse(FILE).unwrap();
        let facing = w.weather_facing(&t.effects[1]);
        assert_eq!(facing[0].safe, "resists cold");
        assert!(facing[1].safe.is_empty());
    }
}
