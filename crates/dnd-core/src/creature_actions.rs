//! What a creature can do besides its attacks: breath weapons, frightful
//! presences, legendary actions. Each is read from its own text (the save,
//! the area, the damage, the conditions) and resolved the way a spell is, so
//! players roll their own saves. Uses are counted by the action's name:
//! "(Recharge 5-6)" is rolled for at the start of the creature's turn, "(3/Day)"
//! and "(Recharges after a Short or Long Rest)" wait for a rest. What the text
//! says beyond that stays with the DM: the text is always shown beside it.

use crate::class_options::DAMAGE_TYPES;
use crate::feature_effects::ABILITIES;
use crate::library::Library;
use crate::model::{Area, CombatantKind, Creature, Feature, ModOp, Modifier, Spell, SpellOn};
use crate::play::{ActionResult, RollMode};
use crate::range::Reach;
use crate::spellfx::Aim;
use crate::World;

/// How the spell an action is resolved as is named: `act:a:4:` (the fifth
/// action), `act:a:4:1` (its second choice). Nothing of the creature is in it.
pub const PREFIX: &str = "act:";
/// Legendary actions spent, among a combatant's uses.
pub const LEGENDARY: &str = "Legendary actions";

/// How often an action can be used, from its name.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Limit {
    #[default]
    None,
    /// Back on this or more on a d6, rolled at the start of its turn.
    Recharge(u32),
    PerDay(u32),
    /// Back after a short or a long rest.
    Rest,
}

impl Limit {
    pub fn uses(&self) -> Option<u32> {
        match self {
            Limit::None => None,
            Limit::PerDay(n) => Some(*n),
            _ => Some(1),
        }
    }
}

/// "Fire Breath (Recharge 5-6)" comes back on a 5; "Roar (3/Day)".
pub fn limit_of(name: &str) -> Limit {
    for part in name.split('(').skip(1) {
        let p = part.split(')').next().unwrap_or("").to_lowercase();
        if let Some(rest) = p.strip_prefix("recharge ") {
            if let Some(n) = number(rest) {
                return Limit::Recharge(n.clamp(2, 6));
            }
        }
        if p.starts_with("recharges after") {
            return Limit::Rest;
        }
        if let Some((n, _)) = p.split_once("/day") {
            return Limit::PerDay(n.trim().parse().unwrap_or(1));
        }
    }
    Limit::None
}

/// "Wing Attack (Costs 2 Actions)": 2.
pub fn cost_of(name: &str) -> u32 {
    name.to_lowercase().split("(costs ").nth(1).and_then(number).unwrap_or(1).max(1)
}

/// How many legendary actions it has a round: "can take 3 legendary actions".
pub fn legendary_of(c: &Creature) -> u32 {
    if c.legendary_actions.is_empty() {
        return 0;
    }
    // (or an entry of its own says so)
    let intro = c.legendary_actions.iter().find(|f| f.name.eq_ignore_ascii_case("Legendary Actions")).map_or("", |f| f.description.as_str());
    let t = format!("{} {intro}", c.legendary_text).to_lowercase();
    t.split("can take ").nth(1).and_then(number).unwrap_or(3)
}

/// "Fire Breath (Recharge 5-6)": "Fire Breath".
pub fn plain(name: &str) -> &str {
    name.split(" (").next().unwrap_or(name).trim()
}

pub(crate) fn number(s: &str) -> Option<u32> {
    let s = s.trim_start();
    let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    s[..end].parse().ok()
}

/// What reading an action's text gave beyond what a spell has.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Act {
    pub dc: i32,
    /// An attack roll comes first (a spat poison, a thrown web).
    pub to_hit: Option<i32>,
    /// More damage, of other types, with the first.
    pub also: Vec<(String, String)>,
    /// Damage a made save still brings, when it isn't half (dice, type).
    pub made: Option<(String, String)>,
    /// A failed save: hit points to 0.
    pub drops: bool,
    /// Pushed this many feet away.
    pub push: u32,
    /// Knocked prone: not held there by the rest of it.
    pub prone: bool,
    /// The text calls it magic (Magic Resistance helps).
    pub magic: bool,
    /// Until the end of the target's next turn, not a time or the actor's.
    pub their_turn: bool,
    /// Until the end of the actor's next turn.
    pub my_turn: bool,
    /// Any damage ends it.
    pub ends_on_damage: bool,
    /// A second save at the end of its next turn, and what failing that
    /// brings instead ("the restrained target... is petrified").
    pub worse: String,
    /// Whoever saves, or shakes it off, is immune to this one's from then on.
    pub immunity: bool,
    /// How many it can be used on; 0 for any number.
    pub most: usize,
    /// "Each creature of its choice": not its friends, to start with.
    pub choice: bool,
    /// Only these kinds of creatures, or none of those.
    pub only: Vec<String>,
    pub not: Vec<String>,
    /// It is used on itself.
    pub own: bool,
    /// Pushed this many feet on a made save.
    pub push_made: u32,
    /// Its time is counted on the lair's turn (initiative 20).
    pub clock: bool,
    /// It lasts until it is used again, or its creature dies.
    pub again: bool,
    /// What its area does later comes without a save.
    pub sure_later: bool,
    /// It calls creatures: how, in words.
    pub calls: String,
    /// Its area lies where its creature is: nothing to aim.
    pub here: bool,
    /// What it leaves on them beyond conditions (see [`crate::lingering`]).
    pub leaves: Vec<String>,
    /// Not on creatures: `slot` (a spell slot back), `initiative` (rolled
    /// again) or `years` (time moves).
    pub special: String,
    /// On every creature here it can affect, none to pick.
    pub everyone: bool,
    /// On itself as well as on whoever is picked.
    pub with_self: bool,
    /// Only on creatures in the water.
    pub water: bool,
    /// Its area lies along the walls: so far from its creature (0: all of
    /// them), and so far from them.
    pub walls: Option<(u32, u32)>,
    /// The DC to get free from its lair's next turn on.
    pub hardens: i32,
    /// Years older or younger on a failed save (dice).
    pub years: String,
    /// Only on one it is grappling (a chuul's Tentacles).
    pub held: bool,
}

/// Where an action is in the stat block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
    Actions,
    Bonus,
    Reactions,
    Legendary,
    Lair,
}

