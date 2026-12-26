//! Between adventures: lifestyles, downtime activities, long projects
//! (crafting, training, a magic item, a stronghold, training for a level),
//! property upkeep and renown. The numbers come from `downtime.toml` files:
//! the SRD's in the app's content (lifestyles, crafting, a profession,
//! recuperating, researching, training), a book's in a pack (carousing, a
//! business, selling magic items, rites, rumors, renown, strongholds...).
//! Files add to each other; an entry with the same id or name replaces.
//!
//! The DM runs a downtime period on DM Tools: each character's activity and
//! days, [`World::resolve`] works out what happens (rolling the tables; the
//! checks are the players' or rolled here), and [`World::apply`] makes it so.

use crate::model::{Character, Currency, InventoryItem};
use crate::rng::Rng;
use crate::setting::GameDate;
use crate::World;
use serde::{Deserialize, Serialize};

pub const FILE: &str = "downtime.toml";

/// Upkeep is paid every this many days.
pub const UPKEEP_DAYS: i64 = 30;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Downtime {
    pub lifestyles: Vec<Lifestyle>,
    pub activities: Vec<Activity>,
    pub outcomes: Vec<Outcome>,
    pub rarities: Vec<Rarity>,
    pub properties: Vec<PropertyKind>,
    pub settlements: Vec<Settlement>,
    pub level_training: Vec<LevelTraining>,
    /// Ideas for a rival, to roll on.
    pub rival_ideas: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Lifestyle {
    pub id: String,
    pub name: String,
    /// Coins a day: "1 gp", "2 sp", "" for nothing.
    pub per_day: String,
    pub description: String,
}

/// Kinds of project another character can help with.
pub const HELPED: [&str; 2] = ["craft", "magic_item"];

/// How the app runs an activity.
pub const KINDS: [&str; 15] = ["craft", "profession", "recuperate", "research", "train", "carouse", "business", "sell", "rites", "rumors", "renown", "magic_item", "stronghold", "checks", "other"];

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Activity {
    pub id: String,
    pub name: String,
    /// One of [`KINDS`].
    pub kind: String,
    /// A day's work toward a project's value: "5 gp".
    pub progress: String,
    /// What materials cost, as a part of the value made (crafting: 0.5).
    pub materials: f64,
    /// Spent each day: "1 gp".
    pub cost_per_day: String,
    /// The days it takes (training 250, recuperating 3, rites 10).
    pub days: u32,
    /// A check at the end: "save:con", "skill:investigation"...
    pub check: String,
    pub dc: i32,
    /// The lifestyle paid for while doing it, and one paid at half.
    pub covers: String,
    pub halves: String,
    /// A profession in an organization, or with Performance: better covered.
    pub covers_guild: String,
    pub covers_performer: String,
    /// The lifestyle it costs instead of one's own (carousing: wealthy).
    pub charges: String,
    /// Dice of days of inspiration (rites).
    pub inspiration: String,
    /// The most days that count (a business: 30).
    pub max_days: u32,
    /// Added to the roll for each unpaid debt (a business: -10).
    pub debt: i32,
    /// Days added to building for each day away (a stronghold: 3).
    pub away_days: u32,
    /// Days of renown work for each point of renown (10).
    pub days_per_renown: u32,
    /// "other": what is added to its d100 roll on its own table (outcomes
    /// whose `table` is the activity's id): "level", "days" or nothing.
    pub adds: String,
    /// "checks": the checks made at the end. Several, each against a DC:
    /// the result goes by how many succeed (its table's `roll = [2, 2]`).
    /// One with no DC: by its total.
    pub checks: Vec<Check>,
    /// "checks": what the character goes for, each with its DC, its prize
    /// and its cost (a crime's target, carousing's company).
    pub choices: Vec<Choice>,
    /// "checks": each check's DC rolled instead ("5 + 2d10").
    pub dc_roll: String,
    /// "checks": a stake between these gp (gambling); a result's `stake`
    /// multiplies it.
    pub stake: (u32, u32),
    /// "checks": +1 to the check for each this many gp spent beyond the
    /// cost, and for each workweek beyond the first when `bonus_weeks`; at
    /// most `bonus_max`.
    pub bonus_gp: u32,
    pub bonus_weeks: bool,
    pub bonus_max: i32,
    /// "checks": selling an item from the inventory at `prices`' base.
    pub sells: bool,
    /// A complication's chance, in percent, for each `complication_days`
    /// days (a workweek: 5), rolled on the table `<id>_complications` (or
    /// the choice's).
    pub complication: u32,
    pub complication_days: u32,
    /// "checks": a complication whenever this many checks succeed (a crime
    /// that only half works).
    pub complication_on: Vec<u32>,
    /// Prices by rarity: what a seller asks (dice: "(1d6 + 1) * 10") or a
    /// buyer's base. Halved for a consumable.
    pub prices: Vec<Price>,
    /// "magic_item": the days and gp a magic item takes, by its id or its
    /// rarity (halved for a consumable when by rarity). Only these can be made.
    pub crafting: Vec<Craft>,
    /// "train": days taken off for each point of Intelligence modifier.
    pub days_per_int: u32,
    pub summary: String,
    pub description: String,
    pub page: String,
}

/// One of an activity's checks.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Check {
    /// "skill:stealth", "tool:dex:thieves_tools", "check:con"; several split
    /// by "|" are the character's choice (the best is taken).
    pub roll: String,
    /// What it is for, shown with it.
    pub label: String,
    /// "hitdie": a roll of the character's largest Hit Die is added.
    pub add: String,
}

