//! Saved game state: a campaign with its encounter, map and log.
//! Characters are saved as separate files next to it (see `save`).

use super::{DistanceRule, MapState};
use crate::grid::Pos;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CombatantKind {
    /// A player character; `id` is the character id.
    Pc { id: String },
    /// A creature from the library; `template` is the creature id.
    Creature { template: String },
    /// Something ad hoc the DM typed in.
    Custom,
}

impl Default for CombatantKind {
    fn default() -> Self {
        CombatantKind::Custom
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Combatant {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub kind: CombatantKind,
    #[serde(default)]
    pub initiative: i32,
    #[serde(default)]
    pub hp: i32,
    #[serde(default)]
    pub hp_max: i32,
    #[serde(default)]
    pub temp_hp: i32,
    #[serde(default)]
    pub ac: i32,
    #[serde(default = "medium")]
    pub size: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pos: Option<Pos>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<String>,
    /// Spells on a creature now (a player's are on their character).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spell_effects: Vec<crate::model::SpellOn>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    #[serde(default = "yes")]
    pub visible: bool,
    /// Concentration spell name, if any.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub concentrating_on: String,
    /// Carries a light: bright radius in feet (dim reaches twice as far).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub light: u32,
    /// Sees this far in the dark, in feet.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub darkvision: u32,
    /// Built-in conditions its homebrew conditions put on it (see
    /// [`crate::conditions`]), taken off with them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub implied: Vec<String>,
    /// Damage types it took since the start of its last turn (Regeneration).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hurt_by: Vec<String>,
    /// Legendary Resistance used since its last long rest.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub legendary_used: u32,
    /// A save it just failed that Legendary Resistance could turn into a
    /// success, for the DM to choose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legendary_offer: Option<Box<LegendaryOffer>>,
    /// Feet walked so far this turn (in a fight).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub moved: u32,
    /// Took the Dash action this turn: twice the movement.
    #[serde(default, skip_serializing_if = "is_no")]
    pub dashed: bool,
    /// Sneak Attack has been dealt this turn.
    #[serde(default, skip_serializing_if = "is_no")]
    pub sneak_used: bool,
    /// Attacks made this turn (Extra Attack counts them).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub attacks_made: u32,
    /// Its action is spent this turn (characters only; see `turn_budget`).
    #[serde(default, skip_serializing_if = "is_no")]
    pub action_used: bool,
    /// Its bonus action is spent this turn.
    #[serde(default, skip_serializing_if = "is_no")]
    pub bonus_used: bool,
    /// Spells cast this turn: one with a bonus action, and one that wasn't
    /// a cantrip cast with an action (a bonus-action spell leaves room for
    /// that kind of cantrip only).
    #[serde(default, skip_serializing_if = "is_no")]
    pub cast_bonus: bool,
    #[serde(default, skip_serializing_if = "is_no")]
    pub cast_other: bool,
    /// Attacked or was hurt since their last turn ended (a rage goes on).
    #[serde(default, skip_serializing_if = "is_no")]
    pub rage_fed: bool,
    /// Turns a rage has lasted.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub rage_turns: u32,
    /// Took the Ready action: holds an action to take with their reaction.
    #[serde(default, skip_serializing_if = "is_no")]
    pub readied: bool,
    /// Rolled this turn's death save.
    #[serde(default, skip_serializing_if = "is_no")]
    pub death_saved: bool,
    /// Its reaction is spent until its next turn (an opportunity attack, Shield).
    #[serde(default, skip_serializing_if = "is_no")]
    pub reaction_used: bool,
    /// Took the Disengage action this turn.
    #[serde(default, skip_serializing_if = "is_no")]
    pub disengaged: bool,
    /// Used Action Surge this turn (once a turn).
    #[serde(default, skip_serializing_if = "is_no")]
    pub surged: bool,
    /// Unarmed strikes left from Flurry of Blows this turn.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub flurry_left: u32,
    /// Its last attack missed: which (the attack's index) and at whom, for
    /// Stroke of Luck. Not kept.
    #[serde(skip)]
    pub missed: Option<(usize, String)>,
    /// That missed attack's d20 came up 1 (a halfling's Lucky). Not kept.
    #[serde(skip)]
    pub rolled_one: bool,
    /// Once-a-turn damage used this turn: "Divine Strike", "Colossus Slayer".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub struck: Vec<String>,
    /// Horde Breaker's extra attack is made this turn.
    #[serde(default, skip_serializing_if = "is_no")]
    pub horde_used: bool,
    /// Volley or Whirlwind Attack this turn ("volley", "whirlwind"), and
    /// who it has been made against.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sweep: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub swept: Vec<String>,
    /// Whom it attacked last this turn, and with which attack (Horde Breaker).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub last_target: String,
    /// Who attacked it since its last turn began, hit or miss (Giant Killer).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attacked_by: Vec<String>,
    /// The creature whose melee attack just missed it, and that attack
    /// (Stand Against the Tide). Not kept.
    #[serde(skip)]
    pub missed_by: Option<(String, usize)>,
    /// Who hit it this turn (Multiattack Defense).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub struck_by: String,
    /// Loading weapons shot since its turn began: one shot with each action.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fired: Vec<String>,
    /// Thief's Reflexes: their second turn of the first round is taken.
    #[serde(default, skip_serializing_if = "is_no")]
    pub second_turn: bool,
    /// Beasts and plants that made their save against its Nature's Sanctuary.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sanctuary_passed: Vec<String>,
    /// The hit it just took, for Uncanny Dodge or Deflect Missiles. Not kept.
    #[serde(skip)]
    pub last_hit: Option<crate::passives::Hit>,
    /// Uses spent, by the action's name, and legendary actions spent this
    /// round (see [`crate::creature_actions`]).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub uses: BTreeMap<String, u32>,
    /// Creatures' actions that do nothing to it any more (a frightful
    /// presence it saved against).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub immune_to: Vec<String>,
    /// What it was, while a spell has it in another shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<Box<crate::shapes::Was>>,
    /// Another creature called it to the fight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summoned: Option<Box<crate::creature_summons::Summoned>>,
    /// Its token picture: unset, the one matching its name; `""`, the drawn
    /// figure; else the token's key (`Token::id`), chosen by the DM.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    /// A vehicle's, building's or siege weapon's damage threshold: a hit doing less does nothing.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub damage_threshold: u32,
    /// A complex trap's turn: the trap's id (see `crate::traps`). It acts
    /// after the creatures on the same initiative count.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub trap: String,
    /// Grappled by this combatant (its id): the grapple ends when they let
    /// go, can't act, or are out of reach.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub grappled_by: String,
    /// Which way it faces, in radians (0 = east, a quarter turn = south):
    /// the way it last stepped.
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub facing: f32,
    /// How it moves now, when not walking: "fly", "swim", "climb", "burrow"
    /// (one of its stat block's speeds).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub move_mode: String,
    /// The DC to escape that grapple, when a stat block gives one (a
    /// crocodile's bite); 0: a contest against the grappler.
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub escape_dc: i32,
    /// That grapple also restrains, until it ends.
    #[serde(default, skip_serializing_if = "is_no")]
    pub grapple_restrains: bool,
    /// Swallowed whole by this combatant ([`crate::swallow`]), and that
    /// one's hit points when this one's turn began (damage from inside).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub swallowed_by: String,
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub swallower_hp: i32,
    /// Hidden (the Hide action): the combatants that didn't notice it,
    /// and its Stealth total. Attacking or casting a spell ends it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden_from: Vec<String>,
    #[serde(default, skip_serializing_if = "is_zero_i64")]
    pub stealth: i64,
    /// Surprised: no move, action or reaction until its first turn ends.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub surprised: bool,
    /// Sneaking up before a fight: its Stealth total, for surprise.
    #[serde(default, skip_serializing_if = "is_zero_i64")]
    pub sneak: i64,
    /// Owes a save after massive damage (the optional rule; see
    /// `crate::optional_rules`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shock: bool,
    /// In a session's XP box already (see [`crate::xp_box`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub xp_counted: bool,
    /// Help waiting on it: for the next attack on it, or its next check
    /// (see [`crate::sidekick_play`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub helps: Vec<crate::sidekick_play::Helped>,
    /// The combatant it rides (see [`crate::wilds`]).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub riding: String,
    /// Looking away from every gaze.
    #[serde(default, skip_serializing_if = "is_no")]
    pub averting: bool,
    /// A mount that acts on its own: it keeps its turn, and its rider
    /// doesn't steer it.
    #[serde(default, skip_serializing_if = "is_no")]
    pub own_mind: bool,
    /// A shapechanger's present form; empty: any.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub form: String,
    /// Rounds of air left while holding its breath or suffocating.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub breath: u32,
}

fn is_zero(v: &u32) -> bool {
    *v == 0
}
fn is_zero_f32(v: &f32) -> bool {
    *v == 0.0
}

fn is_zero_i32(v: &i32) -> bool {
    *v == 0
}

fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}

fn is_zero_i64(v: &i64) -> bool {
    *v == 0
}
fn is_no(v: &bool) -> bool {
    !*v
}
fn medium() -> String {
    "Medium".into()
}
fn yes() -> bool {
    true
}

/// The condition that marks a combatant as dead rather than only down.
pub const DEAD: &str = "dead";

impl Combatant {
    /// A player character, or something one called that hasn't turned on them.
    pub fn with_party(&self) -> bool {
        matches!(self.kind, CombatantKind::Pc { .. }) || self.summoned.as_ref().is_some_and(|s| !s.pc.is_empty())
    }
    pub fn is_down(&self) -> bool {
        self.hp <= 0
    }
    /// Marked dead by the DM (kept as the `dead` condition, so it saves and
    /// reaches the players with the other conditions).
    pub fn is_dead(&self) -> bool {
        self.conditions.iter().any(|c| c == DEAD)
    }
    pub fn set_dead(&mut self, dead: bool) {
        self.conditions.retain(|c| c != DEAD);
        if dead {
            self.conditions.push(DEAD.into());
        }
    }
    /// Damage this small does nothing to it (under its damage threshold).
    pub fn superficial(&self, amount: i32) -> bool {
        amount > 0 && amount < self.damage_threshold as i32
    }
    /// Apply damage, soaking temp HP first. Returns actual HP lost. Under the
    /// damage threshold, nothing.
    pub fn damage(&mut self, amount: i32) -> i32 {
        if self.superficial(amount) {
            return 0;
        }
        let mut remaining = amount.max(0);
        let soaked = remaining.min(self.temp_hp);
        self.temp_hp -= soaked;
        remaining -= soaked;
        let before = self.hp;
        self.hp = (self.hp - remaining).max(0);
        before - self.hp
    }
    pub fn heal(&mut self, amount: i32) {
        self.hp = (self.hp + amount.max(0)).min(self.hp_max.max(self.hp));
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Encounter {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub round: u32,
    /// Index into `combatants` (sorted by initiative, descending).
    #[serde(default)]
    pub turn: usize,
    /// The DM's notes on it: the scene, what they want, the treasure.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub combatants: Vec<Combatant>,
    /// Opportunity attacks that may be taken now; they lapse when the
    /// next turn starts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub opportunities: Vec<crate::tactics::Opportunity>,
    /// The last attack that hit a character this turn, for a bard's
    /// Cutting Words; it lapses when the next turn starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_attack: Option<crate::passives::Hit>,
    /// A second turn is being taken out of order (Thief's Reflexes): the
    /// place in the order the round goes on from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume: Option<usize>,
    /// The whole fight is underwater.
    #[serde(default, skip_serializing_if = "is_no")]
    pub underwater: bool,
    /// Creatures called that aren't here yet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub arriving: Vec<crate::creature_summons::Arrival>,
}

impl Encounter {
    pub fn sort_by_initiative(&mut self) {
        self.combatants.sort_by(|a, b| b.initiative.cmp(&a.initiative).then_with(|| b.trap.is_empty().cmp(&a.trap.is_empty())).then_with(|| a.name.cmp(&b.name)));
        // what acts on its caller's turn stands right behind them
        let follow = |c: &Combatant| c.summoned.as_ref().filter(|s| s.same_turn && s.by != c.id).map(|s| s.by.clone());
        if !self.combatants.iter().any(|c| follow(c).is_some()) {
            return;
        }
        let (behind, mut rest): (Vec<Combatant>, Vec<Combatant>) = std::mem::take(&mut self.combatants).into_iter().partition(|c| follow(c).is_some());
        for mut c in behind.into_iter().rev() {
            match rest.iter().position(|x| Some(&x.id) == follow(&c).as_ref()) {
                Some(i) => {
                    c.initiative = rest[i].initiative;
                    rest.insert(i + 1, c);
                }
                None => rest.push(c),
            }
        }
        self.combatants = rest;
    }
    /// Sort again in the middle of a fight: the turn stays `now`'s.
    pub fn resort(&mut self, now: Option<&str>) {
        self.sort_by_initiative();
        if let Some(i) = now.and_then(|id| self.combatants.iter().position(|c| c.id == id)) {
            self.turn = i;
        }
    }
    pub fn start(&mut self) {
        self.sort_by_initiative();
        self.active = true;
        self.round = 1;
        self.turn = 0;
    }
    pub fn next_turn(&mut self) {
        if self.combatants.is_empty() {
            return;
        }
        self.turn += 1;
        if self.turn >= self.combatants.len() {
            self.turn = 0;
            self.round += 1;
        }
    }
    pub fn prev_turn(&mut self) {
        if self.combatants.is_empty() {
            return;
        }
        if self.turn == 0 {
            self.turn = self.combatants.len() - 1;
            self.round = self.round.saturating_sub(1).max(1);
        } else {
            self.turn -= 1;
        }
    }
    pub fn current(&self) -> Option<&Combatant> {
        self.combatants.get(self.turn)
    }
    pub fn end(&mut self) {
        self.arriving.clear();
        self.active = false;
        self.round = 0;
        self.turn = 0;
        for c in &mut self.combatants {
            c.hidden_from.clear();
            c.stealth = 0;
            c.surprised = false;
            c.sneak = 0;
        }
    }
    pub fn find(&self, id: &str) -> Option<&Combatant> {
        self.combatants.iter().find(|c| c.id == id)
    }
    pub fn find_mut(&mut self, id: &str) -> Option<&mut Combatant> {
        self.combatants.iter_mut().find(|c| c.id == id)
    }
    pub fn remove(&mut self, id: &str) {
        if let Some(i) = self.combatants.iter().position(|c| c.id == id) {
            self.combatants.remove(i);
            // the turn stays with whoever has it
            if i < self.turn {
                self.turn -= 1;
            }
            if self.turn >= self.combatants.len() {
                self.turn = 0;
            }
        }
    }
    /// Unique id for a new combatant with this base name.
    pub fn unique_id(&self, base: &str) -> String {
        let base = super::Character::slug(base);
        if self.find(&base).is_none() {
            return base;
        }
        let mut n = 2;
        loop {
            let id = format!("{base}_{n}");
            if self.find(&id).is_none() {
                return id;
            }
            n += 1;
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct LogEntry {
    pub time: String,
    pub text: String,
}

/// One line of what everyone at the table sees happen: rolls, attacks,
/// spells, whose turn it is. What only the DM may know is in `dm_text`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct TableEntry {
    pub seq: u64,
    pub time: String,
    /// Who did it (a character or creature name; empty = the game itself).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub who: String,
    pub text: String,
    /// roll, attack, spell, turn, rest, info
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub kind: String,
    /// What really happened, when players are told less (a hidden death
    /// save). Only for the DM: [`TableEntry::for_players`] leaves it out.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub dm_text: String,
}

impl TableEntry {
    pub fn for_players(&self) -> TableEntry {
        TableEntry { dm_text: String::new(), ..self.clone() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CampaignSettings {
    #[serde(default)]
    pub distance_rule: DistanceRule,
    #[serde(default)]
    pub show_monster_hp_to_players: bool,
    /// Players roll their death saves but aren't told how they go: not the
    /// number, the count, nor that a character is stable or has died. The DM
    /// tells them of a death by marking the character dead.
    #[serde(default)]
    pub hide_death_saves: bool,
    /// Characters have renown with organizations, and can gain it in downtime.
    #[serde(default)]
    pub renown: bool,
    /// A level given must be trained for in downtime first (the days and
    /// cost of a book's table).
    #[serde(default)]
    pub train_to_level: bool,
    /// How much magic the campaign has: low, standard or high (for
    /// starting above 1st level, see `crate::higher_start`).
    #[serde(default = "standard_magic")]
    pub magic: String,
    /// NPCs travelling with the party have loyalty (see `crate::loyalty`).
    #[serde(default)]
    pub loyalty: bool,
    /// The optional rules in use (see `crate::optional_rules`): a rest
    /// variant's id (empty: the usual rests), an initiative score instead of
    /// a roll, a save after massive damage, flanking.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub rest_variant: String,
    #[serde(default)]
    pub initiative_score: bool,
    #[serde(default)]
    pub massive_damage: bool,
    #[serde(default)]
    pub flanking: bool,
    /// A house rule: a creature pushed into a wall or another creature
    /// takes bludgeoning damage as from a fall (1d6 for each 10 feet it
    /// could not go, 1d6 at least), and so does the creature it hits.
    #[serde(default)]
    pub push_collisions: bool,
    /// A creature leaving an enemy's reach offers it an opportunity attack.
    #[serde(default = "yes")]
    pub opportunity_attacks: bool,
    /// Spell areas left on the map hurt whoever starts or ends a turn in
    /// them, or walks in (Moonbeam, Spirit Guardians, Wall of Fire).
    #[serde(default = "yes")]
    pub spell_areas_hurt: bool,
    /// An invisible creature is shown on no player's map but its own
    /// player's (and the DM's).
    #[serde(default = "yes")]
    pub hide_invisible: bool,
    /// Fog, magical darkness and the dark hide what is in them: on the
    /// players' maps, and for attacks and spells (see [`crate::sight`]).
    #[serde(default = "yes")]
    pub sight_matters: bool,
    /// A spell with a costly material component needs it in the caster's
    /// inventory, and one the spell consumes is used up.
    #[serde(default = "yes")]
    pub costly_components: bool,
    /// A spell with a somatic or material component needs a free hand, and
    /// a material one a component pouch or a focus (see [`crate::scrolls`]).
    #[serde(default = "yes")]
    pub spell_components: bool,
    /// Who could counter a spell is told which spell it is.
    #[serde(default = "yes")]
    pub counter_names_spell: bool,
    /// The DM picks the creatures a player's spell or item calls.
    #[serde(default)]
    pub dm_picks_called: bool,
    /// House rule for critical hits: the damage is rolled as normal, and
    /// the extra dice are added at their maximum instead of rolled.
    #[serde(default)]
    pub crit_max_dice: bool,
    /// The SRD's variant encumbrance: past 5 times Strength in pounds
    /// a character is slower; past 10 times, slower still and at a
    /// disadvantage. Off: only past the carrying capacity.
    #[serde(default)]
    pub variant_encumbrance: bool,
    /// Players may roll their own dice at the table (typed in)
    /// instead of the DM's app rolling for them.
    #[serde(default)]
    pub players_roll_own_dice: bool,
    /// Scenes for characters without their own (see [`crate::scenes`]).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub death_scenes: crate::scenes::DeathScenes,
    /// The DM looks over each scene before it is sent.
    #[serde(default = "yes")]
    pub death_scenes_ask: bool,
    /// Offers of a second chance the DM keeps to use again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub second_chances: Vec<crate::scenes::SecondChance>,
    /// Join code players must enter in their app.
    #[serde(default)]
    pub join_code: String,
    /// Code required for `/api/dm/*` calls (remote DM tools). Empty = refuse all.
    #[serde(default)]
    pub dm_code: String,
    #[serde(default = "default_port")]
    pub port: u16,
    /// When off (the default) a player's app shows only the character the DM
    /// assigned to that device; when on, unassigned players may pick one.
    #[serde(default)]
    pub players_choose_character: bool,
    /// A session is being played right now. While off, players may build and
    /// upload their own character; while on, new characters come from the DM.
    #[serde(default)]
    pub game_live: bool,
    /// Players may pick options their character doesn't qualify for
    /// (a feat above their level, a spell they can't cast yet...). The DM
    /// can always; this opens it to every player. See also the
    /// per-character `allow_rule_breaks`.
    #[serde(default)]
    pub allow_rule_breaks: bool,
    /// Level that player-made characters start at.
    #[serde(default = "default_start_level")]
    pub player_start_level: u32,
    /// Players may walk their own token on the map (on their turn, in a fight).
    #[serde(default = "yes")]
    pub players_move_tokens: bool,
    /// How far a player may walk a token in one go, in feet (0 = their speed).
    #[serde(default)]
    pub player_move_limit: u32,
    /// A character has one action and one bonus action a turn, on their own
    /// turn; an action out of turn is a readied one and uses their reaction
    /// (off = the DM referees it).
    #[serde(default = "yes")]
    pub count_actions: bool,
    /// Attacks and spells players make from their app change the target's
    /// hit points straight away (off = they only roll; the DM applies it).
    #[serde(default = "yes")]
    pub players_apply_damage: bool,
    /// Attacks and spells must be in reach or range with a clear line, and
    /// a turn's movement is limited by speed (off = the DM referees it).
    #[serde(default = "yes")]
    pub enforce_range: bool,
    /// Content packs left out of this campaign, by pack id ("homebrew/XGE").
    /// Players can still build with them; the DM app flags a character in
    /// this campaign that uses something from one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub excluded_packs: Vec<String>,
    /// Packs off until a campaign turns them on (`campaign_off`) that this
    /// one turned on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub included_packs: Vec<String>,
    /// How tokens look on the map: pictures in a round frame (the default),
    /// pictures seen from above, or the figures the app draws.
    #[serde(default)]
    pub token_style: TokenStyle,
    /// A character or creature with a painted 3D model stands on the map as
    /// that miniature, in place of its picture.
    #[serde(default = "yes")]
    pub model_tokens: bool,
    /// Players may whisper in the game.
    #[serde(default = "yes")]
    pub whispers: bool,
    /// By how much a passive Perception must beat a whisper's Stealth roll to
    /// hear the words (meeting it, only that someone whispers).
    #[serde(default = "default_whisper_words")]
    pub whisper_words: i32,
    /// How far (feet) a whisper carries, when both stand on the map.
    #[serde(default = "default_whisper_feet")]
    pub whisper_feet: u32,
}

fn default_whisper_words() -> i32 {
    5
}

fn default_whisper_feet() -> u32 {
    30
}

/// How tokens look on the map. A creature with no picture of the kind
/// wanted uses the other kind; one with none at all is a drawn figure.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TokenStyle {
    #[default]
    Circle,
    TopDown,
    Figures,
}

impl TokenStyle {
    pub const ALL: [TokenStyle; 3] = [TokenStyle::Circle, TokenStyle::TopDown, TokenStyle::Figures];

    pub fn label(self) -> &'static str {
        match self {
            TokenStyle::Circle => "Circle pictures",
            TokenStyle::TopDown => "Top-down pictures",
            TokenStyle::Figures => "Drawn figures",
        }
    }
}

fn standard_magic() -> String {
    "standard".into()
}

fn default_start_level() -> u32 {
    1
}

fn default_port() -> u16 {
    8420
}

impl Default for CampaignSettings {
    fn default() -> Self {
        Self {
            count_actions: true,
            spell_areas_hurt: true,
            hide_invisible: true,
            sight_matters: true,
            spell_components: true,
            counter_names_spell: true,
            costly_components: true,
            distance_rule: DistanceRule::Chebyshev,
            show_monster_hp_to_players: false,
            hide_death_saves: false,
            renown: false,
            train_to_level: false,
            magic: standard_magic(),
            loyalty: false,
            rest_variant: String::new(),
            initiative_score: false,
            massive_damage: false,
            flanking: false,
            push_collisions: false,
            opportunity_attacks: true,
            dm_picks_called: false,
            crit_max_dice: false,
            variant_encumbrance: false,
            players_roll_own_dice: false,
            death_scenes: Default::default(),
            death_scenes_ask: true,
            second_chances: Vec::new(),
            join_code: String::new(),
            dm_code: String::new(),
            port: 8420,
            players_choose_character: false,
            game_live: false,
            allow_rule_breaks: false,
            player_start_level: 1,
            players_move_tokens: true,
            model_tokens: true,
            whispers: true,
            whisper_words: 5,
            whisper_feet: 30,
            player_move_limit: 0,
            players_apply_damage: true,
            enforce_range: true,
            excluded_packs: Vec::new(),
            included_packs: Vec::new(),
            token_style: TokenStyle::Circle,
        }
    }
}

/// A player's phone or PC that registered with the server. The id is made up
/// by the app on first run and never changes; the name is what the player
/// typed, so the DM knows whose device it is.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Device {
    pub id: String,
    pub name: String,
    /// Character id the DM assigned (or the player claimed); empty = none yet.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub character: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub last_seen: String,
    /// Id of the character this device's player built themselves (they may
    /// rebuild that one between sessions).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub made: String,
    /// Every character this device's player built in this campaign, oldest
    /// first (`made` is the latest). They may switch between these and
    /// rebuild them between sessions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub made_all: Vec<String>,
    /// Ability scores the server rolled for this player (4d6 drop lowest, six times).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rolled: Vec<i32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Campaign {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub created: String,
    #[serde(default)]
    pub saved: String,
    #[serde(default)]
    pub settings: CampaignSettings,
    #[serde(default)]
    pub encounter: Encounter,
    /// Encounters prepared for later, in the DM's order. Players never see them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub future: Vec<Encounter>,
    #[serde(default)]
    pub map: MapState,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub log: Vec<LogEntry>,
    /// What happened at the table, newest last (the last few hundred lines).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub table: Vec<TableEntry>,
    /// Notes from before there were sessions (`sessions::notes_to_session`
    /// moves them into the first one).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    /// What the setting knows the campaign by: its save folder's name when it
    /// was first played there. It stays when the campaign is renamed.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub key: String,
    /// The folder of its recorded sessions and their transcripts, under the
    /// DM app's `recordings/`: named once, so it stays when the campaign is
    /// renamed. Empty until something is recorded.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub recordings: String,
    /// Each session's prep and notes, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sessions: Vec<crate::sessions::Session>,
    /// The campaign's own files on the setting's entries, and its own entries.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<crate::campaign_files::CampaignFile>,
    /// What happened in a campaign without a setting; with one, its events
    /// are on the setting's timeline.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<crate::setting::TimelineEvent>,
    /// The campaign's sound (a session's music, scenes), relative to its save
    /// folder (`audio/tavern.mp3`); the notes can link one as `[[audio:Tavern]]`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub audio: Vec<crate::audio::Track>,
    /// In-game calendar / clock, free text.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub game_time: String,
    /// The setting this campaign is played in: a folder under `campaigns/`
    /// (see `crate::setting`). Empty: none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub setting: String,
    /// Today, in the setting's calendar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<crate::setting::GameDate>,
    /// NPCs travelling with the party: their loyalty, by entity id (DM only).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub loyalty: BTreeMap<String, crate::loyalty::Loyalty>,
    /// Property the party owns, with its upkeep (see `crate::downtime`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub properties: Vec<crate::downtime::Property>,
    /// The day's weather (see `crate::weather`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weather: Option<crate::weather::Weather>,
    /// Setting entities and events this campaign's players have learned of.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub revealed: Vec<String>,
    /// Creatures made from the text of a spell or item, by those that were
    /// called: kept with the campaign, not in any pack.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub called: Vec<super::Creature>,
    /// The party's sidekicks (see [`crate::sidekicks`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sidekicks: Vec<crate::sidekicks::Sidekick>,
    /// What players called that waits for the DM to pick the creatures.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub calls: Vec<crate::companions::PendingCall>,
    /// Player devices that have joined, and which character each one plays.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub devices: Vec<Device>,
    /// Scenes waiting for the DM, and letters on their way to players.
    #[serde(default, skip_serializing_if = "crate::scenes::Desk::is_empty")]
    pub desk: crate::scenes::Desk,
    /// Rolls the DM asked players for, with what came of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub asks: Vec<crate::asks::RollAsk>,
    /// Messages between players and the DM, and whispers.
    #[serde(default, skip_serializing_if = "crate::messages::Post::is_empty")]
    pub post: crate::messages::Post,
    /// The modules it is running, with the DM's place and notes in them (see
    /// `crate::modules`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modules: Vec<crate::modules::Running>,
    /// The DM's book of the campaign, in `guide/` (see `crate::guide`).
    #[serde(skip)]
    pub guide: crate::guide::Guide,
    /// The other maps of the campaign (the one in play is `map`). Each is a
    /// file in `maps/`.
    #[serde(skip)]
    pub maps: Vec<MapState>,
    /// Characters live in their own files; kept here in memory.
    #[serde(skip)]
    pub characters: Vec<super::Character>,
    /// The characters in this campaign, by id: files in the shared roster
    /// folder (`characters/<id>.toml` beside `saves/`), which other campaigns
    /// may use too. `None` in a save from before the roster, whose characters
    /// are in its own `characters/` folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roster: Option<Vec<String>>,
    /// The DM's own downtime activities and their tables (see `crate::downtime`).
    #[serde(default, skip_serializing_if = "crate::downtime::Downtime::is_empty")]
    pub downtime: crate::downtime::Downtime,
    /// The DM's own traps and hazards for this campaign (see `crate::traps`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub traps: Vec<crate::traps::Trap>,
    /// Rivals worked on between adventures (see `crate::downtime`; DM only).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rivals: Vec<crate::downtime::Rival>,
}

impl Campaign {
    pub fn new(name: impl Into<String>) -> Self {
        let now = chrono::Local::now().to_rfc3339();
        // a new campaign keeps its characters in the roster from the start
        Self { name: name.into(), created: now.clone(), saved: now, roster: Some(Vec::new()), ..Default::default() }
    }
    pub fn log(&mut self, text: impl Into<String>) {
        self.log.push(LogEntry { time: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(), text: text.into() });
    }
    /// Tell the whole table something (also kept in the DM's log).
    pub fn say(&mut self, who: &str, text: impl Into<String>, kind: &str) {
        self.say_both(who, text.into(), String::new(), kind);
    }
    /// Tell the table `text`, and the DM (in the log too) `dm_text`.
    pub fn say_both(&mut self, who: &str, text: String, dm_text: String, kind: &str) {
        let seq = self.table.last().map(|e| e.seq + 1).unwrap_or(1);
        let full = if dm_text.is_empty() { &text } else { &dm_text };
        self.log(if who.is_empty() { full.clone() } else { format!("{who}: {full}") });
        self.table.push(TableEntry { seq, time: chrono::Local::now().format("%H:%M").to_string(), who: who.to_string(), text, kind: kind.to_string(), dm_text });
        if self.table.len() > 300 {
            let cut = self.table.len() - 300;
            self.table.drain(..cut);
        }
    }
    pub fn character(&self, id: &str) -> Option<&super::Character> {
        self.characters.iter().find(|c| c.id == id)
    }
    pub fn character_mut(&mut self, id: &str) -> Option<&mut super::Character> {
        self.characters.iter_mut().find(|c| c.id == id)
    }

    /// Give a character a new id, and everything in the campaign that names
    /// it: the devices that play or made it, and its place in the encounter.
    pub fn rename_character(&mut self, old: &str, new: &str) {
        for c in self.characters.iter_mut().filter(|c| c.id == old) {
            c.id = new.to_string();
        }
        for d in &mut self.devices {
            if d.character == old {
                d.character = new.to_string();
            }
            if d.made == old {
                d.made = new.to_string();
            }
            for m in d.made_all.iter_mut().filter(|m| *m == old) {
                *m = new.to_string();
            }
        }
        let at_desk = self.desk.letters.iter_mut().map(|l| &mut l.character).chain(self.desk.waiting.iter_mut().map(|s| &mut s.character));
        let shared = self.files.iter_mut().filter_map(|f| f.shared.as_mut()?.to.as_mut()).flatten();
        let at_desk = at_desk.chain(self.asks.iter_mut().map(|a| &mut a.character)).chain(shared);
        for c in at_desk.filter(|c| *c == old) {
            *c = new.to_string();
        }
        for c in &mut self.encounter.combatants {
            if let CombatantKind::Pc { id } = &mut c.kind {
                if id == old {
                    *id = new.to_string();
                }
            }
        }
    }

    pub fn device(&self, id: &str) -> Option<&Device> {
        self.devices.iter().find(|d| d.id == id)
    }

    /// Add the device or update its name. Returns true when something the DM
    /// would notice changed (new device or new name).
    pub fn register_device(&mut self, id: &str, name: &str) -> bool {
        let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        if let Some(d) = self.devices.iter_mut().find(|d| d.id == id) {
            d.last_seen = now;
            if d.name != name {
                let old = std::mem::replace(&mut d.name, name.to_string());
                self.log(format!("player device '{old}' is now called '{name}'"));
                return true;
            }
            return false;
        }
        self.devices.push(Device { id: id.to_string(), name: name.to_string(), character: String::new(), last_seen: now, ..Default::default() });
        self.log(format!("player device '{name}' joined"));
        true
    }

    /// The character a device plays, if it is assigned one that still exists.
    /// True when this device's player built the character themselves.
    pub fn device_made(&self, device_id: &str, character_id: &str) -> bool {
        self.device(device_id).map(|d| !character_id.is_empty() && (d.made == character_id || d.made_all.iter().any(|m| m == character_id))).unwrap_or(false)
    }

    /// The characters that belong to this device's player: the ones they
    /// built, the ones whose `player` is their name (made for them by the DM)
    /// and the one they play now, in campaign order.
    pub fn device_characters(&self, device_id: &str) -> Vec<&super::Character> {
        let Some(d) = self.device(device_id) else { return Vec::new() };
        let name = d.name.trim();
        self.characters
            .iter()
            .filter(|c| c.id == d.character || self.device_made(device_id, &c.id) || (!name.is_empty() && c.player.trim().eq_ignore_ascii_case(name)))
            .collect()
    }

    pub fn device_character(&self, device_id: &str) -> Option<&super::Character> {
        let d = self.device(device_id)?;
        if d.character.is_empty() {
            return None;
        }
        self.character(&d.character)
    }

    /// Give a device a character (`None` takes it away). Fills in the
    /// character's player name when it is blank. Returns false when the
    /// device or the character does not exist.
    pub fn assign_device(&mut self, device_id: &str, character: Option<&str>) -> bool {
        let Some(i) = self.devices.iter().position(|d| d.id == device_id) else { return false };
        let dev_name = self.devices[i].name.clone();
        let live = self.settings.game_live;
        match character {
            Some(cid) => {
                let Some(ch) = self.character_mut(cid) else { return false };
                if ch.player.trim().is_empty() {
                    ch.player = dev_name.clone();
                }
                let ch_name = ch.name.clone();
                // given out while the game runs: locked like the others
                if live && !ch.played {
                    ch.locked = true;
                    ch.played = true;
                }
                self.devices[i].character = cid.to_string();
                self.log(format!("'{dev_name}' now plays {ch_name}"));
            }
            None => {
                self.devices[i].character.clear();
                self.log(format!("'{dev_name}' has no character assigned"));
            }
        }
        true
    }

    /// Assign every unassigned device whose name matches a character's
    /// `player` field (case-insensitive) or the character's name. Returns
    /// how many were assigned.
    pub fn auto_assign_devices(&mut self) -> usize {
        let mut pairs = Vec::new();
        for d in self.devices.iter().filter(|d| d.character.is_empty() || self.character(&d.character).is_none()) {
            let n = d.name.trim().to_lowercase();
            let taken = |cid: &str| self.devices.iter().any(|o| o.character == cid) || pairs.iter().any(|(_, c): &(String, String)| c == cid);
            if let Some(ch) = self.characters.iter().find(|c| (c.player.trim().to_lowercase() == n || c.name.trim().to_lowercase() == n) && !taken(&c.id)) {
                pairs.push((d.id.clone(), ch.id.clone()));
            }
        }
        for (d, c) in &pairs {
            self.assign_device(d, Some(c));
        }
        pairs.len()
    }

    /// An id no other map uses, made from the name.
    pub fn unique_map_id(&self, name: &str) -> String {
        let base = super::Character::slug(name);
        let base = if base.is_empty() { "map".to_string() } else { base };
        let taken = |id: &str| self.map.id == id || self.maps.iter().any(|m| m.id == id);
        if !taken(&base) {
            return base;
        }
        (2..).map(|n| format!("{base}_{n}")).find(|id| !taken(id)).unwrap()
    }

    /// Put a new map on the shelf. Returns its id.
    pub fn add_map(&mut self, mut map: MapState) -> String {
        map.normalize();
        if self.map.id.is_empty() {
            self.map.id = self.unique_map_id(&self.map.name.clone());
        }
        map.id = self.unique_map_id(&map.name);
        let id = map.id.clone();
        self.maps.push(map);
        id
    }

    /// Move the game to another map. The creatures on the current map stay
    /// behind with it, the ones prepared on the new map come out, and the
    /// player characters arrive at its starting point.
    pub fn switch_map(&mut self, id: &str, size_squares: impl Fn(&str) -> u32) -> bool {
        let Some(i) = self.maps.iter().position(|m| m.id == id) else { return false };
        if self.map.id.is_empty() {
            self.map.id = self.unique_map_id(&self.map.name.clone());
        }
        self.encounter.end();
        let (pcs, others): (Vec<Combatant>, Vec<Combatant>) = std::mem::take(&mut self.encounter.combatants).into_iter().partition(|c| c.with_party());
        self.map.parked = others;
        // what surrounds a character goes along with them
        let with_us: Vec<_> = self.map.lasting.iter().filter(|l| l.follows && pcs.iter().any(|c| c.id == l.by)).cloned().collect();
        self.map.lasting.retain(|l| !with_us.contains(l));
        std::mem::swap(&mut self.map, &mut self.maps[i]);
        self.map.lasting.extend(with_us);
        self.encounter.combatants = pcs;
        self.encounter.combatants.append(&mut self.map.parked);
        for c in self.encounter.combatants.iter_mut().filter(|c| c.with_party()) {
            c.pos = None;
            if let Some(s) = c.summoned.as_mut() {
                s.follows = true;
            }
        }
        self.place_party(size_squares);
        let name = self.map.name.clone();
        self.log(format!("the party moves to '{name}'"));
        true
    }

    /// Stand every player character without a position near the map's
    /// starting point (or its middle), on open squares.
    pub fn place_party(&mut self, size_squares: impl Fn(&str) -> u32) {
        let start = self.map.start.unwrap_or(Pos::new(self.map.width as i32 / 2, self.map.height as i32 / 2));
        let mut taken: Vec<Pos> = self.encounter.combatants.iter().filter_map(|c| c.pos).collect();
        let mut spots = Vec::new();
        for r in 0..(self.map.width.max(self.map.height) as i32) {
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx.abs().max(dy.abs()) == r {
                        spots.push(Pos::new(start.x + dx, start.y + dy));
                    }
                }
            }
        }
        for c in self.encounter.combatants.iter_mut().filter(|c| c.pos.is_none() && matches!(c.kind, CombatantKind::Pc { .. })) {
            let side = size_squares(&c.size).max(1) as i32;
            let free = spots.iter().find(|p| {
                !taken.contains(p) && (0..side).all(|dy| (0..side).all(|dx| !self.map.solid(p.x + dx, p.y + dy)))
                    // reachable from the start without crossing rock: same open area
                    && crate::vision::find_path(&self.map, start, **p, 1, 12).is_some()
            });
            if let Some(p) = free.or(spots.first()) {
                c.pos = Some(*p);
                taken.push(*p);
            }
        }
    }

    pub fn forget_device(&mut self, device_id: &str) -> bool {
        let before = self.devices.len();
        self.devices.retain(|d| d.id != device_id);
        self.devices.len() != before
    }
}

/// A failed save Legendary Resistance can turn into a success: how the
/// creature was before it, and what a made save does instead.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LegendaryOffer {
    /// What it saved against, for the DM.
    pub source: String,
    pub hp: i32,
    pub temp_hp: i32,
    pub conditions: Vec<String>,
    /// Where it stood, before it was pushed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pos: Option<Pos>,
    /// The spell id whose hold a failed save left on it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hold: String,
    /// What the save was against, to land as made.
    pub effect: crate::asks::AskEffect,
    /// Not a success for the asking but a new roll: the save's ability and
    /// DC (a sidekick's feature).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub again: Option<(String, i32)>,
}