impl List {
    const ALL: [(List, &'static str); 4] = [(List::Actions, "a"), (List::Bonus, "b"), (List::Reactions, "r"), (List::Legendary, "l")];

    fn of(self, c: &Creature) -> &[Feature] {
        match self {
            List::Actions => &c.actions,
            List::Bonus => &c.bonus_actions,
            List::Reactions => &c.reactions,
            List::Legendary => &c.legendary_actions,
            List::Lair => c.lair.as_ref().map_or(&[], |l| &l.actions),
        }
    }
}

/// One way to do an action.
#[derive(Debug, Clone, PartialEq)]
pub enum Way {
    /// Resolved by the app: the id of its spell, and its name.
    Act(String, String),
    /// One of its attacks, by its place among the actions.
    Attack(usize, String),
    /// A Wisdom (Perception) check.
    Perception,
}

/// An action besides plain attacks, for the fight card.
#[derive(Debug, Clone, PartialEq)]
pub struct Deed {
    /// `act:l:1:`
    pub id: String,
    pub name: String,
    pub text: String,
    pub list: List,
    pub limit: Limit,
    /// Legendary actions it costs (0 for others).
    pub cost: u32,
    /// None: the app only counts it.
    pub ways: Vec<Way>,
    /// So many of its choices are picked at random (eye rays); 0 for none.
    pub random: usize,
}

/// Everything a creature can do besides plain attacks and Multiattack.
/// Actions the app can't resolve are left out unless their uses count.
pub fn deeds(c: &Creature, lib: &Library) -> Vec<Deed> {
    let mut out = Vec::new();
    for (list, key) in List::ALL {
        for (i, f) in list.of(c).iter().enumerate() {
            let name = plain(&f.name);
            if ["Multiattack", "Spellcasting", "Legendary Actions"].iter().any(|n| name.eq_ignore_ascii_case(n)) || (list != List::Legendary && f.attack.is_some()) {
                continue;
            }
            let id = format!("{PREFIX}{key}:{i}:");
            let choices = choices(&f.description);
            let mut ways: Vec<Way> = Vec::new();
            if choices.is_empty() {
                if read(name, "", &f.description, c).is_some() {
                    ways.push(Way::Act(id.clone(), name.to_string()));
                }
            } else {
                for (n, (what, text)) in choices.iter().enumerate() {
                    if read(what, lead(&f.description), text, c).is_some() {
                        ways.push(Way::Act(format!("{id}{n}"), what.clone()));
                    }
                }
            }
            if ways.is_empty() && list == List::Legendary {
                ways = links(c, &f.description);
            }
            if ways.is_empty() {
                let calls = crate::creature_summons::read(c, &f.description, lib);
                ways.extend(calls.iter().enumerate().map(|(n, s)| Way::Act(format!("{id}s{n}"), s.label(lib))));
            }
            // its Swallow (the bite it is made with), its Fling
            if ways.is_empty() && list == List::Actions {
                ways.extend(crate::swallow::way_of(c, i, f));
            }
            let limit = limit_of(&f.name);
            if ways.is_empty() && limit == Limit::None && list != List::Legendary {
                continue;
            }
            out.push(Deed {
                random: if choices.is_empty() { 0 } else { at_random(lead(&f.description)) },
                id,
                name: f.name.clone(),
                text: f.description.clone(),
                list,
                limit,
                cost: if list == List::Legendary { cost_of(&f.name) } else { 0 },
                ways,
            });
        }
    }
    out
}

/// The effects of its lair.
pub fn lair_deeds(c: &Creature, lib: &Library) -> Vec<Deed> {
    let Some(l) = &c.lair else { return Vec::new() };
    let one = |(i, f): (usize, &Feature)| {
        let id = format!("{}{}:{i}:", crate::creature_lairs::PREFIX, c.id);
        let rays = one_at_random(c, &f.description);
        let random = usize::from(!rays.is_empty());
        let again = tidy(&f.description).contains("must reroll initiative");
        let ways = if again {
            let one = plain(&c.name).to_lowercase();
            vec![Way::Act(id.clone(), "Everyone".into()), Way::Act(format!("{id}stay"), format!("All but the {one}"))]
        } else if random > 0 { rays } else { read_lair(&f.name, &f.description, c, lib).map(|_| Way::Act(id.clone(), f.name.clone())).into_iter().collect() };
        Deed { id, name: f.name.clone(), text: f.description.clone(), list: List::Lair, limit: Limit::None, cost: 0, ways, random }
    };
    l.actions.iter().enumerate().map(one).collect()
}

/// "One random ember ray of the orb": the choices of its Ember Rays.
fn one_at_random(c: &Creature, text: &str) -> Vec<Way> {
    let t = tidy(text);
    let Some(what) = t.split_once("one random ").and_then(|(_, r)| r.split_once(" of ")).map(|x| x.0) else { return Vec::new() };
    let Some((i, f)) = c.actions.iter().enumerate().find(|(_, f)| plain(&f.name).to_lowercase().trim_end_matches('s') == what.trim_end_matches('s')) else { return Vec::new() };
    let list = choices(&f.description).into_iter().enumerate();
    list.filter(|(_, (name, text))| read(name, lead(&f.description), text, c).is_some()).map(|(n, (name, _))| Way::Act(format!("{PREFIX}a:{i}:{n}"), name)).collect()
}

/// "shoots three of the following rays at random": 3.
fn at_random(lead: &str) -> usize {
    let t = tidy(lead);
    if !t.contains("random") {
        return 0;
    }
    ["one", "two", "three", "four", "five"].iter().position(|w| t.contains(&format!("{w} of the following"))).map_or(1, |i| i + 1)
}

/// A legendary action that is another of its actions: "makes one tail
/// attack", "uses its Paralyzing Touch".
fn links(c: &Creature, text: &str) -> Vec<Way> {
    let t = tidy(text);
    let mut out = Vec::new();
    if t.contains("(perception) check") {
        return vec![Way::Perception];
    }
    let hits = ["attack", "strike"].iter().any(|w| t.contains(w)) && (t.contains(" makes ") || t.contains(" make "));
    let any = hits && t.contains("makes one attack") && !t.contains("attack with");
    let named = |name: &str| {
        let n = plain(name).to_lowercase();
        t.contains(&n) || n.strip_suffix('s').is_some_and(|n| t.contains(n))
    };
    for (i, f) in c.actions.iter().enumerate() {
        if f.attack.is_some() {
            if any || ((hits || t.contains(" uses ")) && named(&f.name)) {
                out.push(Way::Attack(i, plain(&f.name).to_string()));
            }
        } else if t.contains(" uses ") && named(&f.name) {
            if let Some(way) = crate::swallow::way_of(c, i, f) {
                out.push(way);
                continue;
            }
            let id = format!("{PREFIX}a:{i}:");
            let choices = choices(&f.description);
            if choices.is_empty() && read(plain(&f.name), "", &f.description, c).is_some() {
                out.push(Way::Act(id.clone(), plain(&f.name).to_string()));
            }
            for (n, (what, text)) in choices.iter().enumerate() {
                if read(what, lead(&f.description), text, c).is_some() {
                    out.push(Way::Act(format!("{id}{n}"), what.clone()));
                }
            }
        }
    }
    out
}

/// What comes before an action's choices.
fn lead(text: &str) -> &str {
    text.trim().lines().next().unwrap_or("")
}

/// The choices of an action that has several, a line each: "Fire Breath.
/// The dragon...", "1. Charm Ray. The targeted creature...". Later lines
/// without a name of their own go on with the one before.
pub fn choices(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in text.trim().lines().skip(1).map(str::trim).filter(|l| !l.is_empty()) {
        let body = line.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ' ');
        let head = body.split(". ").next().unwrap_or("");
        let words: Vec<&str> = head.split_whitespace().collect();
        let small = ["of", "the", "and", "or", "in", "to", "a"];
        let name = (1..=5).contains(&words.len()) && body.len() > head.len() + 2 && words.iter().all(|w| small.contains(w) || w.starts_with(char::is_uppercase));
        if name {
            out.push((head.to_string(), body[head.len() + 2..].to_string()));
        } else if let Some(last) = out.last_mut() {
            last.1.push(' ');
            last.1.push_str(body);
        }
    }
    if out.len() < 2 {
        out.clear();
    }
    out
}

/// Lower case, one line, "ft." written out.
pub(crate) fn tidy(text: &str) -> String {
    let t = text.to_lowercase().replace(['\u{2019}', '\u{2018}'], "'").replace(['\u{2013}', '\u{2212}'], "-");
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    t.replace("ft.", "feet").replace("- foot", "-foot").replace(" -foot", "-foot")
}

/// "a DC 18 Wisdom saving throw": the ability, the DC, and where it ends.
pub(crate) fn save_in(s: &str) -> Option<(&'static str, i32, usize)> {
    for (i, _) in s.match_indices("dc ") {
        let Some(dc) = number(&s[i + 3..]) else { continue };
        let rest = s[i + 3..].trim_start_matches(|c: char| c.is_ascii_digit()).trim_start();
        for (key, name) in ABILITIES {
            if let Some(after) = rest.strip_prefix(name).and_then(|r| r.strip_prefix(" saving throw")) {
                return Some((key, dc as i32, s.len() - after.len()));
            }
        }
    }
    None
}

/// Whether a sentence with a save is about what comes later, or about the
/// creature itself, rather than the action's own save.
fn not_the_save(s: &str, me: &[String]) -> bool {
    let s = &s[..save_in(s).map_or(s.len(), |x| x.2)];
    let later = ["at the start of each of", "starts its turn", "ends its turn", "is thrown at another", "regurgitate", "enters the", "that enters", "otherwise,"];
    let asked = [" must ", "fails a dc", "fail a dc", "then makes", "to make a dc", "each creature makes a dc"];
    later.iter().any(|w| s.contains(w)) || !asked.iter().any(|w| s.contains(w)) || me.iter().any(|n| s.match_indices(&format!("the {n} must ")).any(|(i, _)| ![" of ", " centered on ", " grappled by "].iter().any(|w| s[..i].ends_with(w))))
}

/// The dice in brackets with their damage type: "54 (12d8) acid damage".
pub(crate) fn damage_in(s: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (i, _) in s.match_indices('(') {
        let Some(end) = s[i..].find(')') else { continue };
        let dice = &s[i + 1..i + end];
        let is_dice = dice.starts_with(|c: char| c.is_ascii_digit()) && dice.contains('d') && dice.chars().all(|c| c.is_ascii_digit() || "d+- ".contains(c));
        let mut after = s[i + end + 1..].split_whitespace();
        if let (true, Some(kind), Some(word)) = (is_dice, after.next(), after.next()) {
            if DAMAGE_TYPES.contains(&kind) && word.trim_end_matches(|c: char| !c.is_alphabetic()) == "damage" {
                out.push((dice.to_string(), kind.to_string()));
            }
        }
    }
    out
}

const CONDITIONS: [&str; 13] = ["blinded", "charmed", "deafened", "frightened", "grappled", "incapacitated", "paralyzed", "petrified", "poisoned", "prone", "restrained", "stunned", "unconscious"];

pub(crate) fn conditions_in(s: &str, out: &mut Vec<String>) {
    for w in s.split(|c: char| !c.is_alphabetic()) {
        if CONDITIONS.contains(&w) && !out.iter().any(|o| o == w) {
            out.push(w.to_string());
        }
    }
}

/// The number of feet after `what`: "within 120 feet".
fn feet_after(s: &str, what: &str) -> Option<u32> {
    s.match_indices(what).find_map(|(i, _)| {
        let rest = &s[i + what.len()..];
        let n = number(rest)?;
        rest.trim_start().trim_start_matches(|c: char| c.is_ascii_digit()).trim_start().starts_with("feet").then_some(n)
    })
}

/// The number before `what`: "60-foot cone".
fn feet_before(s: &str, what: &str) -> Option<u32> {
    s.match_indices(what).find_map(|(i, _)| {
        let head = &s[..i];
        let at = head.rfind(|c: char| !c.is_ascii_digit()).map_or(0, |j| j + 1);
        head[at..].parse().ok()
    })
}

fn area_in(t: &str) -> Option<Area> {
    let area = |shape: &str, size: u32, width: Option<u32>| Some(Area { shape: shape.into(), size, width });
    if let Some(n) = feet_before(t, "-foot cone") {
        return area("cone", n, None);
    }
    if let Some(n) = feet_before(t, "-foot line").or_else(|| t.split(" line ").nth(1).and_then(|r| feet_after(r, "that is ").filter(|_| r.contains("feet long")))) {
        return area("line", n, feet_wide(t));
    }
    if let Some(n) = feet_before(t, "-foot-radius").or_else(|| feet_before(t, "-foot radius")) {
        return area("sphere", n, None);
    }
    None
}

fn feet_wide(t: &str) -> Option<u32> {
    let i = t.find(" feet wide")?;
    t[..i].rsplit(' ').next()?.parse().ok()
}

/// An action as a spell, with what a spell doesn't have beside it. `lead`
/// is what an action with choices says above them. None when the text has
/// nothing to resolve: no save, no attack roll, no healing.
pub fn read(name: &str, lead: &str, text: &str, c: &Creature) -> Option<Spell> {
    read_as(name, lead, text, &tidy(text), c, false)
}

/// What a hit does beyond its damage: the words after the attack's own
/// damage ("7 (1d8 + 3) piercing damage, and the target must make ..."),
/// when they ask for anything. None for a plain hit.
pub fn rider_text(hit: &str) -> Option<String> {
    let hit = hit.trim();
    // the damage clause ends at ", and the target", ". The target", ". If the target"
    let low = hit.to_lowercase();
    let cut = [", and the target", ", and it must", ", and the creature", ". "].iter().filter_map(|m| low.find(m).map(|i| (i, m.len()))).min()?;
    let rest = hit[cut.0 + cut.1..].trim();
    let rest = if low[cut.0..].starts_with(", and the target") { format!("The target {rest}") } else if low[cut.0..].starts_with(", and the creature") { format!("The creature {rest}") } else if low[cut.0..].starts_with(", and it") { format!("The target {rest}") } else { rest.to_string() };
    let l = rest.to_lowercase();
    ["saving throw", "grappled", "swallowed", "knocked prone", "hit point maximum"].iter().any(|w| l.contains(w)).then_some(rest)
}

/// A cloud of its own making: ink, gas, darkness that spreads from it.
fn own_cloud(name: &str, text: &str, t: &str, c: &Creature) -> Option<Spell> {
    if !["extends out from", "extends all around", "expels a"].iter().any(|w| t.contains(w)) {
        return None;
    }
    let i = t.find("-foot radius").or_else(|| t.find("-foot-radius"))?;
    let size = t[..i].rsplit(' ').next().and_then(number)?;
    let bare = Spell { name: name.into(), level: 1, casting_time: "1 action".into(), range: "5 feet".into(), description: text.into(), ..Default::default() };
    if crate::sight::murk_of(&bare) == 0 {
        return None;
    }
    // what it does to who is in it: the sentence with the save
    let does = text.split_inclusive(". ").find(|s| save_in(&tidy(s)).is_some()).and_then(|s| read_as(name, "", s, &tidy(s), c, true));
    let mut sp = does.unwrap_or(bare);
    let mut a = sp.act.take().map(|a| *a).unwrap_or_default();
    (a.here, a.magic) = (true, t.contains("magic"));
    a.my_turn |= t.contains("at the end of the ") && t.contains("next turn");
    sp.duration = match t.split_once("concentration, up to ").or_else(|| t.split_once("lasts for ")).and_then(|(_, r)| time_in(&format!("for {r}"))).or_else(|| t.split(". ").filter(|s| s.contains("obscured")).find_map(time_in)) {
        Some(d) => d,
        None => "1 round".into(),
    };
    sp.concentration = t.contains("concentration");
    sp.range = if t.contains("moves with it") { "Self" } else { "5 feet" }.into();
    sp.area = Some(Area { shape: "sphere".into(), size, width: None });
    sp.stays = Some(true);
    sp.description = if t.contains("around corners") { text.into() } else { format!("{text} It spreads around corners.") };
    sp.act = Some(Box::new(a));
    Some(sp)
}

pub(crate) fn read_as(name: &str, lead: &str, text: &str, t: &str, c: &Creature, home: bool) -> Option<Spell> {
    if let Some(sp) = own_cloud(name, text, t, c).filter(|_| !home) {
        return Some(sp);
    }
    let all = format!("{} {t}", tidy(lead));
    let full = c.name.to_lowercase();
    let mut me = vec![full.clone()];
    me.extend(full.split_whitespace().last().map(str::to_string));
    let sentences: Vec<&str> = t.split_inclusive(". ").map(str::trim).collect();
    let mut act = Act { magic: all.contains("magic"), ..Default::default() };
    let mut sp = Spell { name: name.to_string(), level: 1, casting_time: "1 action".into(), range: "Special".into(), duration: "Instantaneous".into(), description: text.to_string(), stays: Some(false), ..Default::default() };

    // an attack roll that isn't among its attacks
    if let Some((_, rest)) = t.split_once(" attack: +") {
        act.to_hit = number(rest).map(|n| n as i32);
        // "reach 5 feet", "range 15/30 feet", or both
        let far: Vec<String> = [("reach ", "reach"), ("range ", "range")]
            .iter()
            .filter_map(|(w, k)| rest.split_once(w).map(|(_, r)| r).and_then(|r| r.split(" feet").next()).filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit() || c == '/')).map(|n| format!("{k} {n} feet")))
            .collect();
        if !far.is_empty() {
            sp.range = far.join(" or ");
        }
    }
    let hit = t.split_once("hit: ").map(|h| h.1);

    let at = sentences.iter().position(|s| save_in(s).is_some() && !not_the_save(s, &me));
    // what a failed save (or the hit) brings
    let mut fails = String::new();
    let after;
    if let Some(k) = at {
        let (ability, dc, end) = save_in(sentences[k])?;
        sp.save = ability.to_string();
        act.dc = dc;
        act.held = sentences[k].contains("creature grappled by the");
        fails.push_str(&sentences[k][end..]);
        after = k + 1;
    } else if act.to_hit.is_some() {
        let hit = hit?;
        fails.push_str(hit.split(". ").next().unwrap_or(""));
        after = sentences.iter().position(|s| s.contains("hit: ")).map_or(sentences.len(), |i| i + 1);
        sp.attack = true;
    } else {
        // nobody there regains hit points for a while: no save
        if let (true, Some(n)) = (t.contains("can't regain hit points until the end of the ") && t.contains("next turn"), feet_after(t, "within ")) {
            act.leaves.push(crate::lingering::NO_HEALING.into());
            act.my_turn = true;
            sp.range = "Self".into();
            sp.duration = "1 round".into();
            sp.area = Some(Area { shape: "sphere".into(), size: n, width: None });
            // (it goes round corners)
            sp.description = format!("{text} It spreads around corners.");
            sp.act = Some(Box::new(act));
            return Some(sp);
        }
        // healing, given or its own
        let (head, dice) = t.split_once(" hit points").and_then(|(h, _)| h.rsplit_once('(').map(|(a, d)| (a, d.trim_end_matches(')'))))?;
        if !head.contains("regains ") || !dice.contains('d') {
            return None;
        }
        sp.heal = dice.to_string();
        act.own = !t.contains("touches") && !t.contains("target");
        sp.range = if act.own { "Self".into() } else { "Touch".into() };
        act.most = 1;
        sp.act = Some(Box::new(act));
        return Some(sp);
    }
    let mut more = Vec::new(); // conditions said later on
    for (i, s) in sentences.iter().enumerate().skip(after) {
        if s.contains("must repeat the saving throw") {
            // begins to turn to stone: a failed second save finishes it
            let mut worse = Vec::new();
            for s in sentences[i..].iter().filter(|s| s.starts_with("on a fail")) {
                conditions_in(s, &mut worse);
            }
            act.worse = worse.join(", ");
            break;
        }
        if (home && s.starts_with("a creature that fails")) || ["on a fail", "also on a fail", "a creature takes", "the creature takes", "if it is large or smaller", "these effects last", "this effect lasts"].iter().any(|w| s.starts_with(w)) {
            fails.push(' ');
            fails.push_str(s);
        } else if s.starts_with("on a success") {
            act.made = damage_in(s).first().cloned();
            act.push_made = if home { feet_after(s, "pushed ").unwrap_or(0) } else { 0 };
        } else if s.starts_with("until this ") || s.starts_with("while ") || (home && s.starts_with("the buried target")) || CONDITIONS.iter().any(|k| ["the", "a"].iter().any(|a| s.starts_with(&format!("{a} {k} ")))) {
            // "the charmed target is stunned", "until this grapple ends, the target is restrained"
            if let Some((_, rest)) = s.split_once(" is ") {
                conditions_in(rest.split(" while ").next().unwrap_or(rest).split(" can repeat").next().unwrap_or(rest), &mut more);
            }
        }
    }
    // ---- damage
    let mut dice = damage_in(&fails);
    if sp.attack {
        dice.truncate(1); // "or 6 (1d8 + 2) with two hands"
    }
    if !dice.is_empty() {
        let (d, kind) = dice.remove(0);
        (sp.damage, sp.damage_type) = (d, kind);
        act.also = dice;
    }
    sp.save_half = !sp.save.is_empty() && act.made.is_none() && !sp.damage.is_empty() && ["half as much damage", "half the ", "only half"].iter().any(|w| t.contains(w));
    // ---- conditions, and how long
    let mut brings = Vec::new();
    conditions_in(&fails, &mut brings);
    if !brings.is_empty() {
        brings.extend(more.into_iter().filter(|m| !brings.contains(m)).collect::<Vec<_>>());
    }
    act.prone = brings.iter().any(|b| b == "prone");
    brings.retain(|b| b != "prone");
    sp.condition = brings.join(", ");
    if t.contains("can't regain hit points") {
        act.leaves.push(crate::lingering::NO_HEALING.into());
    }
    act.drops = ["drop to 0 hit points", "drops to 0 hit points"].iter().any(|w| fails.contains(w));
    act.push = ["pushed up to ", "pushed ", "flung up to ", "flung up ", "flung "].iter().find_map(|w| feet_after(&fails, w)).unwrap_or(0);
    let modifier = |target: &str, op: ModOp, value: &str| Modifier { target: target.into(), op, value: value.into(), ..Default::default() };
    if fails.contains("speed is halved") {
        sp.modifiers.push(modifier("speed", ModOp::Mul, "0.5"));
    }
    if fails.contains("disadvantage on strength-based") {
        sp.modifiers.extend(["save.str", "check.str"].map(|k| modifier(k, ModOp::Disadvantage, "")));
    }
    let cursed = |s: &str| s.contains("disadvantage on attack rolls and saving throws");
    if cursed(&fails) || (fails.contains("cursed") && cursed(t)) {
        sp.modifiers.extend(["attack.all", "save.all"].map(|k| modifier(k, ModOp::Disadvantage, "")));
    }
    if let Some(i) = fails.find(" next turn") {
        let whose = fails[..i].rsplit("end of ").next().unwrap_or("");
        let theirs = ["its", "the creature's", "the target's", "their"].contains(&whose) ;
        (act.their_turn, act.my_turn) = (theirs, !theirs);
        sp.duration = "1 round".into();
    } else if fails.contains("until the end of its turn") {
        act.their_turn = true;
    } else if let Some(time) = time_in(&fails) {
        sp.duration = time;
    }
    // (a save the "frightened target" repeats is no help against the rest)
    let on_it = |s: &str| CONDITIONS.iter().find(|k| s.starts_with(&format!("the {k} "))).is_none_or(|k| sp.condition.contains(k));
    sp.repeat_save = !act.worse.is_empty() || sentences.iter().any(|s| on_it(s) && ["its", "their"].iter().any(|w| s.contains(&format!("repeat the saving throw at the end of each of {w} turns"))));
    act.ends_on_damage = t.contains("if the creature takes damage") || t.contains("if the target takes damage");
    act.immunity = t.contains("is immune to") && (t.contains("saving throw is successful") || t.contains("successfully saves") || t.contains("succeeds on the saving throw"));
    // ---- where, and at whom
    let whole = format!("{} {t}", tidy(lead));
    let upto = sentences[..=at.unwrap_or(sentences.len().saturating_sub(1)).min(sentences.len().saturating_sub(1))].join(" ");
    let all = format!("{} {upto}", tidy(lead)).replace("each of its turns", "").replace("each of their turns", "").replace("each of the ", "").replace("each of which", "");
    let several = ["two", "three", "four"].iter().position(|w| all.contains(&format!("up to {w} creatures")) || all.contains(&format!("{w} bolts"))).map(|i| i + 2);
    // (or a pool, a line between two walls: whoever the DM says is by it)
    let wall = (all.contains(" wall ") && all.contains("forms ")) || (home && ["line between", "such a pool", "any number of"].iter().any(|w| all.contains(w)));
    let each = several.is_none() && ["each creature", "each non-", "each of ", "all other creatures", "every ", "each target", "any creature"].iter().any(|w| all.contains(w)) || (home && ["all creatures", "any number of"].iter().any(|w| all.contains(w)));
    let area = area_in(&all).filter(|_| !wall);
    let point = ["at a point", "on a point", "that point"].iter().any(|w| all.contains(w)) || (home && all.contains(" a point "));
    if let Some(a) = area {
        let near = point.then(|| feet_after(&all, "within ")).flatten();
        sp.range = near.map_or("Self".into(), |n| format!("{n} feet"));
        sp.area = Some(a);
    } else if let (true, true, Some(n)) = (each && !wall, act.to_hit.is_none(), feet_after(&all, "within ")) {
        if point {
            // "at a point within 500 feet. Each creature within 10 feet of that point"
            sp.range = format!("{n} feet");
            let near = all.find("each ").and_then(|i| feet_after(&all[i..], "within "));
            sp.area = near.map(|size| Area { shape: "sphere".into(), size, width: None });
        } else if all.contains("one or more creatures") {
            sp.range = format!("{n} feet");
        } else {
            sp.range = "Self".into();
            sp.area = Some(Area { shape: "sphere".into(), size: n, width: None });
        }
    } else if act.to_hit.is_none() {
        sp.range = match feet_after(&all, "within ") {
            Some(n) if n <= 5 => "Touch".into(),
            Some(n) => format!("{n} feet"),
            None if all.contains(" touches ") => "Touch".into(),
            None => "Special".into(),
        };
    }
    act.most = if sp.area.is_some() || each || all.contains("one or more") {
        0
    } else {
        several.unwrap_or(1)
    };
    act.choice = all.contains("'s choice") || all.contains("of its choice");
    for (words, kinds, only) in [
        ("non-undead", &["undead"][..], false),
        ("no effect on constructs and undead", &["undead", "construct"], false),
        ("isn't an aberration", &["aberration"], false),
        ("isn't a demon", &["demon"], false),
        ("one humanoid or beast", &["humanoid", "beast"], true),
        ("every humanoid and giant", &["humanoid", "giant"], true),
    ] {
        if whole.contains(words) {
            let list = if only { &mut act.only } else { &mut act.not };
            list.extend(kinds.iter().map(|k| k.to_string()));
        }
    }
    if act.only.is_empty() && all.contains("one humanoid ") {
        act.only.push("humanoid".into());
    }
    sp.act = Some(Box::new(act));
    Some(sp)
}