/// What a character goes for in a "checks" activity.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Choice {
    pub name: String,
    /// The DC of every check.
    pub dc: i32,
    /// The prize ("100 gp"), which a result's `loot` multiplies.
    pub gold: String,
    /// What it costs ("50 gp").
    pub cost: String,
    /// Its own complications table.
    pub complications: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Price {
    pub rarity: String,
    /// A seller's asking price, as dice in gp: "2d10 * 1000".
    pub asking: String,
    /// A buyer's base price, in gp.
    pub base: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Craft {
    /// An item id ("potion_of_healing") or a rarity ("rare").
    pub of: String,
    pub days: u32,
    /// gp.
    pub cost: u32,
}

/// A line of a d100 table: carousing, business, selling.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Outcome {
    pub table: String,
    /// The lowest and highest total (-999 and 999 for "or lower/higher").
    pub roll: (i32, i32),
    pub text: String,
    /// Coins gained, or lost: "+4d6x10", "-3d6x5".
    pub gold: String,
    /// The lifestyle paid for the days comes back.
    pub lifestyle_back: bool,
    /// A business: this many times its upkeep for each day is paid.
    pub upkeep: f64,
    /// Selling: a buyer's offer and a shady buyer's, as parts of the price.
    pub offer: f64,
    pub shady: f64,
    /// "checks": the stake gained (or lost, below 0) times this.
    pub stake: f64,
    /// "checks": the choice's prize times this; below 0, paid as a fine.
    pub loot: f64,
    /// "checks": earnings of a lifestyle (its id) for a week.
    pub earn: String,
    /// "checks": rolls on a book's magic item table: the table ("A") and
    /// how many times ("1d6"). The items are offered, not bought.
    pub magic: String,
    pub magic_rolls: String,
    /// A complication that might involve a rival.
    pub rival: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Rarity {
    pub rarity: String,
    /// What a buyer pays as a base (gp), days to find one, and the modifier.
    pub price: u32,
    pub find_days: String,
    pub modifier: i32,
    /// Making one: its cost (gp) and the maker's level.
    pub craft_cost: u32,
    pub min_level: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PropertyKind {
    pub name: String,
    /// Upkeep a day ("10 gp"), with its hirelings.
    pub per_day: String,
    pub skilled: u32,
    pub untrained: u32,
    /// Building one as a stronghold: gp and days (0: not built so).
    pub build_cost: u32,
    pub build_days: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settlement {
    pub size: String,
    /// Days a rumor takes there: "2d6".
    pub days: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LevelTraining {
    /// The levels it is for, both ends included.
    pub levels: (u32, u32),
    pub days: u32,
    /// gp, for the whole training.
    pub cost: u32,
}

/// A long piece of work, kept with the character it is for.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Project {
    pub id: String,
    /// craft | train | magic_item | stronghold | level | renown
    pub kind: String,
    pub name: String,
    /// An item made (craft, magic_item).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub item: String,
    /// What training teaches: "tool:Smith's Tools", "language:Elvish".
    #[serde(skip_serializing_if = "String::is_empty")]
    pub learn: String,
    /// A stronghold: the kind of property (it becomes one when done).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub property: String,
    /// The level trained for, or the organization (renown).
    #[serde(skip_serializing_if = "is_zero")]
    pub level: u32,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub organization: String,
    /// Work done and needed, in `unit` ("gp" of value, or "days").
    pub done: u32,
    pub needed: u32,
    pub unit: String,
    /// Other characters helping (ids).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub helpers: Vec<String>,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

impl Project {
    pub fn finished(&self) -> bool {
        self.done >= self.needed
    }
    pub fn progress_text(&self) -> String {
        match self.unit.as_str() {
            "gp" => format!("{} / {} gp", self.done, self.needed),
            _ => format!("{} / {} days", self.done, self.needed),
        }
    }
}

/// A place the party owns, with its upkeep.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Property {
    pub id: String,
    pub name: String,
    /// Its kind in the upkeep table ("Inn, town or city").
    pub kind: String,
    /// Who pays the upkeep (a character id).
    pub owner: String,
    pub per_day_cp: u64,
    /// It earns: run as a business, it may pay its own upkeep.
    pub business: bool,
    /// Paid up to this day (with a calendar), or days gone unpaid (without).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paid: Option<GameDate>,
    #[serde(skip_serializing_if = "is_zero")]
    pub unpaid_days: u32,
    /// Debts a business has run up (each takes from its rolls).
    #[serde(skip_serializing_if = "is_zero")]
    pub debts: u32,
}

impl Downtime {
    pub fn is_empty(&self) -> bool {
        *self == Downtime::default()
    }

    pub fn parse(text: &str) -> anyhow::Result<Self> {
        let d: Downtime = toml::from_str(text)?;
        for a in &d.activities {
            anyhow::ensure!(!a.id.is_empty(), "an activity has no id");
            anyhow::ensure!(KINDS.contains(&a.kind.as_str()), "{}: kind \"{}\" is not one of {}", a.id, a.kind, KINDS.join(", "));
        }
        for l in &d.lifestyles {
            anyhow::ensure!(!l.id.is_empty(), "a lifestyle has no id");
            anyhow::ensure!(coins(&l.per_day).is_some(), "{}: can't read \"{}\" as coins", l.id, l.per_day);
        }
        Ok(d)
    }

    /// Add another file's: entries with the same id (or name) replace.
    pub fn add(&mut self, other: Downtime) {
        fn merge<T>(to: &mut Vec<T>, from: Vec<T>, key: impl Fn(&T) -> String) {
            for x in from {
                match to.iter_mut().find(|t| key(t) == key(&x)) {
                    Some(t) => *t = x,
                    None => to.push(x),
                }
            }
        }
        merge(&mut self.lifestyles, other.lifestyles, |l| l.id.clone());
        merge(&mut self.activities, other.activities, |a| a.id.clone());
        merge(&mut self.outcomes, other.outcomes, |o| format!("{}:{}", o.table, o.roll.0));
        merge(&mut self.rarities, other.rarities, |r| r.rarity.clone());
        merge(&mut self.properties, other.properties, |p| p.name.clone());
        merge(&mut self.settlements, other.settlements, |s| s.size.clone());
        merge(&mut self.level_training, other.level_training, |l| format!("{}", l.levels.0));
        for idea in other.rival_ideas {
            if !self.rival_ideas.contains(&idea) {
                self.rival_ideas.push(idea);
            }
        }
    }

    pub fn activity(&self, id: &str) -> Option<&Activity> {
        self.activities.iter().find(|a| a.id == id)
    }
    pub fn lifestyle(&self, id: &str) -> Option<&Lifestyle> {
        self.lifestyles.iter().find(|l| l.id == id)
    }
    pub fn rarity(&self, rarity: &str) -> Option<&Rarity> {
        self.rarities.iter().find(|r| r.rarity.eq_ignore_ascii_case(rarity))
    }
    pub fn property_kind(&self, name: &str) -> Option<&PropertyKind> {
        self.properties.iter().find(|p| p.name == name)
    }
    /// A lifestyle's cost a day, in copper.
    pub fn lifestyle_cp(&self, id: &str) -> u64 {
        self.lifestyle(id).and_then(|l| coins(&l.per_day)).unwrap_or(0)
    }
    /// The line of a d100 table for a total.
    pub fn outcome(&self, table: &str, total: i32) -> Option<&Outcome> {
        self.outcomes.iter().find(|o| o.table == table && (o.roll.0..=o.roll.1).contains(&total))
    }
    /// Training for a level: its days and cost.
    pub fn level_training(&self, level: u32) -> Option<&LevelTraining> {
        self.level_training.iter().find(|l| (l.levels.0..=l.levels.1).contains(&level))
    }
}

/// Coins written out ("1 gp", "5 sp", "10 gp minimum", "-", ""), in copper.
pub fn coins(text: &str) -> Option<u64> {
    let t = text.trim().to_lowercase();
    if t.is_empty() || t == "-" || t == "—" {
        return Some(0);
    }
    let mut words = t.split_whitespace();
    let n: u64 = words.next()?.replace(',', "").parse().ok()?;
    let per = match words.next()? {
        "cp" => 1,
        "sp" => 10,
        "ep" => 50,
        "gp" => 100,
        "pp" => 1000,
        _ => return None,
    };
    Some(n * per)
}

/// Copper written as coins: "3 gp 5 sp".
pub fn coin_text(cp: u64) -> String {
    let (gp, sp, c) = (cp / 100, cp % 100 / 10, cp % 10);
    let mut parts = Vec::new();
    if gp > 0 {
        parts.push(format!("{gp} gp"));
    }
    if sp > 0 {
        parts.push(format!("{sp} sp"));
    }
    if c > 0 || parts.is_empty() {
        parts.push(format!("{c} cp"));
    }
    parts.join(" ")
}

/// Take `cp` from a purse, keeping the big coins where it can. False (and
/// the purse unchanged) when there isn't enough.
pub fn pay(purse: &mut Currency, cp: u64) -> bool {
    let total = purse.in_copper();
    if total < cp {
        return false;
    }
    let mut left = total - cp;
    let keep = |have: u32, worth: u64, left: &mut u64| -> u32 {
        let n = (have as u64).min(*left / worth);
        *left -= n * worth;
        n as u32
    };
    let pp = keep(purse.pp, 1000, &mut left);
    let gp = keep(purse.gp, 100, &mut left);
    let ep = keep(purse.ep, 50, &mut left);
    let sp = keep(purse.sp, 10, &mut left);
    // the rest in the coins that are left over, big first
    let more_gp = (left / 100) as u32;
    left %= 100;
    let more_sp = (left / 10) as u32;
    left %= 10;
    *purse = Currency { pp, gp: gp + more_gp, ep, sp: sp + more_sp, cp: left as u32 };
    true
}

/// Add `cp` to a purse in gold, silver and copper.
pub fn gain(purse: &mut Currency, cp: u64) {
    purse.gp += (cp / 100) as u32;
    purse.sp += (cp % 100 / 10) as u32;
    purse.cp += (cp % 10) as u32;
}

/// One character's downtime, as the DM set it up.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Plan {
    pub character: String,
    pub activity: String,
    pub days: u32,
    /// The project worked on (its id), or a new one's name.
    pub project: String,
    /// Whose project it is, when helping another character with theirs
    /// (crafting, a magic item): their id. Empty: the character's own.
    pub owner: String,
    /// What a new project makes or teaches (an item id, "tool:...", a
    /// property kind), or the organization for renown.
    pub what: String,
    /// The inventory slot sold.
    pub slot: usize,
    /// The property run as a business.
    pub property: String,
    pub settlement: String,
    /// A profession in an organization, or as a performer.
    pub guild: bool,
    pub performer: bool,
    /// "checks": the choice taken (its place in the list), the stake, and
    /// gp spent beyond the cost for a bonus.
    pub choice: usize,
    pub stake: u32,
    pub spend: u32,
    /// Checks' totals: the player's, or rolled here.
    pub totals: Vec<i32>,
}

/// What a downtime period comes to, before it is applied.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Result {
    pub lines: Vec<String>,
    /// Lifestyle for the days, and other costs, in copper.
    pub lifestyle_cp: u64,
    pub cost_cp: u64,
    /// Coins gained (or lost, below 0), in copper.
    pub gold_cp: i64,
    /// Checks still to make before it is known: (roll, DC, what for).
    pub checks: Vec<(String, i32, String)>,
    /// Work toward the project, in its unit.
    pub work: u32,
    /// A new project to start.
    pub start: Option<Project>,
    /// Selling: the price taken, and the slot it leaves.
    pub sold: Option<(usize, u64)>,
    pub inspiration_days: u32,
    pub renown: Option<(String, u32)>,
    /// A business: days paid for, and a debt run up.
    pub business_days: u32,
    pub debt: bool,
}

impl World {
    /// The library's downtime with the campaign's own added.
    pub fn downtime(&self) -> std::borrow::Cow<'_, Downtime> {
        if self.campaign.downtime.is_empty() {
            return std::borrow::Cow::Borrowed(&self.library.downtime);
        }
        let mut d = self.library.downtime.clone();
        d.add(self.campaign.downtime.clone());
        std::borrow::Cow::Owned(d)
    }

    /// The days from `from` to today, by the setting's calendar.
    pub fn days_since(&self, from: &GameDate) -> Option<i64> {
        let cal = &self.setting.as_ref()?.calendar;
        Some(cal.ordinal(self.campaign.date.as_ref()?) - cal.ordinal(from))
    }

    /// Properties whose upkeep is due: (index, days owed).
    pub fn upkeep_due(&self) -> Vec<(usize, u32)> {
        self.campaign
            .properties
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let owed = match &p.paid {
                    Some(d) => self.days_since(d).unwrap_or(0).max(0) as u32,
                    None => p.unpaid_days,
                };
                (owed as i64 >= UPKEEP_DAYS).then_some((i, owed))
            })
            .collect()
    }

    /// Pay a property's upkeep for `days` from its owner. The line for the log.
    pub fn pay_upkeep(&mut self, index: usize, days: u32) -> std::result::Result<String, String> {
        let p = self.campaign.properties.get(index).ok_or("no such property")?.clone();
        let cost = p.per_day_cp * days as u64;
        let owner = self.campaign.character_mut(&p.owner).ok_or(format!("{} has no owner to pay for it", p.name))?;
        if !pay(&mut owner.currency, cost) {
            return Err(format!("{} can't pay {} for {}", owner.name, coin_text(cost), p.name));
        }
        let who = owner.name.clone();
        self.mark_paid(index, days);
        Ok(format!("{who} pays {} upkeep for {} ({days} days)", coin_text(cost), p.name))
    }

    fn mark_paid(&mut self, index: usize, days: u32) {
        let cal = self.setting.as_ref().map(|s| s.calendar.clone());
        let today = self.campaign.date.clone();
        let Some(p) = self.campaign.properties.get_mut(index) else { return };
        match (&cal, &p.paid, &today) {
            (Some(cal), Some(paid), _) => p.paid = Some(cal.add_days(paid, days as i64)),
            (Some(_), None, Some(today)) => p.paid = Some(today.clone()),
            _ => p.unpaid_days = p.unpaid_days.saturating_sub(days),
        }
    }

    /// Days pass for properties without a calendar to count them.
    pub fn days_pass(&mut self, days: u32) {
        let dated = self.setting.is_some() && self.campaign.date.is_some();
        if dated {
            if let (Some(s), Some(d)) = (self.setting.as_ref(), self.campaign.date.as_ref()) {
                self.campaign.date = Some(s.calendar.add_days(d, days as i64));
            }
        }
        for p in &mut self.campaign.properties {
            if p.paid.is_none() {
                p.unpaid_days += days;
            }
        }
    }

    /// What a character's downtime comes to. Checks not yet made are listed
    /// in `checks` (the plan's `totals` hold those made, in order).
    pub fn resolve(&self, plan: &Plan, rng: &mut Rng) -> Result {
        let mut r = Result::default();
        let d = self.downtime();
        let Some(ch) = self.campaign.character(&plan.character) else { return r };
        let Some(a) = d.activity(&plan.activity) else {
            r.lines.push("No activity picked.".into());
            return r;
        };
        let days = plan.days;
        // lifestyle for the days
        let own = d.lifestyle_cp(&ch.lifestyle);
        let mut covered = if !a.charges.is_empty() { d.lifestyle_cp(&a.charges) } else { own };
        let covers = match (plan.performer, plan.guild) {
            (true, _) if !a.covers_performer.is_empty() => a.covers_performer.as_str(),
            (_, true) if !a.covers_guild.is_empty() => a.covers_guild.as_str(),
            _ => a.covers.as_str(),
        };
        if !covers.is_empty() && own <= d.lifestyle_cp(covers) {
            covered = 0;
        } else if !a.halves.is_empty() && ch.lifestyle == a.halves {
            covered = own / 2;
        }
        r.lifestyle_cp = covered * days as u64;
        let per_day = coins(&a.cost_per_day).unwrap_or(0);
        r.cost_cp = per_day * days as u64;
        let total = |i: usize| plan.totals.get(i).copied();
        let need = |r: &mut Result, i: usize, roll: &str, dc: i32, why: &str| -> Option<i32> {
            match total(i) {
                Some(t) => Some(t),
                None => {
                    r.checks.push((roll.to_string(), dc, why.to_string()));
                    None
                }
            }
        };
        // helping another with their project
        let helping = !plan.owner.is_empty() && plan.owner != plan.character;
        let holder = if helping { self.campaign.character(&plan.owner) } else { Some(ch) };
        let project = holder.and_then(|h| h.projects.iter().find(|p| p.id == plan.project));
        if helping && !HELPED.contains(&a.kind.as_str()) {
            r.lines.push(format!("{} can't be shared.", a.name));
            return r;
        }
        if helping && project.is_none() {
            r.lines.push("Pick the project to help with.".into());
            return r;
        }
        // complications: more than the chance gives, and the table rolled on
        let mut trouble = (0u32, String::new());
        match a.kind.as_str() {
            "craft" | "magic_item" | "train" | "stronghold" | "renown" => {
                let p = project.cloned().or_else(|| self.new_project(ch, a, plan));
                let Some(p) = p else {
                    r.lines.push(if a.kind == "magic_item" && !a.crafting.is_empty() { "Pick an item this can make.".into() } else { "Pick what to work on.".into() });
                    return r;
                };
                // a project counted in gp of work, or in days
                let work = match a.kind.as_str() {
                    "craft" | "magic_item" if p.unit == "gp" => (coins(&a.progress).unwrap_or(0) / 100) as u32 * days,
                    _ => days,
                };
                if a.kind == "magic_item" && a.crafting.is_empty() {
                    if let Some(min) = self.library.items.get(&p.item).and_then(|i| d.rarity(&i.rarity)).map(|x| x.min_level) {
                        if ch.total_level() < min {
                            r.lines.push(format!("{} needs to be level {min} to make it.", ch.name));
                        }
                    }
                }
                let left = p.needed.saturating_sub(p.done);
                r.work = work.min(left);
                if a.kind == "craft" {
                    r.cost_cp += (r.work as f64 * 100.0 * a.materials) as u64;
                } else if a.kind == "magic_item" && p.unit == "days" {
                    // the cost spread over the days
                    if let Some((_, cost)) = self.library.items.get(&p.item).and_then(|i| craft_for(a, i)) {
                        r.cost_cp = cost as u64 * 100 * r.work as u64 / p.needed.max(1) as u64;
                    }
                } else if a.kind == "magic_item" {
                    r.cost_cp = r.work as u64 * 100;
                }
                if a.kind == "train" && a.days > 0 {
                    r.cost_cp = per_day * r.work as u64;
                }
                if p.kind == "level" {
                    // the table's cost spread over the days
                    if let Some(t) = d.level_training(p.level).filter(|t| t.days > 0) {
                        r.cost_cp = t.cost as u64 * 100 * r.work as u64 / t.days as u64;
                    }
                }
                if helping {
                    r.lines.push(format!("{} helps {} with {}.", ch.name, holder.map(|h| h.name.as_str()).unwrap_or(""), p.name));
                }
                r.lines.push(format!("{}: {} more ({} → {})", p.name, if p.unit == "gp" { format!("{} gp of work", r.work) } else { format!("{} days", r.work) }, p.progress_text(), Project { done: p.done + r.work, ..p.clone() }.progress_text()));
                if p.done + r.work >= p.needed {
                    r.lines.push(format!("{} is finished.", p.name));
                    if a.kind == "renown" {
                        r.renown = Some((p.organization.clone(), 1));
                    }
                }
                if project.is_none() {
                    r.start = Some(p);
                }
            }
            "profession" => {
                r.lines.push(format!("{} works {days} days{}.", ch.name, if covered == 0 { ", which pays their lifestyle" } else { "" }));
            }
            "research" => {
                r.lines.push(format!("{} researches for {days} days: you say what they find.", ch.name));
            }
            "recuperate" => {
                if days < a.days {
                    r.lines.push(format!("Recuperating takes {} days before the save.", a.days));
                } else if let Some(t) = need(&mut r, 0, &a.check, a.dc, "recuperating") {
                    r.lines.push(if t >= a.dc { format!("{t} against DC {}: {} ends one effect that stops their healing, or has advantage on saves against a disease or poison for 24 hours.", a.dc, ch.name) } else { format!("{t} against DC {}: no better.", a.dc) });
                }
            }
            "carouse" => {
                let roll = rng.roll_die(100) as i32;
                let t = roll + ch.total_level() as i32;
                match d.outcome("carousing", t) {
                    Some(o) => {
                        r.lines.push(format!("d100 {roll} + level {} = {t}: {}", ch.total_level(), o.text));
                        r.gold_cp += gold(&o.gold, rng, &mut r.lines);
                        if o.lifestyle_back {
                            r.lifestyle_cp = 0;
                        }
                    }
                    None => r.lines.push(format!("d100 {roll} + level = {t}: no table line for it (a carousing table goes in a downtime.toml)")),
                }
            }
            "business" => {
                let Some((pi, prop)) = self.campaign.properties.iter().enumerate().find(|(_, p)| p.id == plan.property) else {
                    r.lines.push("Pick the business.".into());
                    return r;
                };
                let counted = if a.max_days > 0 { days.min(a.max_days) } else { days };
                let roll = rng.roll_die(100) as i32;
                let t = roll + counted as i32 + a.debt * prop.debts as i32;
                let debt_text = if prop.debts > 0 { format!(" {} for debts", a.debt * prop.debts as i32) } else { String::new() };
                match d.outcome("business", t) {
                    Some(o) => {
                        r.lines.push(format!("d100 {roll} + {counted} days{debt_text} = {t}: {}", o.text));
                        if o.upkeep > 0.0 {
                            r.cost_cp += (prop.per_day_cp as f64 * o.upkeep * days as f64) as u64;
                        }
                        r.gold_cp += gold(&o.gold, rng, &mut r.lines);
                        r.business_days = days;
                        let _ = pi;
                    }
                    None => r.lines.push(format!("d100 {roll} = {t}: no table line for it")),
                }
            }
            "sell" => {
                let Some(slot) = ch.inventory.get(plan.slot) else {
                    r.lines.push("Pick the item to sell.".into());
                    return r;
                };
                let item = self.library.item_for(slot);
                let rarity = item.as_ref().map(|i| i.rarity.clone()).unwrap_or_default();
                let Some(rr) = d.rarity(&rarity).filter(|x| x.price > 0) else {
                    r.lines.push(format!("A {} item can't be sold in downtime.", if rarity.is_empty() { "mundane" } else { &rarity }));
                    return r;
                };
                let name = item.map(|i| i.name.clone()).unwrap_or_else(|| slot.item.clone());
                let Some(found) = need(&mut r, 0, &a.check, a.dc, "finding a buyer") else { return r };
                if found < a.dc {
                    r.lines.push(format!("{found} against DC {}: no buyer for {name} after 10 days.", a.dc));
                    return r;
                }
                let (wait, _) = crate::weather::change(&rr.find_days, rng).unwrap_or((1, Vec::new()));
                let Some(persuade) = need(&mut r, 1, "skill:persuasion", 0, "the price") else { return r };
                let roll = rng.roll_die(100) as i32;
                let t = roll + rr.modifier + persuade;
                r.lines.push(format!("A buyer for {name} found after {wait} days."));
                match d.outcome("selling", t) {
                    Some(o) => {
                        r.lines.push(format!("d100 {roll} {:+} + Persuasion {persuade} = {t}: {}", rr.modifier, o.text));
                        let best = o.offer.max(o.shady);
                        let price = (rr.price as f64 * best * 100.0) as u64;
                        r.sold = Some((plan.slot, price));
                        r.gold_cp += price as i64;
                    }
                    None => r.lines.push(format!("d100 = {t}: no table line for it")),
                }
            }
            "rites" => {
                if days < a.days {
                    r.lines.push(format!("Rites take at least {} days.", a.days));
                } else {
                    let (n, dice) = crate::weather::change(&a.inspiration, rng).unwrap_or((0, Vec::new()));
                    r.inspiration_days = n.max(0) as u32;
                    r.lines.push(format!("{} has inspiration at the start of each day for the next {n} days ({} {dice:?}).", ch.name, a.inspiration));
                }
            }
            "rumors" => {
                let Some(s) = d.settlements.iter().find(|s| s.size == plan.settlement) else {
                    r.lines.push("Pick the size of the place.".into());
                    return r;
                };
                let (takes, _) = crate::weather::change(&s.days, rng).unwrap_or((1, Vec::new()));
                let takes = takes.max(1) as u32;
                if days < takes {
                    r.lines.push(format!("The rumor needs {takes} days in a {}: it isn't done ({days} days).", s.size.to_lowercase()));
                } else if let Some(t) = need(&mut r, 0, &a.check, a.dc, "the rumor") {
                    r.cost_cp = per_day * takes as u64;
                    r.lines.push(if t >= a.dc { format!("{t} against DC {}: the place\x27s feeling about them shifts one step, as {} wished ({takes} days).", a.dc, ch.name) } else { format!("{t} against DC {}: the rumor goes nowhere ({takes} days).", a.dc) });
                }
            }
            "checks" => trouble = self.resolve_checks(plan, a, ch, &d, rng, &mut r),
            "other" => {
                r.lines.push(format!("{} spends {days} days on {}.", ch.name, a.name));
                if !a.check.is_empty() {
                    let Some(t) = need(&mut r, 0, &a.check, a.dc, &a.name.to_lowercase()) else { return r };
                    r.lines.push(if a.dc <= 0 { format!("Their check: {t}.") } else if t >= a.dc { format!("{t} against DC {}: a success.", a.dc) } else { format!("{t} against DC {}: a failure.", a.dc) });
                }
                if d.outcomes.iter().any(|o| o.table == a.id) {
                    let roll = rng.roll_die(100) as i32;
                    let (add, what) = match a.adds.as_str() {
                        "level" => (ch.total_level() as i32, " + level"),
                        "days" => (days as i32, " + days"),
                        _ => (0, ""),
                    };
                    let t = roll + add;
                    let shown = if add != 0 { format!("d100 {roll}{what} {add} = {t}") } else { format!("d100 {t}") };
                    match d.outcome(&a.id, t) {
                        Some(o) => {
                            r.lines.push(format!("{shown}: {}", o.text));
                            r.gold_cp += gold(&o.gold, rng, &mut r.lines);
                            if o.lifestyle_back {
                                r.lifestyle_cp = 0;
                            }
                        }
                        None => r.lines.push(format!("{shown}: no line of its table for it")),
                    }
                }
            }
            _ => r.lines.push(format!("{} spends {days} days on {}.", ch.name, a.name)),
        }
        if r.checks.is_empty() {
            self.complications(a, &d, days, trouble, rng, &mut r.lines);
        }
        if r.lifestyle_cp > 0 {
            r.lines.push(format!("Lifestyle: {} for {days} days.", coin_text(r.lifestyle_cp)));
        }
        if r.cost_cp > 0 {
            r.lines.push(format!("Costs: {}.", coin_text(r.cost_cp)));
        }
        r
    }

    /// A "checks" activity: its cost and stake, the checks (each against
    /// its DC, or one by its total), and the line of its table that comes of
    /// them. Returns complications owed beyond the chance, and their table.
    fn resolve_checks(&self, plan: &Plan, a: &Activity, ch: &Character, d: &Downtime, rng: &mut Rng, r: &mut Result) -> (u32, String) {
        let weeks = (plan.days / 5).max(1);
        let choice = a.choices.get(plan.choice);
        let table = choice.map(|c| c.complications.clone()).unwrap_or_default();
        if !a.choices.is_empty() && choice.is_none() {
            r.lines.push("Pick what they go for.".into());
            return (0, table);
        }
        if let Some(c) = choice {
            r.lines.push(format!("{}: {}{}.", a.name, c.name, if c.gold.is_empty() { String::new() } else { format!(", for {}", c.gold) }));
        }
        let spend = if a.bonus_gp > 0 { plan.spend as u64 * 100 } else { 0 };
        r.cost_cp += choice.and_then(|c| coins(&c.cost)).unwrap_or(0) + spend;
        let stake = if a.stake.1 > 0 { plan.stake.clamp(a.stake.0, a.stake.1) } else { 0 };
        if stake > 0 {
            r.lines.push(format!("At stake: {stake} gp."));
        }
        // selling: the item and its base price
        let mut sale = None;
        if a.sells {
            let Some(slot) = ch.inventory.get(plan.slot) else {
                r.lines.push("Pick the item to sell.".into());
                return (0, table);
            };
            let item = self.library.item_for(slot);
            let rarity = item.as_ref().map(|i| i.rarity.clone()).unwrap_or_default();
            let Some(p) = a.prices.iter().find(|p| p.rarity.eq_ignore_ascii_case(&rarity) && p.base > 0) else {
                r.lines.push(format!("A {} item has no price to sell at.", if rarity.is_empty() { "mundane" } else { &rarity }));
                return (0, table);
            };
            let half = item.as_ref().is_some_and(|i| consumable(i));
            let name = item.map(|i| i.name.clone()).unwrap_or_else(|| slot.item.clone());
            sale = Some((name, (if half { p.base / 2 } else { p.base }) as u64 * 100));
        }
        let mut bonus = 0;
        bonus += plan.spend.checked_div(a.bonus_gp).unwrap_or(0) as i32;
        if a.bonus_weeks {
            bonus += weeks as i32 - 1;
        }
        if a.bonus_max > 0 {
            bonus = bonus.min(a.bonus_max);
        }
        // the DCs: the choice's, the activity's, or rolled for each check
        let dc = choice.map(|c| c.dc).filter(|x| *x > 0).unwrap_or(a.dc);
        let dcs: Vec<i32> = a.checks.iter().map(|_| if a.dc_roll.is_empty() { dc } else { roll_text(&a.dc_roll, rng).unwrap_or(dc) }).collect();
        let mut missing = false;
        for (i, c) in a.checks.iter().enumerate() {
            if plan.totals.get(i).is_none() {
                let why = if c.label.is_empty() { a.name.to_lowercase() } else { c.label.clone() };
                r.checks.push((self.best_roll(&ch.id, &c.roll), dcs[i], why));
                missing = true;
            }
        }
        if missing {
            return (0, table);
        }
        if a.checks.is_empty() {
            r.lines.push(format!("{} spends {} days: {}.", ch.name, plan.days, a.name));
            return (0, table);
        }
        let mut successes = 0u32;
        let mut first = 0;
        for (i, c) in a.checks.iter().enumerate() {
            let made = plan.totals[i];
            let mut t = made + bonus;
            let mut text = format!("{made}");
            if bonus != 0 {
                text += &format!(" {bonus:+}");
            }
            if c.add == "hitdie" {
                let die = self.largest_hit_die(ch);
                let n = rng.roll_die(die) as i32;
                t += n;
                text += &format!(" + d{die} {n}");
            }
            if i == 0 {
                first = t;
            }
            let label = if c.label.is_empty() { self.roll_line(&ch.id, &self.best_roll(&ch.id, &c.roll)).map(|x| x.0).unwrap_or_else(|| c.roll.clone()) } else { c.label.clone() };
            if dcs[i] > 0 {
                let ok = t >= dcs[i];
                successes += ok as u32;
                let shown = if text == made.to_string() { format!("{t}") } else { format!("{text} = {t}") };
                r.lines.push(format!("{label}: {shown} against DC {}, {}", dcs[i], if ok { "a success" } else { "a failure" }));
            } else {
                r.lines.push(if text == made.to_string() { format!("{label}: {t}") } else { format!("{label}: {text} = {t}") });
            }
        }
        let by_successes = dcs.iter().any(|x| *x > 0);
        let key = if by_successes { successes as i32 } else { first };
        let shown = if by_successes { format!("{successes} success{}", if successes == 1 { "" } else { "es" }) } else { format!("A total of {first}") };
        let more = (by_successes && a.complication_on.contains(&successes)) as u32;
        let Some(o) = d.outcome(&a.id, key) else {
            r.lines.push(format!("{shown}: no line of its table for it."));
            return (more, table);
        };
        r.lines.push(format!("{shown}: {}", o.text));
        r.gold_cp += gold(&o.gold, rng, &mut r.lines);
        if o.stake != 0.0 && stake > 0 {
            let g = (stake as f64 * o.stake * 100.0).round() as i64;
            r.gold_cp += g;
            r.lines.push(format!("The stake: {} {}.", if g < 0 { "loses" } else { "wins" }, coin_text(g.unsigned_abs())));
        }
        if o.loot != 0.0 {
            if let Some(prize) = choice.and_then(|c| coins(&c.gold)) {
                let g = (prize as f64 * o.loot).round() as i64;
                r.gold_cp += g;
                r.lines.push(if g < 0 { format!("A fine of {}.", coin_text(g.unsigned_abs())) } else { format!("The take: {}.", coin_text(g as u64)) });
            }
        }
        if !o.earn.is_empty() {
            let e = d.lifestyle_cp(&o.earn) * 7;
            r.gold_cp += e as i64;
            let name = d.lifestyle(&o.earn).map(|l| l.name.to_lowercase()).unwrap_or_else(|| o.earn.clone());
            r.lines.push(format!("Earns {}: a {name} lifestyle for the week.", coin_text(e)));
        }
        if let Some((name, base)) = &sale {
            if o.offer > 0.0 {
                let price = (*base as f64 * o.offer) as u64;
                r.sold = Some((plan.slot, price));
                r.gold_cp += price as i64;
                r.lines.push(format!("An offer of {} for {name}. They can turn it down: then don't apply.", coin_text(price)));
            }
        }
        if !o.magic.is_empty() {
            self.offer_items(a, o, rng, &mut r.lines);
        }
        (more, table)
    }

    /// Items a seller offers: rolls on a magic item table, each with its
    /// asking price. Only offered: nothing is bought.
    fn offer_items(&self, a: &Activity, o: &Outcome, rng: &mut Rng, lines: &mut Vec<String>) {
        let Some(t) = self.library.treasure.as_ref() else {
            lines.push(format!("Magic item table {}: no treasure tables to roll on.", o.magic));
            return;
        };
        let n = roll_text(if o.magic_rolls.is_empty() { "1" } else { &o.magic_rolls }, rng).unwrap_or(1).max(1);
        lines.push(format!("On offer ({n} from table {}):", o.magic));
        for _ in 0..n {
            let Some(found) = t.magic_item(&o.magic, &self.library, rng) else { continue };
            let item = found.id.as_ref().and_then(|i| self.library.items.get(i));
            let price = item.and_then(|i| a.prices.iter().find(|p| p.rarity.eq_ignore_ascii_case(&i.rarity)).map(|p| (i, p))).and_then(|(i, p)| roll_text(&p.asking, rng).map(|g| if consumable(i) { g / 2 } else { g }));
            let rarity = item.map(|i| format!(", {}", i.rarity)).unwrap_or_default();
            lines.push(format!("  {}{rarity}{}", found.name, price.map(|g| format!(": {g} gp")).unwrap_or_default()));
        }
    }

    /// Complications: the activity's chance for each stretch of days (part
    /// of a stretch, part of the chance), and those owed besides.
    fn complications(&self, a: &Activity, d: &Downtime, days: u32, (more, table): (u32, String), rng: &mut Rng, lines: &mut Vec<String>) {
        let table = if table.is_empty() { format!("{}_complications", a.id) } else { table };
        let top = d.outcomes.iter().filter(|o| o.table == table).map(|o| o.roll.1).max().unwrap_or(0);
        if top <= 0 {
            return;
        }
        let mut times = more;
        if a.complication > 0 {
            let per = if a.complication_days == 0 { 5 } else { a.complication_days };
            for _ in 0..days / per {
                times += (rng.roll_die(100) <= a.complication) as u32;
            }
            let rest = days % per;
            if rest > 0 && rng.roll_die(100 * per) <= a.complication * rest {
                times += 1;
            }
        }
        let rivals: Vec<&str> = self.campaign.rivals.iter().map(|x| x.name.as_str()).collect();
        for _ in 0..times {
            let n = rng.roll_die(top as u32) as i32;
            let Some(o) = d.outcome(&table, n) else { continue };
            let rival = match (o.rival, rivals.is_empty()) {
                (false, _) => String::new(),
                (true, true) => " It might involve a rival.".into(),
                (true, false) => format!(" It might involve a rival ({}).", rivals.join(", ")),
            };
            lines.push(format!("Complication (d{top} {n}): {}{rival}", o.text));
        }
    }

    /// The complications table a plan's activity rolls on, if it has one.
    pub fn complications_table(&self, plan: &Plan) -> Option<String> {
        let d = self.downtime();
        let a = d.activity(&plan.activity)?;
        let own = a.choices.get(plan.choice).map(|c| c.complications.clone()).filter(|t| !t.is_empty());
        let table = own.unwrap_or_else(|| format!("{}_complications", a.id));
        d.outcomes.iter().any(|o| o.table == table).then_some(table)
    }

    /// One complication for a plan, rolled when the DM wants one: the line.
    pub fn roll_complication(&self, plan: &Plan, rng: &mut Rng) -> Option<String> {
        let table = self.complications_table(plan)?;
        let d = self.downtime();
        let a = d.activity(&plan.activity)?.clone();
        let mut lines = Vec::new();
        let once = Activity { complication: 0, ..a };
        self.complications(&once, &d, 0, (1, table), rng, &mut lines);
        lines.pop()
    }

    /// Of a check's choices ("skill:a|skill:b"), the one the character is best at.
    fn best_roll(&self, id: &str, roll: &str) -> String {
        roll.split('|').map(str::trim).max_by_key(|x| self.roll_line(id, x).map(|r| r.1).unwrap_or(-99)).unwrap_or(roll).to_string()
    }

    /// The largest Hit Die of a character's classes.
    fn largest_hit_die(&self, ch: &Character) -> u32 {
        ch.classes.iter().filter_map(|c| self.library.classes.get(&c.class).map(|k| k.hit_die)).max().filter(|d| *d > 0).unwrap_or(8)
    }

    /// A project for a plan that names a new one.
    fn new_project(&self, ch: &Character, a: &Activity, plan: &Plan) -> Option<Project> {
        let d = self.downtime();
        let mut n = ch.projects.len() + 1;
        while ch.projects.iter().any(|p| p.id == format!("{}_{n}", a.kind)) {
            n += 1;
        }
        let id = format!("{}_{n}", a.kind);
        let mut p = Project { id, kind: a.kind.clone(), unit: "days".into(), ..Default::default() };
        match a.kind.as_str() {
            "craft" | "magic_item" => {
                let item = self.library.items.get(&plan.what)?;
                p.item = item.id.clone();
                p.name = item.name.clone();
                p.unit = "gp".into();
                if a.kind == "magic_item" && !a.crafting.is_empty() {
                    // made in days, for what its table says
                    let (days, _) = craft_for(a, item)?;
                    p.unit = "days".into();
                    p.needed = days.max(1);
                    return Some(p);
                }
                p.needed = if a.kind == "craft" {
                    (coins(&item.cost).unwrap_or(0) / 100).max(1) as u32
                } else {
                    let cost = d.rarity(&item.rarity)?.craft_cost;
                    // half for a consumable (a potion, a scroll)
                    if consumable(item) { cost / 2 } else { cost }
                };
            }
            "train" => {
                p.learn = plan.what.clone();
                p.name = format!("Learning {}", plan.what.split_once(':').map(|x| x.1).unwrap_or(&plan.what));
                // fewer days for a sharp mind
                let int = self.roll_line(&ch.id, "check:int").map(|x| x.1).unwrap_or(0).max(0) as u32;
                p.needed = a.days.saturating_sub(int * a.days_per_int).max(1);
            }
            "stronghold" => {
                let k = d.property_kind(&plan.what).filter(|k| k.build_days > 0)?;
                p.property = k.name.clone();
                p.name = format!("Building: {}", k.name);
                p.needed = k.build_days;
            }
            "renown" => {
                let org = plan.what.trim();
                if org.is_empty() {
                    return None;
                }
                let now = ch.renown.get(org).copied().unwrap_or(0);
                p.organization = org.to_string();
                p.name = format!("Renown with {org}");
                p.needed = now.max(1) * a.days_per_renown.max(1);
            }
            _ => return None,
        }
        Some(p)
    }

    /// Make a resolved downtime so: coins paid and gained, projects moved on
    /// and finished, items sold, inspiration, renown. The lines for the log.
    pub fn apply(&mut self, plan: &Plan, r: &Result) -> std::result::Result<Vec<String>, String> {
        let a = self.downtime().activity(&plan.activity).cloned().ok_or("no activity")?;
        let ch = self.campaign.character(&plan.character).ok_or("no such character")?.clone();
        let helping = !plan.owner.is_empty() && plan.owner != plan.character;
        if helping {
            let owner = self.campaign.character(&plan.owner).ok_or("no such character to help")?;
            if !owner.projects.iter().any(|p| p.id == plan.project) {
                return Err(format!("{}'s project is finished or gone", owner.name));
            }
        }
        let mut log = Vec::new();
        let mut c = ch.clone();
        let pay_all = r.lifestyle_cp + r.cost_cp;
        if !pay(&mut c.currency, pay_all) {
            if a.kind == "business" {
                // a business that can't pay runs up a debt
                if let Some(p) = self.campaign.properties.iter_mut().find(|p| p.id == plan.property) {
                    p.debts += 1;
                }
                log.push(format!("{} can't pay {}: the business runs up a debt", c.name, coin_text(pay_all)));
            } else {
                return Err(format!("{} has only {} of the {} it costs", c.name, coin_text(c.currency.in_copper()), coin_text(pay_all)));
            }
        } else if pay_all > 0 {
            log.push(format!("{} pays {}", c.name, coin_text(pay_all)));
        }
        if r.gold_cp > 0 {
            gain(&mut c.currency, r.gold_cp as u64);
            log.push(format!("{} gains {}", c.name, coin_text(r.gold_cp as u64)));
        } else if r.gold_cp < 0 {
            let lost = (-r.gold_cp) as u64;
            let had = c.currency.in_copper();
            if !pay(&mut c.currency, lost) {
                c.currency = Currency::default();
            }
            log.push(format!("{} loses {}", c.name, coin_text(lost.min(had))));
        }
        if let Some((slot, _)) = r.sold {
            if let Some(item) = c.inventory.get_mut(slot) {
                item.qty = item.qty.saturating_sub(1);
                if item.qty == 0 {
                    c.inventory.remove(slot);
                }
            }
        }
        if r.inspiration_days > 0 {
            c.inspiration = true;
        }
        // the project: their own, or the one they help with
        if helping {
            let mut o = self.campaign.character(&plan.owner).cloned().ok_or("no such character to help")?;
            if let Some(line) = self.work_on(&mut o, &plan.project, r.work, Some(&c.id)) {
                log.push(line);
            }
            if r.work > 0 {
                log.push(format!("{} helps {} ({} gp of work)", c.name, o.name, r.work));
            }
            if let Some(slot) = self.campaign.character_mut(&plan.owner) {
                *slot = o;
            }
            self.sync_combatant_from_pc(&plan.owner);
        } else {
            if let Some(p) = &r.start {
                c.projects.push(p.clone());
            }
            let pid = r.start.as_ref().map(|p| p.id.clone()).unwrap_or_else(|| plan.project.clone());
            if let Some(line) = self.work_on(&mut c, &pid, r.work, None) {
                log.push(line);
            }
        }
        if a.kind == "business" && r.business_days > 0 {
            if let Some(i) = self.campaign.properties.iter().position(|p| p.id == plan.property) {
                self.mark_paid(i, r.business_days);
            }
        }
        if let Some(slot) = self.campaign.character_mut(&plan.character) {
            *slot = c;
        }
        self.sync_combatant_from_pc(&plan.character);
        for l in &log {
            self.campaign.log(l.clone());
        }
        self.touch();
        Ok(log)
    }

    /// Work on one of a character's projects (by a helper, when given): the
    /// line for the log when it is finished.
    fn work_on(&mut self, c: &mut Character, id: &str, work: u32, helper: Option<&str>) -> Option<String> {
        let p = c.projects.iter_mut().find(|p| p.id == id)?;
        p.done = (p.done + work).min(p.needed.max(p.done));
        if let Some(h) = helper {
            if !p.helpers.iter().any(|x| x == h) {
                p.helpers.push(h.to_string());
            }
        }
        if !p.finished() {
            return None;
        }
        let p = p.clone();
        c.projects.retain(|x| x.id != p.id);
        Some(self.finish(c, &p))
    }

    /// A finished project does what it was for. The line for the log.
    fn finish(&mut self, c: &mut Character, p: &Project) -> String {
        match p.kind.as_str() {
            "craft" | "magic_item" => {
                match c.inventory.iter_mut().find(|i| i.item == p.item && !i.custom) {
                    Some(i) => i.qty += 1,
                    None => c.inventory.push(InventoryItem { item: p.item.clone(), qty: 1, ..Default::default() }),
                }
                format!("{} finishes {}", c.name, p.name)
            }
            "train" => {
                let (what, name) = p.learn.split_once(':').unwrap_or(("tool", p.learn.as_str()));
                let list = if what == "language" { &mut c.languages } else { &mut c.tool_proficiencies };
                if !list.iter().any(|x| x.eq_ignore_ascii_case(name)) {
                    list.push(name.to_string());
                }
                format!("{} learns {name}", c.name)
            }
            "stronghold" => {
                let per = self.downtime().property_kind(&p.property).and_then(|k| coins(&k.per_day)).unwrap_or(0);
                let id = format!("property_{}", self.campaign.properties.len() + 1);
                self.campaign.properties.push(Property { id, name: p.property.clone(), kind: p.property.clone(), owner: c.id.clone(), per_day_cp: per, paid: self.campaign.date.clone(), ..Default::default() });
                format!("{}'s {} is built", c.name, p.property.to_lowercase())
            }
            "level" => {
                c.level_ups += 1;
                format!("{} has trained for level {} and can level up", c.name, p.level)
            }
            "renown" => {
                let n = c.renown.entry(p.organization.clone()).or_insert(0);
                *n += 1;
                format!("{}'s renown with {} is now {n}", c.name, p.organization)
            }
            _ => format!("{} finishes {}", c.name, p.name),
        }
    }

    /// With training to gain levels on, a level the DM gives is a project of
    /// training first. False when there is no table to train by.
    pub fn start_level_training(&mut self, id: &str) -> bool {
        let Some(c) = self.campaign.character(id) else { return false };
        let level = c.total_level() + c.level_ups + c.projects.iter().filter(|p| p.kind == "level").count() as u32 + 1;
        let Some(t) = self.downtime().level_training(level).cloned() else { return false };
        let name = c.name.clone();
        let c = self.campaign.character_mut(id).unwrap();
        c.projects.push(Project { id: format!("level_{level}"), kind: "level".into(), name: format!("Training for level {level}"), level, needed: t.days, unit: "days".into(), ..Default::default() });
        self.campaign.log(format!("{name} must train {} days ({} gp) for level {level}", t.days, t.cost));
        true
    }
}