/// What a lair's effect does: read as any other action, and what lasts
/// "until initiative count 20", or until it is used again. None when there
/// is nothing the app can do.
pub fn read_lair(name: &str, text: &str, c: &Creature, lib: &Library) -> Option<Spell> {
    let t = tidy(text);
    if let Some(sp) = strange_lair(name, text, &t, c, lib) {
        return Some(sp);
    }
    // a save asked later, or only of some: the DM's
    if ["whenever ", "if it tries", "maintaining concentration"].iter().any(|w| t.contains(w)) {
        return None;
    }
    let count = ["until initiative count 20", "until the next initiative count 20"].iter().any(|w| t.contains(w));
    let again = t.contains("uses this lair action again");
    let within = feet_after(&t, "within ").map(|n| format!("{n} feet"));
    let like = ["as though it had cast the ", "as if it had cast the ", "identical to the "].iter().find_map(|w| t.split_once(w)).and_then(|(_, r)| r.split_once(" spell")).and_then(|(n, _)| lib.spells.get(&crate::model::Character::slug(n)));
    let mut sp = if let Some(s) = like {
        Spell { name: name.into(), level: 1, concentration: false, upcast: String::new(), animation: crate::spellfx::look_of(s).into(), range: within.unwrap_or_else(|| s.range.clone()), act: Some(Default::default()), ..s.clone() }
    } else {
        // "each creature that starts its turn in the cloud must", "one ranged attack roll (+7 to hit)"
        let now = t.replace("that starts its turn in the", "in the").replace("attack roll (+", "attack: +").replace("on a hit, ", "hit: ");
        let mut sp = read_as(name, "", text, &now, c, true).unwrap_or_else(|| Spell { name: name.into(), level: 1, casting_time: "1 action".into(), range: "Special".into(), duration: "Instantaneous".into(), description: text.into(), act: Some(Default::default()), ..Default::default() });
        let before = |s: &str, what: &str| s.split_once(what).and_then(|(h, _)| h.rsplit(' ').next()).and_then(|n| n.parse::<u32>().ok());
        let near = within.unwrap_or_else(|| sp.range.clone());
        let square = ["-foot-square area", "-foot square area", "-foot cube"].iter().find_map(|w| feet_before(&t, w));
        let ball = area_in(&t).filter(|a| a.shape == "sphere" && t.contains(" a point "));
        if let Some(n) = square {
            (sp.area, sp.range) = (Some(Area { shape: "cube".into(), size: n, width: None }), near);
        } else if let Some(n) = before(&t, " feet long").filter(|_| t.contains(" wall ")) {
            let thick = [" feet thick", " foot thick"].iter().find_map(|w| before(&t, w)).unwrap_or(5);
            (sp.area, sp.range) = (Some(Area { shape: "line".into(), size: n, width: Some(thick) }), near);
        } else if let (Some(a), None) = (ball, &sp.area) {
            (sp.area, sp.range) = (Some(a), near);
        } else if sp.attack || t.contains("line between") {
            sp.range = near;
        } else if t.contains("such a pool") {
            // so far to the pool, and so far from it
            let far: u32 = t.match_indices("within ").filter_map(|(i, w)| number(&t[i + w.len()..])).take(2).sum();
            sp.range = format!("{far} feet");
        }
        if t.contains("it has advantage on attack rolls") {
            sp.range = "Self".into();
            let good = |k: &str| Modifier { target: k.into(), op: ModOp::Advantage, ..Default::default() };
            let kinds = [("attack.all", "attack rolls"), ("check.all", "ability checks"), ("save.all", "saving throws")];
            sp.modifiers = kinds.iter().filter(|(_, w)| t.contains(w)).map(|(k, _)| good(k)).collect();
            sp.act.as_mut()?.own = true;
        }
        sp
    };
    let a = sp.act.as_mut()?;
    (a.clock, a.again) = (count, again);
    a.sure_later = t.contains("ends its turn in the") && !t.contains("ends its turn in the cloud must");
    // who is swept off to a plane of its own, and mud that sets
    if t.contains(" be banished to ") {
        a.leaves.push(crate::lingering::AWAY.into());
        a.magic = true;
    }
    a.clock |= t.contains("ends on initiative count 20 on the next round");
    let count = a.clock;
    a.hardens = if t.contains("on initiative count 20 on the next round, the mud hardens") { crate::lingering::after(&t, "increases to ").unwrap_or(0) } else { 0 };
    a.water = t.contains("in such water");
    if let Some(d) = t.split_once(" years older or younger").and_then(|(h, _)| h.rsplit(' ').next()).filter(|d| d.contains('d')) {
        a.years = d.into();
    }
    if t.contains("feet out of ") {
        // to whichever side: the DM moves them
        a.push = 0;
    }
    if count {
        sp.duration = if t.contains("round after next") { "2 rounds" } else { "1 round" }.into();
    } else if again {
        sp.duration = "Until it is used again".into();
    }
    sp.stays = Some(sp.area.is_some() && (count || again || t.contains("turns into")) && sp.range != "Self");
    // players see what it looks like, not what it is
    sp.hidden = true;
    let does = !sp.save.is_empty() || sp.attack || !sp.modifiers.is_empty() || sp.stays == Some(true);
    does.then_some(sp)
}

/// A lair's effect that isn't like any action: slots that come back, a cord
/// between two creatures, walls that grasp, time and planes that shift.
fn strange_lair(name: &str, text: &str, t: &str, c: &Creature, lib: &Library) -> Option<Spell> {
    use crate::lingering::*;
    let mut a = Act { magic: true, clock: t.contains("until initiative count 20"), ..Default::default() };
    let mut sp = Spell { name: name.into(), level: 1, casting_time: "1 action".into(), range: "1000 feet".into(), duration: "Instantaneous".into(), description: text.into(), stays: Some(false), hidden: true, ..Default::default() };
    let within = feet_after(t, "within ");
    let near = within.map_or(sp.range.clone(), |n| format!("{n} feet"));
    if let Some(s) = t.split_once(" casts ").filter(|_| t.contains("any number of creatures")).and_then(|(_, r)| r.split(['(', ',']).next()).and_then(|n| n.split(" on ").next()).and_then(|n| lib.spells.get(&crate::model::Character::slug(n.trim()))) {
        // a spell it casts on several at once, with its own save DC
        a.dc = crate::spellfx::creature_magic(c, lib).dc;
        a.immunity = t.contains("is immune to");
        a.leaves = rules_of(s);
        if s.description.contains("no effect on undead or constructs") {
            a.not = vec!["undead".into(), "construct".into()];
        }
        return Some(Spell { name: name.into(), range: near, stays: Some(false), hidden: true, act: Some(Box::new(a)), ..s.clone() });
    } else if t.contains("regains a spell slot of") {
        a.special = "slot".into();
    } else if t.contains("must reroll initiative") {
        a.special = "initiative".into();
    } else if t.contains("years forward or backward") {
        a.special = "years".into();
    } else if t.contains("shifts itself and up to ") {
        (a.with_self, a.most) = (true, 7);
        a.leaves.push(AWAY.into());
    } else if let (true, Some((ability, dc, _))) = (t.contains("half the damage") && t.contains("whenever the "), save_in(t)) {
        (a.dc, a.most, sp.range) = (dc, 1, near);
        a.leaves.push(format!("{CORD}{ability}"));
    } else if let (true, Some(n)) = (t.contains("location of each living creature"), within) {
        (a.everyone, a.only) = (true, vec!["undead".into()]);
        a.leaves.push(format!("{SENSES}{n}"));
    } else if t.contains("against effects that turn undead") {
        (a.everyone, a.only) = (true, vec!["undead".into()]);
        a.leaves.push(TURNING.into());
    } else if let (Some(level), Some((ability, dc, _)), Some(die)) = (t.split_once("tries to cast a spell of ").and_then(|x| number(x.1)), save_in(t), t.split_once(" damage per level").map(|x| x.0)) {
        let mut w = die.rsplit(' ');
        let (kind, dice) = (w.next()?, w.next()?);
        (a.own, a.dc, sp.range) = (true, dc, "Self".into());
        a.leaves.push(format!("{PAIN}{ability}:{level}:{dice}:{kind}"));
    } else if t.contains("antimagic field fills ") {
        (a.most, sp.range) = (1, near);
        a.leaves.push(ANTIMAGIC.into());
    } else if t.contains("no target can regain hit points") {
        sp.range = near;
        a.leaves.push(NO_HEALING.into());
    } else if let (Some(kind), Some(n)) = (t.split_once("have vulnerability to ").and_then(|(_, r)| r.split_once(" damage")).map(|x| x.0), within) {
        a.water = t.contains("in the water");
        a.leaves.push(format!("{WEAK}{kind}"));
        (sp.range, sp.area) = ("Self".into(), Some(Area { shape: "sphere".into(), size: n, width: None }));
    } else if let (true, Some((ability, dc, _))) = (t.contains("walls ") && t.contains("starts its turn within ") && t.contains(" be grappled"), save_in(t)) {
        let reach = feet_after(t, "starts its turn within ")?;
        let far = t.split_once("walls within ").and_then(|(_, r)| number(r)).unwrap_or(0);
        (a.dc, a.walls) = (dc, Some((far, reach)));
        a.choice = t.contains("'s choice") || t.contains("hostile to");
        (sp.save, sp.condition, sp.stays) = (ability.into(), "grappled".into(), Some(true));
        (sp.range, sp.area) = ("Self".into(), Some(Area { shape: "sphere".into(), size: if far > 0 { far } else { 120 }, width: None }));
    } else {
        return None;
    }
    if a.clock {
        sp.duration = if t.contains("round after next") { "2 rounds" } else { "1 round" }.into();
    }
    sp.act = Some(Box::new(a));
    Some(sp)
}