/// Coins from a table's dice ("+4d6x10", "-3d6x5"), in copper, with a line
/// for the rolls.
fn gold(text: &str, rng: &mut Rng, lines: &mut Vec<String>) -> i64 {
    if text.trim().is_empty() {
        return 0;
    }
    match crate::weather::change(text, rng) {
        Some((gp, dice)) => {
            lines.push(if dice.is_empty() { format!("{gp:+} gp") } else { format!("{text} {dice:?} = {gp:+} gp") });
            gp as i64 * 100
        }
        None => 0,
    }
}

/// A potion, a scroll or the like: half the price and half the making.
fn consumable(item: &crate::model::Item) -> bool {
    item.kind == "consumable" || item.kind == "potion" || item.kind == "scroll"
}

/// The days and gp an item takes by an activity's `crafting`: its own line,
/// or its rarity's (halved for a consumable).
pub fn craft_for(a: &Activity, item: &crate::model::Item) -> Option<(u32, u32)> {
    if let Some(c) = a.crafting.iter().find(|c| c.of == item.id) {
        return Some((c.days, c.cost));
    }
    let c = a.crafting.iter().find(|c| !item.rarity.is_empty() && c.of.eq_ignore_ascii_case(&item.rarity))?;
    Some(if consumable(item) { (c.days / 2, c.cost / 2) } else { (c.days, c.cost) })
}