/// Used with one click: no one to pick and nothing to aim.
pub fn at_once(spell: &Spell) -> bool {
    spell.act.as_ref().is_some_and(|a| a.walls.is_some() || a.here || a.everyone || matches!(a.special.as_str(), "slot" | "initiative") || a.leaves.iter().any(|r| r.starts_with(crate::lingering::PAIN)))
}

/// "for 10 minutes", "last for 1 minute".
pub(crate) fn time_in(s: &str) -> Option<String> {
    s.match_indices("for ").find_map(|(i, _)| {
        let rest = &s[i + 4..];
        let n = number(rest)?;
        let unit = rest.trim_start_matches(|c: char| c.is_ascii_digit()).split_whitespace().next()?.trim_end_matches(|c: char| !c.is_alphabetic());
        ["round", "minute", "hour", "day"].iter().any(|u| unit.trim_end_matches('s') == *u).then(|| format!("{n} {unit}"))
    })
}

/// The spell of an action by its id.
pub fn act_spell(c: &Creature, id: &str) -> Option<Spell> {
    let mut parts = id.strip_prefix(PREFIX)?.split(':');
    let (key, i, choice) = (parts.next()?, parts.next()?.parse::<usize>().ok()?, parts.next().unwrap_or(""));
    let list = List::ALL.iter().find(|(_, k)| *k == key)?.0;
    let f = list.of(c).get(i)?;
    // what a hit of this attack brings: the words after its own damage
    if choice == "hit" {
        let (_, hit) = f.description.split_once("Hit:")?;
        let mut sp = read(plain(&f.name), "", &rider_text(hit)?, c)?;
        sp.id = id.to_string();
        return Some(sp);
    }
    let mut sp = match choice.parse::<usize>() {
        Ok(n) => {
            let (name, text) = choices(&f.description).into_iter().nth(n)?;
            read(&name, lead(&f.description), &text, c)?
        }
        Err(_) => read(plain(&f.name), "", &f.description, c)?,
    };
    sp.id = id.to_string();
    Some(sp)
}

/// What the app will do, in a line: "Dexterity save, DC 21 · 18d6 fire, half
/// on a made save · 60 ft cone".
pub fn brief(sp: &Spell) -> String {
    let Some(a) = &sp.act else { return String::new() };
    if !a.calls.is_empty() {
        return a.calls.clone();
    }
    let mut out = Vec::new();
    if let Some(n) = a.to_hit {
        out.push(format!("{} to hit", crate::expr::fmt_bonus(n as i64)));
    }
    if !sp.save.is_empty() {
        out.push(format!("{} save, DC {}", crate::sheet::ability_name(&sp.save), a.dc));
    }
    let mut dice: Vec<String> = Vec::new();
    if !sp.damage.is_empty() {
        dice.push(format!("{} {}", sp.damage, sp.damage_type));
    }
    dice.extend(a.also.iter().map(|(d, k)| format!("{d} {k}")));
    if !dice.is_empty() {
        out.push(format!("{}{}", dice.join(" and "), if sp.save_half { ", half on a made save" } else { "" }));
    }
    if !sp.heal.is_empty() {
        out.push(format!("heals {}", sp.heal));
    }
    if a.drops {
        out.push("to 0 hit points".into());
    }
    let mut on = sp.condition.clone();
    if !a.worse.is_empty() {
        on.push_str(&format!(", then {} on a second failed save", a.worse));
    }
    if a.prone {
        on = if on.is_empty() { "prone".into() } else { format!("{on}, prone") };
    }
    if !on.is_empty() {
        out.push(on);
    }
    if a.push > 0 {
        out.push(format!("pushed {} ft{}", a.push, if a.push_made > 0 { format!(" ({} on a made save)", a.push_made) } else { String::new() }));
    }
    let more = SpellOn { modifiers: sp.modifiers.clone(), rules: a.leaves.clone(), by_name: if a.leaves.is_empty() { String::new() } else { "its creature".into() }, ..Default::default() }.summary();
    if !more.is_empty() {
        out.push(more);
    }
    out.extend(match a.special.as_str() {
        "slot" => Some("a d8: a spent spell slot of that level or lower comes back".to_string()),
        "initiative" => Some("initiative is rolled again".to_string()),
        "years" => Some("the date moves by so many years".to_string()),
        _ => None,
    });
    if a.everyone {
        out.push(format!("every {} here", if a.only.is_empty() { "creature".into() } else { a.only.join(" or ") }));
    }
    if !a.years.is_empty() {
        out.push(format!("{} years older or younger", a.years));
    }
    if a.hardens > 0 {
        out.push(format!("DC {} to get free from the lair's next turn on", a.hardens));
    }
    if let Some((_, reach)) = a.walls {
        out.push(format!("within {reach} ft of a wall"));
    }
    if a.their_turn || a.my_turn {
        out.push(if a.my_turn { "until the end of the creature's next turn".to_string() } else { "until the end of the target's next turn".to_string() });
    } else if a.clock {
        out.push(if sp.duration.starts_with('2') { "until initiative 20 on the round after next" } else { "until initiative 20 next round" }.to_string());
    } else if !sp.duration.starts_with("Inst") {
        out.push(sp.duration.clone());
    }
    if let Some(ar) = &sp.area {
        out.push(format!("{} ft {}", ar.size, ar.shape));
    }
    out.join(" · ")
}

fn uses_word(n: u32) -> String {
    format!("{n} use{}", if n == 1 { "" } else { "s" })
}

impl World {
    pub(crate) fn creature_of(&self, combatant: &str) -> Option<&Creature> {
        match &self.campaign.encounter.find(combatant)?.kind {
            CombatantKind::Creature { template } => self.library.creatures.get(template),
            _ => None,
        }
    }

    /// What a combatant can do besides its attacks.
    pub fn deeds_of(&self, combatant: &str) -> Vec<Deed> {
        let Some(c) = self.creature_of(combatant) else { return Vec::new() };
        let mut out = deeds(c, &self.library);
        if self.lair_turn(combatant).is_some() {
            out.extend(lair_deeds(c, &self.library));
        }
        out
    }

    /// What an action calls, by the id of its spell (`act:a:3:s0`).
    pub(crate) fn summon_of(&self, combatant: &str, id: &str) -> Option<crate::creature_summons::Summon> {
        let mut parts = id.strip_prefix(PREFIX)?.split(':');
        let (key, i, n) = (parts.next()?, parts.next()?.parse::<usize>().ok()?, parts.next()?.strip_prefix('s')?.parse::<usize>().ok()?);
        let list = List::ALL.iter().find(|(_, k)| *k == key)?.0;
        let c = self.creature_of(combatant)?;
        crate::creature_summons::read(c, &list.of(c).get(i)?.description, &self.library).into_iter().nth(n)
    }

    fn spent(&self, combatant: &str, key: &str) -> u32 {
        self.campaign.encounter.find(combatant).and_then(|c| c.uses.get(key).copied()).unwrap_or(0)
    }

    pub(crate) fn spend(&mut self, combatant: &str, key: &str, n: u32) {
        if let Some(c) = self.campaign.encounter.find_mut(combatant) {
            *c.uses.entry(key.to_string()).or_default() += n;
        }
    }

    /// Legendary actions left this round, of how many.
    pub fn legendary_actions_left(&self, combatant: &str) -> Option<(u32, u32)> {
        let max = self.creature_of(combatant).map(legendary_of).filter(|n| *n > 0)? + self.more_legendary(combatant).unwrap_or(0);
        Some((max.saturating_sub(self.spent(combatant, LEGENDARY)), max))
    }

    /// Uses left of an action by its full name; None when they aren't counted.
    pub fn action_left(&self, combatant: &str, name: &str) -> Option<u32> {
        Some(limit_of(name).uses()?.saturating_sub(self.spent(combatant, name)))
    }

    /// Whether it can be used now, or why not.
    pub fn deed_ready(&self, combatant: &str, d: &Deed) -> Result<(), String> {
        if d.list == List::Lair {
            return self.lair_ready(combatant, d);
        }
        if self.action_left(combatant, &d.name) == Some(0) {
            return Err(match d.limit {
                Limit::Recharge(6) => "used: back on a 6, rolled at the start of its turn".into(),
                Limit::Recharge(n) => format!("used: back on a {n} or higher, rolled at the start of its turn"),
                Limit::Rest => "used: back after a short or long rest".into(),
                _ => "none left until a long rest".to_string(),
            });
        }
        if d.list == List::Legendary {
            let (left, _) = self.legendary_actions_left(combatant).unwrap_or((0, 0));
            if left < d.cost {
                return Err(format!("it costs {}, and {left} {} left until its turn", d.cost, if left == 1 { "is" } else { "are" }));
            }
            let e = &self.campaign.encounter;
            if e.active && e.current().is_some_and(|c| c.id == combatant) {
                return Err("legendary actions are for the end of another creature's turn".into());
            }
        }
        if d.list == List::Reactions && self.campaign.encounter.find(combatant).is_some_and(|c| c.reaction_used) {
            return Err("its reaction is used until its next turn".into());
        }
        self.can_act(combatant)
    }

    /// Count a use of it.
    fn pay_deed(&mut self, combatant: &str, d: &Deed) {
        if d.list == List::Lair {
            self.lair_paid(combatant, d);
        }
        if d.limit != Limit::None {
            self.spend(combatant, &d.name, 1);
        }
        if d.list == List::Legendary {
            self.spend(combatant, LEGENDARY, d.cost);
        }
        if d.list == List::Reactions {
            if let Some(c) = self.campaign.encounter.find_mut(combatant) {
                c.reaction_used = true;
            }
        }
        self.touch();
    }

    fn deed(&self, combatant: &str, id: &str) -> Result<Deed, String> {
        self.deeds_of(combatant).into_iter().find(|d| d.id == id).ok_or_else(|| "no such action".to_string())
    }

    /// Give a use back (marked by mistake), or take one away by hand.
    pub fn mark_deed(&mut self, combatant: &str, name: &str, spent: u32) {
        if let Some(c) = self.campaign.encounter.find_mut(combatant) {
            if spent == 0 {
                c.uses.remove(name);
            } else {
                c.uses.insert(name.to_string(), spent);
            }
        }
        self.touch();
    }

    /// Use an action the app only counts (or the DM plays out): the table
    /// hears its name.
    pub fn use_deed(&mut self, combatant: &str, id: &str) -> Result<String, String> {
        let d = self.deed(combatant, id)?;
        self.deed_ready(combatant, &d)?;
        self.pay_deed(combatant, &d);
        let text = format!("{} {}", if d.list == List::Lair { "lair action:" } else { "uses" }, plain(&d.name));
        let who = self.campaign.encounter.find(combatant).map(|c| if c.visible { c.name.clone() } else { "Something unseen".into() }).unwrap_or_default();
        self.campaign.say(&who, text.clone(), "spell");
        Ok(text)
    }

    /// Use an action one of its ways, on `targets` (or where `aim` puts it):
    /// `deed` is what it counts as, `way` how it goes.
    pub fn creature_act(&mut self, combatant: &str, deed: &str, way: &Way, targets: &[String], aim: Option<&Aim>, mode: RollMode) -> Result<ActionResult, String> {
        let d = self.deed(combatant, deed)?;
        self.deed_ready(combatant, &d)?;
        // what a legendary action borrows has its own uses too
        let borrowed = match way {
            Way::Act(id, _) if !id.starts_with(&d.id) => self.deeds_of(combatant).into_iter().find(|b| id.starts_with(&b.id)),
            _ => None,
        };
        if let Some(b) = &borrowed {
            self.deed_ready(combatant, b)?;
        }
        // a roar that grows: the first, then the second, then the third
        if let (Some(at), Some(Way::Act(_, first))) = (d.ways.iter().position(|w| w == way), d.ways.first()) {
            let due = self.spent(combatant, &d.name) as usize;
            if let (true, Some(Way::Act(_, next))) = (first.starts_with("First ") && at != due, d.ways.get(due)) {
                return Err(format!("its next is the {next}"));
            }
        }
        let r = match way {
            Way::Act(_, name) if name == crate::swallow::FLING => self.fling(combatant, targets.first().ok_or("pick who is thrown")?)?,
            Way::Attack(i, name) if name == crate::swallow::SWALLOW => {
                let target = targets.first().ok_or("pick a target first")?;
                self.can_swallow(combatant, target)?;
                let mut r = self.creature_attack(combatant, *i, target, mode)?;
                if r.hit == Some(true) {
                    let more = self.swallow(combatant, target);
                    if !more.is_empty() {
                        r.text.push_str(&more);
                        self.campaign.say("", more.trim_start_matches(" · ").to_string(), "info");
                    }
                }
                r
            }
            Way::Act(id, _) => match self.summon_of(combatant, id) {
                Some(s) => self.summon(combatant, &d.name, &s, aim)?,
                None => {
                    let old = if d.list == List::Lair { self.lair_leftovers(combatant, id) } else { Default::default() };
                    let r = self.do_act(combatant, id, targets, aim, mode)?;
                    self.lair_clears(old);
                    r
                }
            },
            Way::Attack(i, _) => self.creature_attack(combatant, *i, targets.first().ok_or("pick a target first")?, mode)?,
            Way::Perception => self.perceive(combatant)?,
        };
        self.pay_deed(combatant, &d);
        if let Some(b) = borrowed.filter(|b| b.limit != Limit::None) {
            self.pay_deed(combatant, &b);
        }
        Ok(r)
    }

    /// "Makes a Wisdom (Perception) check": only the DM hears the total.
    fn perceive(&mut self, combatant: &str) -> Result<ActionResult, String> {
        let c = self.creature_of(combatant).ok_or("no such creature")?;
        let bonus = c.skills.get("perception").copied().unwrap_or_else(|| c.abilities.modifier("wis"));
        let name = self.campaign.encounter.find(combatant).map(|c| c.name.clone()).unwrap_or_default();
        let o = self.combatant_odds(combatant, &crate::odds::Call { roll: "skill:perception", known: true, ..Default::default() });
        self.rng.about(format!("{name}: Perception check"));
        let (d, _) = self.d20_mode(o.mode);
        let total = d + bonus;
        let text = format!("Perception check: {total} ({d} {})", crate::expr::fmt_bonus(bonus as i64));
        self.campaign.log(format!("{name}: {text}"));
        self.touch();
        Ok(ActionResult { text, hit: None, total: total as i64, damage: 0 })
    }

    /// Whether an action can do anything to this one, or why not.
    fn act_spares(&self, combatant: &str, sp: &Spell, target: &str) -> Option<String> {
        let a = sp.act.as_ref()?;
        let t = self.campaign.encounter.find(target)?;
        let kind = match &t.kind {
            CombatantKind::Creature { template } => self.library.creatures.get(template)?.kind.to_lowercase(),
            CombatantKind::Pc { .. } => "humanoid".into(),
            CombatantKind::Custom => return None,
        };
        if a.not.iter().any(|k| kind.contains(k)) || (!a.only.is_empty() && !a.only.iter().any(|k| kind.contains(k))) {
            return Some(format!("{} isn't affected ({})", t.name, kind.split(" (").next().unwrap_or(&kind)));
        }
        if a.water && !self.in_water(target) {
            return Some(format!("{} isn't in the water", t.name));
        }
        t.immune_to.contains(&immunity_key(combatant, &sp.name)).then(|| format!("{} is immune to it now", t.name))
    }

    fn do_act(&mut self, combatant: &str, id: &str, targets: &[String], aim: Option<&Aim>, mode: RollMode) -> Result<ActionResult, String> {
        let sp = self.spell_for(combatant, id).ok_or("the app can't read that action")?;
        let a = sp.act.clone().unwrap_or_default();
        if !a.special.is_empty() {
            return self.strange_act(combatant, id, &sp, &a.special);
        }
        let all: Vec<String>;
        let targets = if a.everyone {
            let here = self.campaign.encounter.combatants.iter().filter(|c| c.trap.is_empty() && c.hp > 0 && !self.is_away(&c.id));
            all = here.filter(|c| self.act_spares(combatant, &sp, &c.id).is_none()).map(|c| c.id.clone()).collect();
            &all[..]
        } else {
            targets
        };
        // along the walls: it is where they are, nothing to aim
        let here = self.campaign.encounter.find(combatant).and_then(|c| c.pos).map(|p| Aim { x: p.x, y: p.y, angle: 0.0, way: 0 });
        let aim = if (a.walls.is_some() || a.here) && aim.is_none() { here.as_ref() } else { aim };
        // only something put on the map: nobody is hit by it
        let place = sp.stays == Some(true) && sp.save.is_empty();
        let targets = if place { &[] } else { targets };
        if !place && aim.is_none() && targets.is_empty() && !a.own && !a.with_self && !a.everyone {
            return Err("pick who it is used on".into());
        }
        if let Some(free) = targets.iter().find(|t| a.held && self.campaign.encounter.find(t).is_none_or(|c| c.grappled_by != combatant)) {
            return Err(format!("only on one it is grappling: {} isn't", self.who_is(free)));
        }
        if a.most > 0 && targets.len() > a.most {
            return Err(format!("it is used on {} at most", if a.most == 1 { "one creature".into() } else { format!("{} creatures", a.most) }));
        }
        let own = [combatant.to_string()];
        let targets = if a.own { &own[..] } else { targets };
        let (mut on, mut spared) = (Vec::new(), Vec::new());
        for t in targets {
            match self.act_spares(combatant, &sp, t) {
                Some(why) => spared.push(why),
                None => on.push(t.clone()),
            }
        }
        if a.with_self {
            on.push(combatant.to_string());
        }
        if on.is_empty() && !spared.is_empty() && aim.is_none() {
            return Err(spared.join(" · "));
        }
        // an attack roll first, then the save of whoever it hit
        let mut before = Vec::new();
        if let (Some(to_hit), false) = (a.to_hit, sp.save.is_empty()) {
            let reach = Reach::parse(&sp.range);
            let mut struck = Vec::new();
            for t in &on {
                let (r, ..) = self.resolve_attack_with(Some(combatant), &reach, &sp.name, to_hit, "", "", "", &[], a.magic, &Default::default(), t, mode, &crate::expr::Env::new(), true)?;
                if r.hit == Some(true) {
                    struck.push(t.clone());
                }
                before.push(r.text);
            }
            if struck.is_empty() {
                let text = before.join(" · ");
                let who = self.campaign.encounter.find(combatant).map(|c| if c.visible { c.name.clone() } else { "Something unseen".into() }).unwrap_or_default();
                self.campaign.say(&who, text.clone(), "attack");
                self.touch();
                return Ok(ActionResult { text, hit: Some(false), total: 0, damage: 0 });
            }
            // the table hears the attack before the save it led to
            let who = self.campaign.encounter.find(combatant).map(|c| if c.visible { c.name.clone() } else { "Something unseen".into() }).unwrap_or_default();
            self.campaign.say(&who, before.join(" · "), "attack");
            on = struck;
        }
        let mut r = self.creature_cast(combatant, id, 1, &on, aim, mode, a.dc, a.to_hit.unwrap_or(0))?;
        if !before.is_empty() {
            r.text = format!("{} · {}", before.join(" · "), r.text);
        }
        for more in spared {
            r.text.push_str(" · ");
            r.text.push_str(&more);
        }
        Ok(r)
    }