/// A number from dice: "5 + 2d10", "(1d6 + 1) * 10".
fn roll_text(text: &str, rng: &mut Rng) -> Option<i32> {
    crate::expr::roll(text, &crate::expr::Env::new(), rng).ok().map(|e| e.int() as i32)
}

/// Someone set against the party, worked on between adventures: what they
/// want, what they have, and the steps of their plan (an action of theirs,
/// or an event that happens). When downtime is resolved, the next step
/// moves on.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Rival {
    pub id: String,
    pub name: String,
    /// Who they are ("a jealous noble").
    pub who: String,
    pub goal: String,
    pub assets: String,
    pub steps: Vec<RivalStep>,
    pub notes: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct RivalStep {
    pub text: String,
    /// Their own doing; otherwise something that happens.
    pub action: bool,
    pub done: bool,
}

impl Rival {
    /// The step their plan comes to next.
    pub fn next(&self) -> Option<&RivalStep> {
        self.steps.iter().find(|s| !s.done)
    }
}

impl World {
    /// A new rival in the campaign: its id.
    pub fn add_rival(&mut self, name: &str, who: &str) -> String {
        let mut n = self.campaign.rivals.len() + 1;
        while self.campaign.rivals.iter().any(|r| r.id == format!("rival_{n}")) {
            n += 1;
        }
        let id = format!("rival_{n}");
        self.campaign.rivals.push(Rival { id: id.clone(), name: name.trim().to_string(), who: who.trim().to_string(), ..Default::default() });
        self.touch();
        id
    }

    /// A rival's plan moves on a step: the line for the log.
    pub fn rival_step(&mut self, id: &str) -> Option<String> {
        let r = self.campaign.rivals.iter_mut().find(|r| r.id == id)?;
        let s = r.steps.iter_mut().find(|s| !s.done)?;
        s.done = true;
        let line = format!("{}: {}", r.name, s.text);
        self.campaign.log(line.clone());
        self.touch();
        Some(line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Item;

    const FILE_A: &str = r#"
[[lifestyles]]
id = "plain"
name = "Plain"
per_day = "2 sp"
[[lifestyles]]
id = "fancy"
name = "Fancy"
per_day = "3 gp"
[[activities]]
id = "whittling"
name = "Whittling"
kind = "craft"
progress = "4 gp"
materials = 0.5
covers = "plain"
[[activities]]
id = "lessons"
name = "Lessons"
kind = "train"
days = 20
cost_per_day = "1 sp"
"#;

    const FILE_B: &str = r#"
[[activities]]
id = "revels"
name = "Revels"
kind = "carouse"
charges = "fancy"
[[outcomes]]
table = "carousing"
roll = [-999, 50]
text = "A dull night."
[[outcomes]]
table = "carousing"
roll = [51, 999]
text = "A lucky night."
gold = "+2d4x10"
lifestyle_back = true
[[activities]]
id = "lifestyles_too"
name = "Patched"
kind = "research"
[[properties]]
name = "Hut"
per_day = "1 gp"
build_cost = 100
build_days = 5
[[level_training]]
levels = [2, 5]
days = 7
cost = 9
"#;

    fn world() -> World {
        let mut w = World::new(Vec::new());
        let mut d = Downtime::parse(FILE_A).unwrap();
        d.add(Downtime::parse(FILE_B).unwrap());
        w.library.downtime = d;
        w.library.items.insert("stool".into(), Item { id: "stool".into(), name: "Stool".into(), cost: "10 gp".into(), ..Default::default() });
        let mut c = Character::new("bo", "Bo");
        c.lifestyle = "plain".into();
        c.currency.gp = 50;
        w.campaign.characters.push(c);
        w
    }

    #[test]
    fn coins_are_read_paid_and_gained() {
        assert_eq!(coins("10 gp minimum"), Some(1000));
        assert_eq!(coins("2 sp"), Some(20));
        assert_eq!(coins("-"), Some(0));
        assert_eq!(coins("lots"), None);
        let mut purse = Currency { pp: 1, gp: 2, sp: 3, ..Default::default() };
        assert!(pay(&mut purse, 250));
        assert_eq!(purse.in_copper(), 1230 - 250);
        assert_eq!(purse.pp, 0, "the platinum is broken for change");
        assert!(!pay(&mut purse, 100_000));
        gain(&mut purse, 1234);
        assert_eq!(purse.in_copper(), 980 + 1234);
        assert_eq!(coin_text(1234), "12 gp 3 sp 4 cp");
    }

    #[test]
    fn files_add_up_and_an_unknown_kind_is_refused() {
        let w = world();
        assert_eq!(w.downtime().activities.len(), 4);
        assert!(Downtime::parse("[[activities]]\nid = \"x\"\nkind = \"juggling\"").is_err());
    }

    #[test]
    fn crafting_makes_progress_and_finishes_the_item() {
        let mut w = world();
        let plan = Plan { character: "bo".into(), activity: "whittling".into(), days: 2, what: "stool".into(), ..Default::default() };
        let r = w.resolve(&plan, &mut Rng::seeded(1));
        assert_eq!(r.work, 8);
        assert_eq!(r.lifestyle_cp, 0, "whittling pays for a plain life");
        assert_eq!(r.cost_cp, 400, "materials: half of 8 gp");
        w.apply(&plan, &r).unwrap();
        let c = w.campaign.character("bo").unwrap();
        assert_eq!((c.projects.len(), c.projects[0].done, c.currency.gp), (1, 8, 46));
        let plan = Plan { project: c.projects[0].id.clone(), ..plan };
        let r = w.resolve(&plan, &mut Rng::seeded(1));
        assert_eq!(r.work, 2, "only what is left");
        w.apply(&plan, &r).unwrap();
        let c = w.campaign.character("bo").unwrap();
        assert!(c.projects.is_empty() && c.inventory.iter().any(|i| i.item == "stool"));
    }

    #[test]
    fn a_helper_works_on_someone_elses_project_and_pays_their_own_share() {
        let mut w = world();
        let mut al = Character::new("al", "Al");
        al.currency.gp = 20;
        w.campaign.characters.push(al);
        let plan = Plan { character: "bo".into(), activity: "whittling".into(), days: 1, what: "stool".into(), ..Default::default() };
        let r = w.resolve(&plan, &mut Rng::seeded(1));
        w.apply(&plan, &r).unwrap();
        let pid = w.campaign.character("bo").unwrap().projects[0].id.clone();
        // Al helps with Bo's stool: 4 gp of work, 2 gp of materials from Al
        let help = Plan { character: "al".into(), activity: "whittling".into(), days: 1, project: pid.clone(), owner: "bo".into(), ..Default::default() };
        let r = w.resolve(&help, &mut Rng::seeded(1));
        assert_eq!((r.work, r.cost_cp), (4, 200));
        w.apply(&help, &r).unwrap();
        let bo = w.campaign.character("bo").unwrap();
        assert_eq!((bo.projects[0].done, bo.projects[0].helpers.clone()), (8, vec!["al".to_string()]));
        assert_eq!(w.campaign.character("al").unwrap().currency.gp, 18);
        // the rest finishes it, and the stool is Bo's
        let r = w.resolve(&help, &mut Rng::seeded(1));
        assert_eq!(r.work, 2);
        w.apply(&help, &r).unwrap();
        assert!(w.campaign.character("bo").unwrap().inventory.iter().any(|i| i.item == "stool"));
        assert!(w.campaign.character("al").unwrap().inventory.is_empty());
        assert!(w.apply(&help, &r).is_err(), "nothing left to help with");
        // training can't be shared
        let lessons = Plan { activity: "lessons".into(), ..help };
        assert_eq!(w.resolve(&lessons, &mut Rng::seeded(1)).work, 0);
    }

    #[test]
    fn the_campaigns_own_activity_rolls_its_own_table() {
        let mut w = world();
        w.campaign.downtime.activities.push(Activity { id: "own_pit".into(), name: "Pit fighting".into(), kind: "other".into(), adds: "level".into(), check: "skill:athletics".into(), dc: 12, ..Default::default() });
        w.campaign.downtime.outcomes.push(Outcome { table: "own_pit".into(), roll: (-999, 999), text: "A purse.".into(), gold: "+1d4x10".into(), ..Default::default() });
        assert_eq!(w.downtime().activities.len(), 5);
        let plan = Plan { character: "bo".into(), activity: "own_pit".into(), days: 3, ..Default::default() };
        let r = w.resolve(&plan, &mut Rng::seeded(2));
        assert_eq!(r.checks.len(), 1, "the check is asked first");
        let r = w.resolve(&Plan { totals: vec![15], ..plan.clone() }, &mut Rng::seeded(2));
        assert!(r.lines.iter().any(|l| l.contains("a success")) && r.lines.iter().any(|l| l.contains("A purse.")));
        assert!(r.gold_cp >= 1000);
        assert!(w.library.downtime.activity("own_pit").is_none(), "kept with the campaign");
    }

    #[test]
    fn training_teaches_and_carousing_rolls_its_table() {
        let mut w = world();
        let plan = Plan { character: "bo".into(), activity: "lessons".into(), days: 20, what: "language:Elvish".into(), ..Default::default() };
        let r = w.resolve(&plan, &mut Rng::seeded(1));
        assert_eq!((r.work, r.cost_cp, r.lifestyle_cp), (20, 200, 400));
        w.apply(&plan, &r).unwrap();
        assert!(w.campaign.character("bo").unwrap().languages.contains(&"Elvish".to_string()));
        let plan = Plan { character: "bo".into(), activity: "revels".into(), days: 3, ..Default::default() };
        for seed in 0..20 {
            let r = w.resolve(&plan, &mut Rng::seeded(seed));
            if r.lines[0].contains("lucky") {
                assert!(r.gold_cp >= 2000 && r.lifestyle_cp == 0);
            } else {
                assert_eq!(r.lifestyle_cp, 900, "fancy, not their own");
            }
        }
    }

    #[test]
    fn upkeep_comes_due_and_level_training_comes_first() {
        let mut w = world();
        w.campaign.properties.push(Property { id: "p1".into(), name: "Hut".into(), owner: "bo".into(), per_day_cp: 100, ..Default::default() });
        w.days_pass(29);
        assert!(w.upkeep_due().is_empty());
        w.days_pass(1);
        assert_eq!(w.upkeep_due(), vec![(0, 30)]);
        w.pay_upkeep(0, 30).unwrap();
        assert!(w.upkeep_due().is_empty());
        assert_eq!(w.campaign.character("bo").unwrap().currency.gp, 20);
        assert!(w.start_level_training("bo"));
        let c = w.campaign.character("bo").unwrap();
        assert_eq!((c.projects[0].needed, c.level_ups), (7, 0));
        // giving a level with the rule on starts the training; without it, the level
        w.campaign.characters[0].projects.clear();
        w.campaign.settings.train_to_level = true;
        w.offer_level("bo", true).unwrap();
        let c = w.campaign.character("bo").unwrap();
        assert_eq!((c.projects.len(), c.level_ups), (1, 0));
        w.offer_level("bo", false).unwrap();
        assert!(w.campaign.character("bo").unwrap().projects.is_empty(), "taking it back drops the training");
        w.campaign.settings.train_to_level = false;
        w.offer_level("bo", true).unwrap();
        assert_eq!(w.campaign.character("bo").unwrap().level_ups, 1);
    }

    const FILE_C: &str = r#"
[[activities]]
id = "heist"
name = "Heist"
kind = "checks"
complication_on = [1]
checks = [{ roll = "skill:stealth" }, { roll = "check:dex" }]
choices = [{ name = "A baker", dc = 12, gold = "40 gp", cost = "3 gp" }]
[[outcomes]]
table = "heist"
roll = [0, 0]
text = "Caught."
loot = -1.0
[[outcomes]]
table = "heist"
roll = [1, 1]
text = "Away with nothing."
[[outcomes]]
table = "heist"
roll = [2, 2]
text = "All of it."
loot = 1.0
[[outcomes]]
table = "heist_complications"
roll = [1, 2]
text = "A witness."
rival = true
[[activities]]
id = "dice"
name = "Dice"
kind = "checks"
stake = [5, 50]
checks = [{ roll = "skill:insight" }]
[[outcomes]]
table = "dice"
roll = [-999, 11]
text = "Lost."
stake = -1.0
[[outcomes]]
table = "dice"
roll = [12, 999]
text = "Won."
stake = 3.0
[[activities]]
id = "tinker"
name = "Tinker"
kind = "magic_item"
crafting = [{ of = "uncommon", days = 6, cost = 30 }]
"#;

    #[test]
    fn checks_go_by_successes_or_by_total() {
        let mut w = world();
        w.library.downtime.add(Downtime::parse(FILE_C).unwrap());
        w.library.items.insert("lamp".into(), Item { id: "lamp".into(), name: "Lamp".into(), rarity: "uncommon".into(), ..Default::default() });
        w.add_rival("Mott", "a jealous baker");
        let mut plan = Plan { character: "bo".into(), activity: "heist".into(), days: 5, ..Default::default() };
        let r = w.resolve(&plan, &mut Rng::seeded(1));
        assert_eq!(r.checks.len(), 2, "both checks are asked for");
        assert_eq!(r.checks[0].1, 12, "at the choice's DC");
        // both succeed: the whole take, less what it cost
        plan.totals = vec![15, 12];
        let r = w.resolve(&plan, &mut Rng::seeded(1));
        assert_eq!((r.gold_cp, r.cost_cp), (4000, 300));
        // none: a fine as large as the take
        plan.totals = vec![3, 4];
        assert_eq!(w.resolve(&plan, &mut Rng::seeded(1)).gold_cp, -4000);
        // one: nothing, and a complication that might be the rival's
        plan.totals = vec![15, 4];
        let r = w.resolve(&plan, &mut Rng::seeded(1));
        assert_eq!(r.gold_cp, 0);
        assert!(r.lines.iter().any(|l| l.contains("A witness.") && l.contains("Mott")), "{:?}", r.lines);
        // by total, with a stake kept in its bounds
        let mut plan = Plan { character: "bo".into(), activity: "dice".into(), days: 5, stake: 500, totals: vec![14], ..Default::default() };
        assert_eq!(w.resolve(&plan, &mut Rng::seeded(1)).gold_cp, 150 * 100);
        plan.totals = vec![2];
        assert_eq!(w.resolve(&plan, &mut Rng::seeded(1)).gold_cp, -50 * 100);
        // a magic item made in days by its rarity's line
        let plan = Plan { character: "bo".into(), activity: "tinker".into(), days: 3, what: "lamp".into(), ..Default::default() };
        let r = w.resolve(&plan, &mut Rng::seeded(1));
        let p = r.start.clone().unwrap();
        assert_eq!((p.needed, p.unit.as_str(), r.work, r.cost_cp), (6, "days", 3, 1500));
        // a rival's plan moves on a step at a time
        let id = w.campaign.rivals[0].id.clone();
        w.campaign.rivals[0].steps = vec![RivalStep { text: "Spreads a rumor".into(), action: true, done: false }, RivalStep { text: "A fire at the mill".into(), ..Default::default() }];
        assert_eq!(w.rival_step(&id).as_deref(), Some("Mott: Spreads a rumor"));
        assert_eq!(w.campaign.rivals[0].next().map(|s| s.text.as_str()), Some("A fire at the mill"));
    }
}