    /// A lair's effect on no one in particular: a slot back, initiative again.
    fn strange_act(&mut self, combatant: &str, id: &str, sp: &Spell, what: &str) -> Result<ActionResult, String> {
        let did = match what {
            "slot" => self.regain_slot(combatant),
            "initiative" => {
                let stays = id.ends_with("stay");
                self.roll_initiative_but(false, stays.then_some(combatant));
                if stays { "everyone else rolls initiative again" } else { "everyone rolls initiative again" }.to_string()
            }
            _ => return Err("say how many years".into()),
        };
        let told = format!("{} · {did}", sp.name);
        let text = format!("{}{told}", crate::creature_lairs::SAID);
        let line = format!("{}: {text}", self.who_is(combatant));
        // (what slots it has is the DM's to know)
        if what == "slot" {
            self.campaign.log(line);
        } else {
            let who = self.campaign.encounter.find(combatant).map(|c| if c.visible { c.name.clone() } else { "Something unseen".into() }).unwrap_or_default();
            self.campaign.say_both(&who, told, text.clone(), "spell");
        }
        self.touch();
        Ok(ActionResult { text, ..Default::default() })
    }

    /// Time in its lair moves by so many years: the campaign's date, when it
    /// has one. Only its creature notices, so only the DM is told.
    pub fn shift_years(&mut self, combatant: &str, id: &str, years: i32) -> Result<String, String> {
        let d = self.deed(combatant, id)?;
        let special = d.ways.first().and_then(|w| if let Way::Act(id, _) = w { self.spell_for(combatant, id) } else { None }).and_then(|s| s.act).is_some_and(|a| a.special == "years");
        if !special || years == 0 || years.abs() > 10 {
            return Err("up to 10 years, forward or backward".into());
        }
        self.deed_ready(combatant, &d)?;
        self.pay_deed(combatant, &d);
        let way = if years > 0 { "forward" } else { "backward" };
        let n = years.unsigned_abs();
        let dated = match self.campaign.date.as_mut() {
            Some(date) => {
                date.year += i64::from(years);
                "the campaign's date moved with it"
            }
            None => "the campaign has no date to move",
        };
        let line = format!("{}: {n} year{} {way}; {dated}", plain(&d.name), if n == 1 { "" } else { "s" });
        self.campaign.log(line.clone());
        self.touch();
        Ok(line)
    }

    /// Which of an action's choices chance gives ("three rays at random"),
    /// each at most once: their places among its ways.
    pub fn roll_ways(&mut self, combatant: &str, deed: &str) -> Result<Vec<usize>, String> {
        let d = self.deed(combatant, deed)?;
        let name = self.campaign.encounter.find(combatant).map(|c| c.name.clone()).unwrap_or_default();
        let mut out: Vec<usize> = Vec::new();
        for _ in 0..200 {
            if out.len() >= d.random.max(1).min(d.ways.len()) {
                break;
            }
            self.rng.about(format!("{name}: {}, which one", plain(&d.name)));
            let n = crate::expr::roll(&format!("1d{}", d.ways.len()), &crate::expr::Env::new(), &mut self.rng).map(|r| r.int() as usize).unwrap_or(1).clamp(1, d.ways.len()) - 1;
            if !out.contains(&n) {
                out.push(n);
            }
        }
        Ok(out)
    }

    /// The start of a creature's turn: its legendary actions are back, and a
    /// d6 is rolled for each action that recharges. Only the DM hears of it.
    pub(crate) fn recharge_rolls(&mut self, combatant: &str) {
        let Some(c) = self.campaign.encounter.find_mut(combatant).filter(|c| matches!(c.kind, CombatantKind::Creature { .. }) && c.hp > 0) else { return };
        c.uses.remove(LEGENDARY);
        let name = c.name.clone();
        let used: Vec<(String, u32)> = c.uses.keys().filter_map(|k| if let Limit::Recharge(n) = limit_of(k) { Some((k.clone(), n)) } else { None }).collect();
        for (action, least) in used {
            self.rng.about(format!("{name}: does {} recharge?", plain(&action)));
            let d = crate::expr::roll("1d6", &crate::expr::Env::new(), &mut self.rng).map(|r| r.int() as u32).unwrap_or(1);
            let back = d >= least;
            if back {
                if let Some(c) = self.campaign.encounter.find_mut(combatant) {
                    c.uses.remove(&action);
                }
            }
            self.campaign.log(format!("{name}: {} {} (rolled {d}, needs {least})", plain(&action), if back { "has recharged" } else { "hasn't recharged" }));
        }
    }

    /// A creature rested: what a short or a long rest gives back.
    pub fn creature_rest(&mut self, combatant: &str, long: bool) {
        if let Some(c) = self.campaign.encounter.find_mut(combatant) {
            c.uses.retain(|k, _| (matches!(limit_of(k), Limit::PerDay(_)) || k.starts_with(crate::creature_slots::PREFIX) || k.starts_with(crate::creature_slots::INNATE)) && !long);
            if long {
                c.legendary_used = 0;
                c.immune_to.clear();
            }
        }
        self.lair_reset(combatant);
        self.touch();
    }

    /// Uses left in words: "ready", "2 uses left", "used".
    pub fn deed_state(&self, combatant: &str, d: &Deed) -> String {
        match (self.action_left(combatant, &d.name), d.limit) {
            (Some(0), _) => "used".into(),
            (Some(n), Limit::PerDay(_)) => format!("{} left", uses_word(n)),
            (Some(_), _) => "ready".into(),
            (None, _) => String::new(),
        }
    }
}

/// Immune to this one's action, by its name, among a combatant's.
pub fn immunity_key(actor: &str, action: &str) -> String {
    format!("{actor}/{action}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::Pos;
    use crate::model::{Campaign, Character, Entry, HitPoints, MapState};

    fn act(name: &str, text: &str) -> Feature {
        Feature { name: name.into(), description: text.into(), ..Default::default() }
    }

    fn drake() -> Creature {
        Creature {
            id: "test_drake".into(),
            name: "Test Drake".into(),
            kind: "dragon".into(),
            size: "medium".into(),
            hp: 100,
            actions: vec![
                act("Ember Breath (Recharge 5-6)", "The drake exhales embers in a 30-foot cone. Each creature in that area must make a DC 15 Dexterity saving throw, taking 21 (6d6) fire damage on a failed save, or half as much damage on a successful one."),
                act("Dread (1/Day)", "Each creature of the drake's choice that is within 60 feet of the drake and aware of it must succeed on a DC 15 Wisdom saving throw or become frightened for 1 minute. A creature can repeat the saving throw at the end of each of its turns, ending the effect on itself on a success. If a creature's saving throw is successful or the effect ends for it, the creature is immune to the drake's Dread for the next 24 hours."),
                act("Stone Gaze", "One creature within 30 feet of the drake must succeed on a DC 15 Constitution saving throw. On a failed save, the target begins to turn to stone and is restrained. The restrained target must repeat the saving throw at the end of its next turn. On a success, the effect ends on the target. On a failure, the target is petrified until freed by magic."),
                act("Mist Walk (Recharges after a Short or Long Rest)", "The drake turns to mist and drifts up to 60 feet."),
            ],
            legendary_actions: vec![
                act("Wing Buffet (Costs 2 Actions)", "The drake beats its wings. Each creature within 10 feet of the drake must succeed on a DC 15 Strength saving throw or take 7 (2d6) bludgeoning damage, be pushed 10 feet away from the drake, and be knocked prone."),
                act("Look", "The drake makes a Wisdom (Perception) check."),
            ],
            ..Default::default()
        }
    }

    /// The drake at (10, 10), a dummy at (11, 10) and Ann at (11, 11).
    fn world() -> (World, String, String, String) {
        let mut w = World { campaign: Campaign { map: MapState::new("Field", 30, 30), ..Default::default() }, ..Default::default() };
        w.library.insert(Entry::Creature(drake()), None);
        w.library.insert(Entry::Creature(Creature { id: "dummy".into(), name: "Dummy".into(), kind: "beast".into(), size: "medium".into(), hp: 80, ..Default::default() }), None);
        w.campaign.characters.push(Character { id: "ann".into(), name: "Ann".into(), hp: HitPoints { current: 80, max_override: Some(80), ..Default::default() }, ..Default::default() });
        for (k, x, y) in [("test_drake", 10, 10), ("dummy", 11, 10), ("dummy", 11, 11)] {
            let mut c = w.combatant_from_creature(k, None).unwrap();
            (c.pos, c.visible) = (Some(Pos::new(x, y)), true);
            w.campaign.encounter.combatants.push(c);
        }
        let c = w.campaign.encounter.combatants.last_mut().unwrap();
        (c.id, c.name, c.kind) = ("ann-token".into(), "Ann".into(), CombatantKind::Pc { id: "ann".into() });
        let ids: Vec<String> = w.campaign.encounter.combatants.iter().map(|c| c.id.clone()).collect();
        (w, ids[0].clone(), ids[1].clone(), ids[2].clone())
    }

    fn way(w: &World, by: &str, name: &str) -> (String, Way) {
        let d = w.deeds_of(by).into_iter().find(|d| d.name.starts_with(name)).unwrap();
        (d.id.clone(), d.ways[0].clone())
    }

    /// "centered on the drake must": the ones around it save, not the drake.
    #[test]
    fn a_sphere_around_itself_is_read() {
        let drake = Creature { name: "Bog Drake".into(), ..Default::default() };
        let s = read("Croak", "", "Each creature in a 40-foot-radius sphere centered on the drake must succeed on a DC 15 Constitution saving throw or take 9 (2d8) thunder damage.", &drake).unwrap();
        assert_eq!((s.save.as_str(), s.damage.as_str(), s.area.map(|a| a.size)), ("con", "2d8", Some(40)));
    }

    #[test]
    fn limits_and_costs() {
        assert_eq!(limit_of("Ember Breath (Recharge 5-6)"), Limit::Recharge(5));
        assert_eq!(limit_of("Ember Breath (Recharge 5\u{2013}6)"), Limit::Recharge(5));
        assert_eq!(limit_of("Web (Recharge 6)"), Limit::Recharge(6));
        assert_eq!(limit_of("Roar (3/Day)"), Limit::PerDay(3));
        assert_eq!(limit_of("Mist (Recharges after a Short or Long Rest)"), Limit::Rest);
        assert_eq!(limit_of("Claw"), Limit::None);
        assert_eq!((cost_of("Wing Buffet (Costs 2 Actions)"), cost_of("Look")), (2, 1));
        assert_eq!(legendary_of(&drake()), 3);
    }

    #[test]
    fn reads_an_action() {
        let c = drake();
        let sp = |i: usize| read("x", "", &c.actions[i].description, &c).unwrap();
        let breath = sp(0);
        assert_eq!((breath.save.as_str(), breath.damage.as_str(), breath.save_half), ("dex", "6d6", true));
        assert_eq!(breath.area.unwrap().shape, "cone");
        let dread = sp(1);
        assert_eq!((dread.condition.as_str(), dread.repeat_save, dread.duration.as_str()), ("frightened", true, "1 minute"));
        assert!(dread.act.as_ref().is_some_and(|a| a.choice && a.immunity));
        let gaze = sp(2);
        assert_eq!((gaze.condition.as_str(), gaze.area.is_none()), ("restrained", true));
        assert_eq!(gaze.act.unwrap().worse, "petrified");
        assert!(read("x", "", &c.actions[3].description, &c).is_none());
        let wing = read("x", "", &c.legendary_actions[0].description, &c).unwrap();
        let a = wing.act.unwrap();
        assert_eq!((a.push, a.prone, wing.condition.as_str(), wing.area.unwrap().size), (10, true, "", 10));
        // two kinds of damage, and a thrown web that has no attack of its own
        let two = read("x", "", "The drake hurls an orb at a point within 60 feet. Each creature within 10 feet of that point must make a DC 12 Dexterity saving throw, taking 7 (2d6) fire damage and 9 (2d8) cold damage on a failed save, or half as much damage on a successful one.", &c).unwrap();
        assert_eq!((two.range.as_str(), two.area.unwrap().size, two.act.unwrap().also), ("60 feet", 10, vec![("2d8".to_string(), "cold".to_string())]));
        let web = read("x", "", "Ranged Weapon Attack: +5 to hit, range 30/60 ft., one creature. Hit: The target is restrained by webbing.", &c).unwrap();
        assert_eq!((web.attack, web.condition.as_str(), web.range.as_str()), (true, "restrained", "range 30/60 feet"));
    }

    #[test]
    fn a_choice_of_breaths() {
        let text = "The drake uses one of the following breath weapons:\nEmber Breath. The drake exhales embers in a 30-foot cone. Each creature in that area must make a DC 15 Dexterity saving throw, taking 21 (6d6) fire damage on a failed save, or half as much damage on a successful one.\nDrowsy Breath. The drake exhales gas in a 30-foot cone. Each creature in that area must succeed on a DC 15 Constitution saving throw or fall unconscious for 1 minute.";
        let c = Creature { actions: vec![act("Breath Weapons (Recharge 5-6)", text)], ..drake() };
        let d = deeds(&c, &Library::default()).remove(0);
        assert_eq!(d.ways, [Way::Act("act:a:0:0".into(), "Ember Breath".into()), Way::Act("act:a:0:1".into(), "Drowsy Breath".into())]);
        assert_eq!(act_spell(&c, "act:a:0:1").unwrap().condition, "unconscious");
    }

    #[test]
    fn a_breath_is_used_up_and_recharges() {
        let (mut w, drake, dummy, ann) = world();
        let (id, breath) = way(&w, &drake, "Ember");
        let aim = Aim { x: 12, y: 10, angle: 0.4, way: 0 };
        let r = w.with_dice(&[20, 1], |w| w.creature_act(&drake, &id, &breath, &[dummy.clone(), ann.clone()], Some(&aim), RollMode::Normal)).unwrap().unwrap();
        assert!(r.text.starts_with("uses Ember Breath"), "{}", r.text);
        assert_eq!(w.campaign.encounter.find(&dummy).unwrap().hp, 60);
        // Ann rolls her own, and takes half on a made save
        assert_eq!(w.campaign.encounter.find(&ann).unwrap().hp, 80);
        let ask = w.campaign.asks[0].id;
        w.with_dice(&[19], |w| w.answer_ask("ann", ask)).unwrap().unwrap();
        assert_eq!(w.campaign.encounter.find(&ann).unwrap().hp, 70);
        assert!(w.creature_act(&drake, &id, &breath, &[], Some(&aim), RollMode::Normal).unwrap_err().contains("back on a 5"));
        // a 4 isn't enough, a 5 is; the players' feed hears neither
        let said = (w.campaign.log.len(), w.campaign.table.len());
        w.with_dice(&[4], |w| w.recharge_rolls(&drake)).unwrap();
        assert_eq!(w.action_left(&drake, "Ember Breath (Recharge 5-6)"), Some(0));
        w.with_dice(&[5], |w| w.recharge_rolls(&drake)).unwrap();
        assert_eq!(w.action_left(&drake, "Ember Breath (Recharge 5-6)"), Some(1));
        assert_eq!((w.campaign.log.len(), w.campaign.table.len()), (said.0 + 2, said.1));
    }

    #[test]
    fn legendary_actions_count_down_and_come_back() {
        let (mut w, drake, dummy, _) = world();
        let (id, wing) = way(&w, &drake, "Wing");
        let aim = Aim { x: 10, y: 10, angle: 0.0, way: 0 };
        w.with_dice(&[7, 1], |w| w.creature_act(&drake, &id, &wing, std::slice::from_ref(&dummy), Some(&aim), RollMode::Normal)).unwrap().unwrap();
        let c = w.campaign.encounter.find(&dummy).unwrap();
        assert_eq!((c.hp, c.pos, c.conditions.contains(&"prone".to_string())), (73, Some(Pos::new(13, 10)), true));
        assert_eq!(w.legendary_actions_left(&drake), Some((1, 3)));
        assert!(w.creature_act(&drake, &id, &wing, &[dummy], Some(&aim), RollMode::Normal).unwrap_err().contains("costs 2"));
        let (look, p) = way(&w, &drake, "Look");
        w.creature_act(&drake, &look, &p, &[], None, RollMode::Normal).unwrap();
        assert_eq!(w.legendary_actions_left(&drake), Some((0, 3)));
        w.recharge_rolls(&drake);
        assert_eq!(w.legendary_actions_left(&drake), Some((3, 3)));
    }

    #[test]
    fn what_saves_is_immune_and_a_rest_gives_uses_back() {
        let (mut w, drake, dummy, _) = world();
        let (id, dread) = way(&w, &drake, "Dread");
        let aim = Aim { x: 10, y: 10, angle: 0.0, way: 0 };
        let r = w.with_dice(&[20], |w| w.creature_act(&drake, &id, &dread, std::slice::from_ref(&dummy), Some(&aim), RollMode::Normal)).unwrap().unwrap();
        assert!(r.text.contains("makes the Wisdom save"));
        w.creature_rest(&drake, false);
        assert!(w.deed_ready(&drake, &w.deeds_of(&drake)[1].clone()).is_err());
        w.creature_rest(&drake, true);
        let r = w.creature_act(&drake, &id, &dread, std::slice::from_ref(&dummy), Some(&aim), RollMode::Normal).unwrap();
        assert!(r.text.contains("immune to it now"), "{}", r.text);
        assert!(w.campaign.encounter.find(&dummy).unwrap().conditions.is_empty());
        // counted only: the DM plays it out
        let mist = w.deeds_of(&drake).into_iter().find(|d| d.name.starts_with("Mist")).unwrap();
        assert!(mist.ways.is_empty());
        w.use_deed(&drake, &mist.id).unwrap();
        assert!(w.use_deed(&drake, &mist.id).is_err());
        w.creature_rest(&drake, false);
        assert!(w.use_deed(&drake, &mist.id).is_ok());
    }

    #[test]
    fn a_second_failed_save_turns_to_stone() {
        let (mut w, drake, dummy, _) = world();
        let (id, gaze) = way(&w, &drake, "Stone");
        w.with_dice(&[1], |w| w.creature_act(&drake, &id, &gaze, std::slice::from_ref(&dummy), None, RollMode::Normal)).unwrap().unwrap();
        assert_eq!(w.campaign.encounter.find(&dummy).unwrap().conditions, ["restrained"]);
        w.with_dice(&[1], |w| w.repeat_saves(&dummy)).unwrap();
        assert_eq!(w.campaign.encounter.find(&dummy).unwrap().conditions, ["petrified"]);
        w.repeat_saves(&dummy);
        assert_eq!(w.campaign.encounter.find(&dummy).unwrap().conditions, ["petrified"]);
    }

    #[test]
    fn until_the_end_of_the_targets_next_turn() {
        let c = Creature { actions: vec![act("Clang", "One creature within 30 feet of the drake must succeed on a DC 15 Constitution saving throw or be stunned until the end of its next turn.")], ..drake() };
        let (mut w, drake, dummy, _) = world();
        w.library.insert(Entry::Creature(c), None);
        let (id, clang) = way(&w, &drake, "Clang");
        w.with_dice(&[1], |w| w.creature_act(&drake, &id, &clang, std::slice::from_ref(&dummy), None, RollMode::Normal)).unwrap().unwrap();
        w.turn_end_effects(&drake);
        assert_eq!(w.campaign.encounter.find(&dummy).unwrap().conditions, ["stunned"]);
        w.turn_end_effects(&dummy);
        assert!(w.campaign.encounter.find(&dummy).unwrap().conditions.is_empty());
    }
}
