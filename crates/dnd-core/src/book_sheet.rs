//! A book's own character sheet, for printing. A pack (a book) keeps it in a
//! `sheet/` folder: a picture of each page with the boxes empty, and a
//! `.toml` file saying what is written where:
//!
//! ```toml
//! name = "The Moth Book sheet"
//!
//! [[pages]]
//! picture = "page1.png"
//! boxes = [
//!   { show = "name", at = [148, 380, 248, 10] },
//!   { show = "save.str.mark", at = [28, 78, 15, 15] },
//!   { show = "attack.*.name", at = [141, 0, 94, 12], rows = [492, 510, 528] },
//! ]
//! ```
//!
//! `at` is left, top, width and height in points (72 to the inch) on a US
//! Letter page, 612 by 792. `rows` repeats a box at other tops, with `*`
//! counting 1, 2, 3... Text is made smaller to fit its box (`size` is the
//! largest, `min` the smallest); what still doesn't fit goes on a page at the
//! end. What `show` can be is in docs/CONTENT_FORMAT.md.

use crate::export::{features_by_level, level_heading};
use crate::expr::fmt_bonus;
use crate::library::Library;
use crate::model::{Character, Spell};
use crate::sheet::{FeatureLine, Sheet};
use serde::Deserialize;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// The folder of a pack that holds its character sheet.
pub const SHEET_FOLDER: &str = "sheet";

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct BookSheet {
    pub name: String,
    pub pages: Vec<Page>,
    /// Where its files are, and the book (pack) it came from; filled when loaded.
    #[serde(skip)]
    pub dir: PathBuf,
    #[serde(skip)]
    pub book: String,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct Page {
    /// The page with its boxes empty, a picture beside the file.
    pub picture: String,
    #[serde(default)]
    pub boxes: Vec<Slot>,
}

/// One box on the page and what goes in it.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct Slot {
    pub show: String,
    /// Left, top, width, height, in points.
    pub at: [f32; 4],
    /// The same box again at each of these tops.
    #[serde(default)]
    pub rows: Vec<f32>,
    /// The largest and smallest the text is printed, in points.
    #[serde(default)]
    pub size: Option<f32>,
    #[serde(default)]
    pub min: Option<f32>,
    /// Text in the middle of the box instead of at its left.
    #[serde(default)]
    pub center: bool,
    /// One line of text that may run on to a second, at the foot of the box.
    #[serde(default)]
    pub wrap: bool,
    /// A mark drawn round what is printed there, not over it.
    #[serde(default)]
    pub ring: bool,
}

/// What a box holds.
enum Value {
    /// One line.
    Line(String),
    /// Paragraphs, as HTML; when the box is too small, first a
    /// `<span class="rest">` in one is left out, then its `<span class="more">`.
    Text(Vec<String>),
    /// A circle to fill in: empty, filled, or filled twice (expertise).
    Mark(u32),
    Picture,
}

/// The sheets in a pack's `sheet/` folder, and a warning for each file that
/// can't be used.
pub fn load_folder(dir: &Path, book: &str) -> (Vec<BookSheet>, Vec<String>) {
    let (mut out, mut warnings) = (Vec::new(), Vec::new());
    let Ok(rd) = std::fs::read_dir(dir) else { return (out, warnings) };
    let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml")).collect();
    files.sort();
    for f in files {
        let read = std::fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|t| toml::from_str::<BookSheet>(&t).map_err(|e| e.to_string()));
        match read {
            Ok(mut b) => {
                b.dir = dir.to_path_buf();
                b.book = book.to_string();
                for p in &b.pages {
                    if !beside(&p.picture) || !dir.join(&p.picture).is_file() {
                        warnings.push(format!("{}: no picture {}", f.display(), p.picture));
                    }
                }
                warnings.extend(b.unknown().into_iter().map(|s| format!("{}: nothing called '{s}' to show", f.display())));
                out.push(b);
            }
            Err(e) => warnings.push(format!("{}: {e}", f.display())),
        }
    }
    (out, warnings)
}

/// A picture is a file beside the sheet's own, never a path to somewhere else.
fn beside(picture: &str) -> bool {
    !picture.is_empty() && !picture.contains(['/', '\\', ':'])
}

impl BookSheet {
    /// The `show`s that mean nothing.
    fn unknown(&self) -> Vec<String> {
        let (s, lib) = (Sheet::default(), Library::new());
        let w = Writer::new(&s, None, &lib, self);
        self.boxes().filter(|b| w.value(&b.show.replace('*', "1")).is_none()).map(|b| b.show.clone()).collect()
    }

    fn boxes(&self) -> impl Iterator<Item = &Slot> {
        self.pages.iter().flat_map(|p| &p.boxes)
    }

    /// How many rows the boxes starting with `what` have ("spell.", "attack.").
    fn rows(&self, what: &str) -> usize {
        self.boxes().filter(|b| b.show.starts_with(what)).map(|b| b.rows.len().max(1)).max().unwrap_or(0)
    }

    /// The setting features with a box of their own ("Dark Bargain"), and how
    /// many boxes each has (0: one box for all of them).
    fn settings(&self) -> Vec<(String, usize)> {
        let mut out: Vec<(String, usize)> = Vec::new();
        for b in self.boxes() {
            let Some(what) = b.show.strip_prefix("setting.") else { continue };
            let (name, n) = numbered(what);
            let n = if n.is_some() && !b.rows.is_empty() { b.rows.len() } else { n.unwrap_or(0) };
            match out.iter_mut().find(|(x, _)| x.eq_ignore_ascii_case(name)) {
                Some((_, have)) => *have = n.max(*have),
                None => out.push((name.to_string(), n)),
            }
        }
        out
    }
}

/// "Dark Bargain.2" is the second Dark Bargain.
fn numbered(what: &str) -> (&str, Option<usize>) {
    match what.rsplit_once('.') {
        Some((name, "*")) => (name, Some(1)),
        Some((name, n)) => match n.parse() {
            Ok(n) => (name, Some(n)),
            Err(_) => (what, None),
        },
        None => (what, None),
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Written text as paragraphs, the first with a heading in front; nothing
/// when there is no text.
fn paragraphs(title: &str, text: &str) -> Vec<String> {
    let head = if title.is_empty() { String::new() } else { format!("<b>{}.</b> ", esc(title)) };
    text.trim().split("\n\n").map(str::trim).filter(|p| !p.is_empty()).enumerate().map(|(i, p)| format!("<p>{}{}</p>", if i == 0 { head.as_str() } else { "" }, esc(p).replace('\n', "<br>"))).collect()
}

/// A feature with its whole text, or only its name when it has none.
fn in_full(f: &FeatureLine) -> Vec<String> {
    let v = paragraphs(&f.name, &f.description);
    if v.is_empty() {
        vec![format!("<p><b>{}</b></p>", esc(&f.name))]
    } else {
        v
    }
}

struct Writer<'a> {
    s: &'a Sheet,
    ch: Option<&'a Character>,
    lib: &'a Library,
    spells: Vec<&'a Spell>,
    /// Name, bonus or DC, damage, notes.
    attacks: Vec<[String; 4]>,
    /// The kinds of setting feature that have their own boxes.
    settings: Vec<(String, usize)>,
}

impl<'a> Writer<'a> {
    fn new(s: &'a Sheet, ch: Option<&'a Character>, lib: &'a Library, sheet: &BookSheet) -> Self {
        Writer { s, ch, lib, spells: ready_spells(s, lib), attacks: attacks(s, lib), settings: sheet.settings() }
    }

    /// The character's setting features of this kind, each with the features
    /// it is made of (a Dark Bargain, then its gifts and its price).
    fn setting(&self, kind: &str) -> Vec<Vec<&'a FeatureLine>> {
        let all: Vec<&FeatureLine> = self.s.features.iter().filter(|f| f.source.eq_ignore_ascii_case(kind) && !f.answered_choice()).collect();
        // the player app isn't sent the list of setting features: there it goes by the character's ids
        let whole = |f: &FeatureLine| {
            let id = Character::slug(&f.name);
            self.lib.setting_features.values().any(|x| x.name == f.name) || self.ch.is_some_and(|c| c.setting_features.contains(&id))
        };
        if !all.iter().any(|f| whole(f)) {
            return all.into_iter().map(|f| vec![f]).collect();
        }
        let mut out: Vec<Vec<&FeatureLine>> = Vec::new();
        for f in all {
            match out.last_mut().filter(|_| !whole(f)) {
                Some(one) => one.push(f),
                None => out.push(vec![f]),
            }
        }
        out
    }

    /// Where a feature's box is: "species", "feats", "class", "setting" (it has
    /// its own) or "other".
    fn place(&self, f: &FeatureLine) -> &'static str {
        if self.settings.iter().any(|(n, _)| n.eq_ignore_ascii_case(&f.source)) {
            "setting"
        } else if !self.s.species.is_empty() && f.source == self.s.species {
            "species"
        } else if f.source == "Feat" {
            "feats"
        } else if f.source == self.s.background || self.s.class_line.contains(&f.source) || self.lib.subclasses.values().any(|x| x.name == f.source) {
            "class"
        } else {
            "other"
        }
    }

    fn features(&self, place: &str) -> Vec<String> {
        features_by_level(self.s)
            .into_iter()
            .filter(|f| self.place(f) == place)
            .map(|f| {
                let uses = f.uses.map(|u| format!(" ({u}/{})", if f.recharge.is_empty() { "rest".into() } else { f.recharge.replace('_', " ") })).unwrap_or_default();
                let about = f.short().split_whitespace().collect::<Vec<_>>().join(" ");
                let about = match about.split_once(". ") {
                    _ if about.is_empty() => String::new(),
                    Some((first, rest)) => format!("<span class=\"more\">. {}.<span class=\"rest\"> {}</span></span>", esc(first), esc(rest)),
                    None => format!("<span class=\"more\">. {}</span>", esc(&about)),
                };
                // the background's are among the class's, so say whose they are
                let from = if !f.source.is_empty() && f.source == self.s.background { format!(" ({})", f.source) } else { String::new() };
                format!("<p><b>{}</b>{}{about}</p>", esc(&f.name), esc(&(from + &uses)))
            })
            .collect()
    }

    fn shield(&self) -> bool {
        // a Shield +1 is a shield by its kind, taken from the shield it is made from
        self.s.inventory.iter().filter(|i| i.equipped && !i.hidden).any(|i| i.kind == "shield" || self.lib.items.get(&i.item).and_then(|x| x.armor.as_ref()).is_some_and(|a| a.category == "shield"))
    }

    /// Slots of a spell level, and how many are spent (pact magic's with them).
    fn slots(&self, level: usize) -> (u32, u32) {
        let at = |v: &[u32]| level.checked_sub(1).and_then(|i| v.get(i)).copied().unwrap_or(0);
        let (mut total, mut used) = (at(&self.s.spell_slots), at(&self.s.spell_slots_used));
        if let Some((n, _)) = self.s.pact_slots.filter(|(_, l)| *l as usize == level) {
            total += n;
            used += self.ch.map(|c| c.spells.pact_slots_used).unwrap_or(0).min(n);
        }
        (total, used.min(total))
    }

    fn dice(&self, spent: bool) -> String {
        let of = |d: &String, n: u32| if spent { self.s.hit_dice_used.get(d).copied().unwrap_or(0) } else { n };
        self.s.hit_dice.iter().map(|(d, n)| (d, of(d, *n))).filter(|(_, n)| *n > 0).map(|(d, n)| format!("{n}{d}")).collect::<Vec<_>>().join(" + ")
    }

    fn classes(&self, sub: bool) -> String {
        let Some(ch) = self.ch else { return if sub { String::new() } else { self.s.class_line.clone() } };
        let several = ch.classes.len() > 1;
        ch.classes
            .iter()
            .filter_map(|c| {
                if sub {
                    let id = c.subclass.as_ref()?;
                    return Some(self.lib.subclasses.get(id).map(|x| x.name.clone()).unwrap_or_else(|| capital(&id.replace('_', " "))));
                }
                let name = self.lib.classes.get(&c.class).map(|x| x.name.clone()).unwrap_or_else(|| capital(&c.class));
                Some(if several { format!("{name} {}", c.level) } else { name })
            })
            .collect::<Vec<_>>()
            .join(" / ")
    }

    fn fate(&self, what: &str) -> Option<Value> {
        let fate = self.ch.and_then(|c| c.fate.as_ref()).filter(|f| !f.thread.is_empty());
        let fw = &self.lib.fateweaving;
        let thread = fate.and_then(|f| fw.thread(&f.thread));
        Some(match what {
            "thread" => Value::Line(thread.map(|t| t.name.clone()).or(fate.map(|f| capital(&f.thread.replace('_', " ")))).unwrap_or_default()),
            // what the player knows: never the touchpoints
            "notes" => {
                let mut v = thread.map(|t| paragraphs("Goal", &t.goal)).unwrap_or_default();
                v.extend(fate.map(|f| paragraphs("Your story", &f.personalization)).unwrap_or_default());
                v.extend(thread.map(|t| paragraphs("Call to adventure", &t.call_to_adventure)).unwrap_or_default());
                Value::Text(v)
            }
            "rewards" => {
                let Some(f) = fate else { return Some(Value::Text(Vec::new())) };
                let mut now: Vec<String> = Vec::new();
                if f.twists > 0 {
                    now.push(format!("Twists of Fate to spend: {}", f.twists));
                }
                if !f.ability.is_empty() {
                    now.push(format!("ability raised: {}", f.ability.to_uppercase()));
                }
                if !f.feat.is_empty() {
                    now.push(format!("feat: {}", self.lib.feats.get(&f.feat).map(|x| x.name.clone()).unwrap_or_else(|| f.feat.replace('_', " "))));
                }
                // first, so it is never what doesn't fit
                let mut v = paragraphs("", &capital(&now.join("; ")));
                for id in &f.done {
                    v.extend(match fw.stage(id) {
                        Some(st) => paragraphs(&st.name, if st.reward_text.is_empty() { "Reached." } else { &st.reward_text }),
                        None => paragraphs(&capital(id), "Reached."),
                    });
                }
                Value::Text(v)
            }
            _ => return None,
        })
    }

    /// What a box shows; `None` when there is no such thing.
    fn value(&self, show: &str) -> Option<Value> {
        let s = self.s;
        let line = |t: &str| Some(Value::Line(t.to_string()));
        let num = |n: i64| Some(Value::Line(n.to_string()));
        let mark = |on: bool| Some(Value::Mark(on as u32));
        let written = |f: fn(&Character) -> &String| self.ch.map(|c| f(c).clone()).unwrap_or_default();
        let parts: Vec<&str> = show.split('.').collect();
        let nth = |t: &str| t.parse::<usize>().ok().filter(|n| *n > 0);
        match parts.as_slice() {
            ["name"] => line(&s.name),
            ["player"] => line(&s.player),
            ["species"] => line(&s.species),
            ["background"] => line(&s.background),
            ["class"] => line(&self.classes(false)),
            ["subclass"] => line(&self.classes(true)),
            ["alignment"] => line(&s.alignment),
            ["size"] => line(&capital(&s.size)),
            ["level"] => num(s.level as i64),
            ["xp"] => num(s.xp as i64),
            ["speed"] => num(s.speed as i64),
            ["proficiency"] => line(&fmt_bonus(s.proficiency_bonus as i64)),
            ["initiative"] => line(&fmt_bonus(s.initiative as i64)),
            ["inspiration"] => mark(s.inspiration),
            ["portrait"] => Some(Value::Picture),
            ["ac"] => num(s.ac as i64),
            ["shield"] => mark(self.shield()),
            ["hp"] => num(s.hp_current as i64),
            ["hp", "max"] => num(s.hp_max as i64),
            ["hp", "temp"] => line(&if s.hp_temp > 0 { s.hp_temp.to_string() } else { String::new() }),
            ["hit_dice", "max"] => line(&self.dice(false)),
            ["hit_dice", "spent"] => line(&self.dice(true)),
            ["death", "success", n] => mark(s.death_saves.successes as usize >= nth(n)?),
            ["death", "fail", n] => mark(s.death_saves.failures as usize >= nth(n)?),
            ["passive", "perception"] => num(s.passive_perception as i64),
            ["passive", "insight"] => num(s.passive_insight as i64),
            ["passive", "investigation"] => num(s.passive_investigation as i64),
            ["conditions"] => {
                let mut v: Vec<String> = s.conditions.iter().map(|c| capital(&c.replace('_', " "))).collect();
                if s.exhaustion > 0 {
                    v.push(format!("Exhaustion {}", s.exhaustion));
                }
                Some(Value::Text(paragraphs("", &v.join(", "))))
            }
            ["score", k] => num(s.abilities.get(k)? as i64),
            ["mod", k] => {
                let m = s.ability_mods.get(*k).copied().unwrap_or(crate::model::ability_mod(s.abilities.get(k)?));
                line(&fmt_bonus(m as i64))
            }
            ["save", k] => line(&fmt_bonus(s.saves.iter().find(|x| x.key == *k).map(|x| x.bonus).unwrap_or(0) as i64)),
            ["save", k, "mark"] => mark(s.saves.iter().any(|x| x.key == *k && x.proficient)),
            ["skill", k] => line(&s.skills.iter().find(|x| x.key == *k).map(|x| fmt_bonus(x.bonus as i64)).unwrap_or_default()),
            ["skill", k, "mark"] => Some(Value::Mark(s.skills.iter().find(|x| x.key == *k).map(|x| if x.expertise { 2 } else { x.proficient as u32 }).unwrap_or(0))),
            ["attack", n, part] => {
                let i = ["name", "bonus", "damage", "notes"].iter().position(|p| p == part)?;
                line(self.attacks.get(nth(n)? - 1).map(|a| a[i].as_str()).unwrap_or(""))
            }
            ["features", place @ ("species" | "class" | "feats" | "other")] => Some(Value::Text(self.features(place))),
            ["story"] => {
                let mut v = paragraphs("Personality", &written(|c| &c.personality));
                v.extend(paragraphs("Ideals", &written(|c| &c.ideals)));
                v.extend(paragraphs("Bonds", &written(|c| &c.bonds)));
                v.extend(paragraphs("Flaws", &written(|c| &c.flaws)));
                v.extend(paragraphs("", &written(|c| &c.backstory)));
                Some(Value::Text(v))
            }
            ["appearance"] => Some(Value::Text(paragraphs("", &written(|c| &c.appearance)))),
            // with what has no box of its own on this sheet
            ["notes"] => {
                let mut v = paragraphs("", &written(|c| &c.notes));
                v.extend(s.features.iter().filter(|f| self.place(f) == "other" && !f.answered_choice()).flat_map(in_full));
                Some(Value::Text(v))
            }
            ["languages"] => Some(list(&s.proficiencies.languages)),
            ["tools"] => Some(list(&s.proficiencies.tools)),
            ["weapons"] => Some(list(&s.proficiencies.weapons)),
            ["armor", k @ ("light" | "medium" | "heavy" | "shield")] => mark(s.proficiencies.armor.iter().any(|a| {
                let a = a.to_lowercase();
                a.starts_with(k) || (*k != "shield" && a.starts_with("all"))
            })),
            ["casting", k @ ("int" | "wis" | "cha")] => mark(s.spellcasting.iter().any(|b| b.ability == *k) || (s.spellcasting.is_empty() && s.granted_casting.iter().any(|g| g.ability == *k))),
            ["casting", part @ ("mod" | "dc" | "attack")] => {
                let all = s.spellcasting.iter().map(|b| (b.ability.as_str(), b.save_dc, b.attack_bonus));
                let granted = s.granted_casting.iter().filter(|_| s.spellcasting.is_empty()).map(|g| (g.ability.as_str(), g.save_dc, g.attack_bonus));
                let mut v: Vec<String> = Vec::new();
                for (k, dc, atk) in all.chain(granted) {
                    let t = match *part {
                        "mod" => fmt_bonus(s.ability_mods.get(k).copied().unwrap_or(0) as i64),
                        "dc" => dc.to_string(),
                        _ => fmt_bonus(atk as i64),
                    };
                    if !v.contains(&t) {
                        v.push(t);
                    }
                }
                line(&v.join(" / "))
            }
            ["slots", l] => {
                let (n, _) = self.slots(nth(l)?);
                line(&if n > 0 { n.to_string() } else { String::new() })
            }
            ["slots", l, n] => mark(self.slots(nth(l)?).1 as usize >= nth(n)?),
            ["spell", n, part] => {
                let sp = self.spells.get(nth(n)? - 1);
                let text = |f: &dyn Fn(&Spell) -> String| Some(Value::Line(sp.map(|x| f(x)).unwrap_or_default()));
                match *part {
                    "level" => text(&|x| if x.level == 0 { "C".into() } else { x.level.to_string() }),
                    "name" => text(&|x| x.name.clone()),
                    "time" => text(&|x| short_time(&x.casting_time)),
                    "range" => text(&|x| short_range(&x.range)),
                    "notes" => text(&spell_notes),
                    "concentration" => mark(sp.is_some_and(|x| x.concentration)),
                    "ritual" => mark(sp.is_some_and(|x| x.ritual)),
                    "material" => mark(sp.is_some_and(|x| x.components.split([',', ' ', '(']).any(|c| c == "M"))),
                    _ => None,
                }
            }
            ["coins", k] => {
                let c = &s.currency;
                num(match *k {
                    "cp" => c.cp,
                    "sp" => c.sp,
                    "ep" => c.ep,
                    "gp" => c.gp,
                    "pp" => c.pp,
                    _ => return None,
                } as i64)
            }
            ["equipment"] => {
                let v: Vec<String> = s.inventory.iter().filter(|i| !i.hidden).map(|i| if i.qty > 1 { format!("{} ×{}", i.name, i.qty) } else { i.name.clone() }).collect();
                Some(Value::Text(paragraphs("", &v.join(", "))))
            }
            ["attuned", n] => line(s.inventory.iter().filter(|i| i.attuned && !i.hidden).nth(nth(n)? - 1).map(|i| i.name.as_str()).unwrap_or("")),
            ["attuned", n, "mark"] => mark(s.inventory.iter().filter(|i| i.attuned && !i.hidden).count() >= nth(n)?),
            ["fate", what] => self.fate(what),
            ["setting", ..] => {
                let (kind, n) = numbered(show.strip_prefix("setting.")?);
                let all = self.setting(kind);
                let these: Vec<&FeatureLine> = match n {
                    Some(n) => all.into_iter().nth(n.checked_sub(1)?).unwrap_or_default(),
                    None => all.concat(),
                };
                Some(Value::Text(these.into_iter().flat_map(in_full).collect()))
            }
            _ => None,
        }
    }

    /// What has more entries than the sheet has rows: a title and its lines.
    fn left_over(&self, sheet: &BookSheet) -> Vec<(String, Vec<String>)> {
        let mut out = Vec::new();
        let rows = sheet.rows("attack.");
        if rows > 0 && self.attacks.len() > rows {
            out.push(("Weapons and cantrips".to_string(), self.attacks[rows..].iter().map(|a| format!("<p><b>{}</b> {}</p>", esc(&a[0]), esc(&a[1..].iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join(" · ")))).collect()));
        }
        let rows = sheet.rows("spell.");
        if rows > 0 && self.spells.len() > rows {
            let mut v = Vec::new();
            for (i, sp) in self.spells.iter().enumerate().skip(rows) {
                if i == rows || self.spells[i - 1].level != sp.level {
                    v.push(format!("<p><b>{}</b></p>", esc(&level_heading(sp.level))));
                }
                let mut facts = vec![short_time(&sp.casting_time), short_range(&sp.range), spell_notes(sp)];
                if sp.concentration {
                    facts.push("concentration".into());
                }
                if sp.ritual {
                    facts.push("ritual".into());
                }
                facts.retain(|f| !f.is_empty());
                v.push(format!("<p>{}: {}</p>", esc(&sp.name), esc(&facts.join(" · "))));
            }
            out.push(("More spells".to_string(), v));
        }
        for (kind, n) in self.settings.iter().filter(|(_, n)| *n > 0) {
            let more: Vec<String> = self.setting(kind).into_iter().skip(*n).flatten().flat_map(in_full).collect();
            if !more.is_empty() {
                out.push((kind.clone(), more));
            }
        }
        out
    }
}

/// "Common, Elvish", from ids or names.
fn list(v: &[String]) -> Value {
    let mut names: Vec<String> = Vec::new();
    for n in v.iter().map(|x| capital(&x.replace('_', " "))) {
        if !names.iter().any(|x| x.eq_ignore_ascii_case(&n)) {
            names.push(n);
        }
    }
    Value::Text(paragraphs("", &names.join(", ")))
}

/// The spells the character can cast now: cantrips, prepared and granted
/// ones, and every known one for a class that doesn't prepare (or that has
/// prepared none yet).
fn ready_spells<'a>(s: &Sheet, lib: &'a Library) -> Vec<&'a Spell> {
    let mut ids: Vec<&String> = s.spells_known.iter().chain(&s.spells_prepared).chain(&s.spells_granted).collect();
    ids.sort();
    ids.dedup();
    let prepares = s.spellcasting.iter().any(|b| b.prepared_max.is_some()) && !s.spells_prepared.is_empty();
    let mut out: Vec<&Spell> = ids
        .into_iter()
        .filter_map(|id| lib.spells.get(id).map(|sp| (id, sp)))
        .filter(|(id, sp)| !prepares || sp.level == 0 || s.spells_prepared.contains(id) || s.spells_granted.contains(id))
        .map(|(_, sp)| sp)
        .collect();
    out.sort_by(|a, b| (a.level, &a.name).cmp(&(b.level, &b.name)));
    out
}

/// Weapons, then the cantrips that do damage.
fn attacks(s: &Sheet, lib: &Library) -> Vec<[String; 4]> {
    let mut out: Vec<[String; 4]> = s
        .attacks
        .iter()
        .map(|a| {
            let mut notes: Vec<String> = Vec::new();
            if !a.range.trim().is_empty() {
                notes.push(short_range(a.range.trim()));
            }
            // "versatile 1d8" says "versatile" too
            notes.extend(a.properties.iter().map(|p| p.replace('_', " ")).filter(|p| !a.notes.iter().any(|n| n.starts_with(p.as_str()))));
            notes.extend(a.notes.iter().cloned());
            [a.name.clone(), fmt_bonus(a.bonus as i64), format!("{} {}", a.damage, a.damage_type).trim().to_string(), notes.join(", ")]
        })
        .collect();
    for sp in ready_spells(s, lib).into_iter().filter(|sp| sp.level == 0 && !sp.damage.is_empty()) {
        // cast with the trait or feat that gave it, else with the class's ability
        let with = s.granted_casting.iter().find(|g| g.spells.contains(&sp.id)).map(|g| (g.attack_bonus, g.save_dc)).or_else(|| s.spellcasting.first().map(|b| (b.attack_bonus, b.save_dc)));
        let bonus = match with {
            Some((atk, _)) if sp.attack => fmt_bonus(atk as i64),
            Some((_, dc)) if !sp.save.is_empty() => format!("DC {dc} {}", capital(&sp.save)),
            _ => String::new(),
        };
        out.push([sp.name.clone(), bonus, format!("{} {}", sp.damage, sp.damage_type).trim().to_string(), format!("Cantrip, {}", short_range(&sp.range))]);
    }
    out
}

fn short_time(t: &str) -> String {
    let t = t.split(',').next().unwrap_or(t).trim().to_lowercase();
    let t = t.strip_prefix("1 ").filter(|r| ["action", "bonus", "reaction"].iter().any(|w| r.starts_with(w))).unwrap_or(&t).to_string();
    capital(&t.replace("bonus action", "bonus").replace("minutes", "min").replace("minute", "min").replace("hours", "hr").replace("hour", "hr"))
}

fn short_range(r: &str) -> String {
    capital(&r.replace(" feet", " ft").replace(" foot", " ft").replace("-foot", " ft").replace(" miles", " mi").replace(" mile", " mi"))
}

/// "8d6 fire, Dex save half, 1 minute".
fn spell_notes(sp: &Spell) -> String {
    let mut v = Vec::new();
    if !sp.damage.is_empty() {
        v.push(format!("{} {}", sp.damage, sp.damage_type).trim().to_string());
    }
    if !sp.heal.is_empty() {
        v.push(format!("heals {}", sp.heal));
    }
    if sp.attack {
        v.push("spell attack".into());
    }
    if !sp.save.is_empty() {
        v.push(format!("{} save{}", capital(&sp.save), if sp.save_half { " half" } else { "" }));
    }
    let lasts = sp.duration.trim();
    if !lasts.is_empty() && !lasts.eq_ignore_ascii_case("instantaneous") {
        let l = lasts.to_lowercase();
        v.push(l.strip_prefix("concentration, ").unwrap_or(&l).to_string());
    }
    v.join(", ")
}

const CSS: &str = r#"
@page { size: 8.5in 11in; margin: 0; }
* { box-sizing: border-box; }
html, body { margin: 0; padding: 0; }
body { font-family: 'EB Garamond', Garamond, 'Palatino Linotype', Palatino, 'Times New Roman', serif; color: #000; background: #fff; -webkit-print-color-adjust: exact; print-color-adjust: exact; }
.page { position: relative; width: 612pt; height: 791.5pt; overflow: hidden; margin: 0 auto; break-after: page; page-break-after: always; background: #fff; }
.page.last { break-after: auto; page-break-after: auto; }
.page > img.bg { position: absolute; left: 0; top: 0; width: 612pt; height: 792pt; }
.b { position: absolute; overflow: hidden; }
.one { white-space: nowrap; }
.one.wrap { white-space: normal; line-height: 1.08; }
.one.low { display: flex; align-items: flex-end; }
.c { text-align: center; }
.text { line-height: 1.16; }
.text p { margin: 0 0 .28em; overflow-wrap: anywhere; }
.brief .rest, .short .more { display: none; }
/* the page's own drawing shows over the picture */
.b.pic { mix-blend-mode: multiply; }
.b img { width: 100%; height: 100%; object-fit: contain; }
.m { position: absolute; border-radius: 50%; background: #000; }
.m.ring { background: rgba(0,0,0,.22); border: 1.4pt solid #000; }
.m.ex { box-shadow: 0 0 0 1pt #fff, 0 0 0 2pt #000; }
.more-page { width: 612pt; margin: 0 auto; padding: 40pt 42pt; font-size: 9.5pt; line-height: 1.25; break-before: page; page-break-before: always; }
.more-page[hidden] { display: none; }
.more-page h1 { font-size: 16pt; margin: 0 0 6pt; border-bottom: 1.2pt solid #000; }
.more-page h2 { font-size: 11pt; margin: 10pt 0 3pt; font-variant: small-caps; letter-spacing: .5pt; break-after: avoid; }
.more-page p { margin: 0 0 4pt; }
@media screen { body { background: #d9d9d9; } .page, .more-page { margin: 12pt auto; background: #fff; box-shadow: 0 2px 8px rgba(0,0,0,.3); } }
"#;

/// Makes the text of each box smaller until it fits, then leaves out the
/// descriptions, then carries the rest to the last page.
const FIT: &str = r#"
(function () {
  function fits(b) { return b.scrollHeight <= b.clientHeight + 1 && b.scrollWidth <= b.clientWidth; }
  function shrink(b, min) {
    for (var s = +b.dataset.max; s >= min; s -= 0.25) { b.style.fontSize = s + 'pt'; if (fits(b)) return true; }
    b.style.fontSize = min + 'pt';
    return fits(b);
  }
  var last = document.getElementById('more');
  function carry(b, rest) {
    last.hidden = false;
    var h = null;
    Array.prototype.forEach.call(last.querySelectorAll('h2'), function (x) { if (x.textContent === b.dataset.title) h = x; });
    if (!h) {
      h = document.createElement('h2');
      h.textContent = b.dataset.title;
      last.appendChild(h);
    }
    // before what is there already, after what an earlier box of this kind left
    var at = h.after0 || h;
    rest.forEach(function (p) { last.insertBefore(p, at.nextSibling); at = p; });
    h.after0 = at;
  }
  // as many of the last paragraph's words as fit stay, the others go on
  function split(b, p) {
    var t = p.lastChild;
    if (!t || t.nodeType !== 3) return null;
    var words = t.data.split(' '), lo = 0, hi = words.length;
    while (lo < hi) {
      var mid = (lo + hi + 1) >> 1;
      t.data = words.slice(0, mid).join(' ') + ' …';
      if (fits(b)) lo = mid; else hi = mid - 1;
    }
    if (lo < 6) { t.data = words.join(' '); return null; }
    t.data = words.slice(0, lo).join(' ') + ' …';
    var rest = document.createElement('p'), head = p.firstChild;
    if (head !== t && head.nodeName === 'B') { rest.appendChild(head.cloneNode(true)); rest.appendChild(document.createTextNode(' ')); }
    rest.appendChild(document.createTextNode('… ' + words.slice(lo).join(' ')));
    return rest;
  }
  Array.prototype.forEach.call(document.querySelectorAll('.fit'), function (b) {
    var min = +b.dataset.min;
    if (b.querySelector('.more')) {
      // each one's first sentence, or names alone, read better than everything in tiny print
      if (shrink(b, Math.max(min, 7))) return;
      b.classList.add('brief');
      if (shrink(b, Math.max(min, 7))) return;
      b.classList.add('short');
    }
    var ok = shrink(b, min);
    if (b.classList.contains('wrap')) b.classList.add('low');
    if (ok || !b.classList.contains('text')) return;
    var rest = [];
    while (!fits(b) && b.lastElementChild) {
      var p = b.lastElementChild, left = split(b, p);
      if (left) { rest.unshift(left); break; }
      b.removeChild(p);
      rest.unshift(p);
    }
    if (rest.length) carry(b, rest);
  });
})();
"#;

/// The title a box's text has on the last page when it doesn't fit.
fn title_of(show: &str) -> String {
    match show {
        "features.species" => "Racial traits".into(),
        "features.class" => "Class features".into(),
        "features.feats" => "Feats".into(),
        "features.other" => "Other features".into(),
        "story" => "Backstory & personality".into(),
        "fate.notes" => "Thread of Fate".into(),
        "fate.rewards" => "Thread of Fate rewards".into(),
        _ => capital(numbered(show.strip_prefix("setting.").unwrap_or(show)).0),
    }
}

/// The character on a book's own sheet, ready to print. `portrait` is the
/// character's picture as an image address ([`crate::classic_sheet::picture_src`]).
pub fn book_sheet_html(sheet: &BookSheet, s: &Sheet, ch: Option<&Character>, portrait: Option<&str>, lib: &Library) -> String {
    let w = Writer::new(s, ch, lib, sheet);
    let mut h = String::new();
    // the Android app prints a page marked full-page without margins, and lets its script run
    let _ = write!(h, "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"print\" content=\"full-page\"><title>{} - {}</title><style>{CSS}</style></head><body>", esc(&s.name), esc(&sheet.name));
    for (i, p) in sheet.pages.iter().enumerate() {
        let _ = write!(h, "<div class=\"page{}\">", if i + 1 == sheet.pages.len() { " last" } else { "" });
        if beside(&p.picture) {
            let mime = match p.picture.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str() {
                "jpg" | "jpeg" => "image/jpeg",
                "webp" => "image/webp",
                _ => "image/png",
            };
            if let Ok(bytes) = std::fs::read(sheet.dir.join(&p.picture)) {
                let _ = write!(h, "<img class=\"bg\" src=\"{}\" alt=\"\">", crate::classic_sheet::picture_src(mime, &bytes));
            }
        }
        for b in &p.boxes {
            let tops = if b.rows.is_empty() { vec![b.at[1]] } else { b.rows.clone() };
            for (i, top) in tops.into_iter().enumerate() {
                let show = b.show.replace('*', &(i + 1).to_string());
                if let Some(v) = w.value(&show) {
                    draw(&mut h, b, top, &show, v, portrait);
                }
            }
        }
        h.push_str("</div>");
    }
    let more = w.left_over(sheet);
    let _ = write!(h, "<div class=\"more-page\" id=\"more\"{}><h1>{}, continued</h1>", if more.is_empty() { " hidden" } else { "" }, esc(&s.name));
    for (title, lines) in &more {
        let _ = write!(h, "<h2>{}</h2>{}", esc(title), lines.concat());
    }
    let _ = write!(h, "</div><script>{FIT}</script></body></html>");
    h
}

fn draw(h: &mut String, b: &Slot, top: f32, show: &str, v: Value, portrait: Option<&str>) {
    let [x, _, wide, tall] = b.at;
    let place = format!("left:{x}pt;top:{top}pt;width:{wide}pt;height:{tall}pt");
    let center = if b.center { " c" } else { "" };
    match v {
        Value::Line(t) if t.is_empty() => {}
        Value::Line(t) => {
            let max = b.size.unwrap_or((tall * 0.85).min(10.0));
            let (wrap, line) = if b.wrap { (" wrap", String::new()) } else { ("", format!(";line-height:{tall}pt")) };
            let _ = write!(h, "<div class=\"b one{wrap} fit{center}\" style=\"{place}{line};font-size:{max}pt\" data-max=\"{max}\" data-min=\"{}\"><span>{}</span></div>", b.min.unwrap_or(4.5), esc(&t));
        }
        Value::Text(v) if v.is_empty() => {}
        Value::Text(v) => {
            let max = b.size.unwrap_or(9.5);
            let _ = write!(h, "<div class=\"b text fit{center}\" style=\"{place};font-size:{max}pt\" data-max=\"{max}\" data-min=\"{}\" data-title=\"{}\">{}</div>", b.min.unwrap_or(6.0), esc(&title_of(show)), v.concat());
        }
        Value::Mark(0) => {}
        Value::Mark(n) => {
            // a round mark in the middle of the box
            let d = wide.min(tall) * if b.ring { 0.8 } else { 0.56 };
            let class = if b.ring { " ring" } else if n > 1 { " ex" } else { "" };
            let _ = write!(h, "<i class=\"m{class}\" style=\"left:{:.2}pt;top:{:.2}pt;width:{d:.2}pt;height:{d:.2}pt\"></i>", x + (wide - d) / 2.0, top + (tall - d) / 2.0);
        }
        Value::Picture => {
            if let Some(src) = portrait {
                let _ = write!(h, "<div class=\"b pic\" style=\"{place}\"><img src=\"{}\" alt=\"\"></div>", esc(src));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheet::InventoryLine;

    fn sheet(boxes: &str) -> BookSheet {
        toml::from_str(&format!("name = \"Moth sheet\"\n[[pages]]\npicture = \"p.png\"\nboxes = [{boxes}]")).unwrap()
    }

    fn feature(name: &str, source: &str) -> FeatureLine {
        FeatureLine { name: name.into(), source: source.into(), level: 1, description: format!("What {name} does."), ..Default::default() }
    }

    #[test]
    fn a_book_sheet_puts_the_character_in_its_boxes() {
        let b = sheet(
            r#"{ show = "name", at = [10, 20, 100, 12] }, { show = "features.species", at = [10, 40, 100, 50] }, { show = "features.class", at = [10, 90, 100, 50] },
            { show = "setting.Dark Bargain.*", at = [200, 0, 100, 50], rows = [10, 70] }, { show = "notes", at = [10, 300, 100, 50] }, { show = "equipment", at = [10, 400, 100, 50] }, { show = "skill.stealth.mark", at = [1, 2, 10, 10] }"#,
        );
        let mut s = Sheet { name: "Ada <Vale>".into(), species: "Mothkin".into(), class_line: "Rogue 1".into(), ..Default::default() };
        s.features = vec![feature("Dusty Wings", "Mothkin"), feature("Size", "Mothkin"), feature("Sneak Attack", "Rogue"), feature("Pact One", "Dark Bargain"), feature("Pact Two", "Dark Bargain"), feature("Pact Three", "Dark Bargain"), feature("2nd chance", "Consequence")];
        s.inventory = vec![InventoryLine { name: "Rope".into(), qty: 2, ..Default::default() }, InventoryLine { name: "Cursed ring".into(), qty: 1, hidden: true, ..Default::default() }];
        s.skills = vec![crate::sheet::SkillLine { key: "stealth".into(), expertise: true, proficient: true, ..Default::default() }];
        let h = book_sheet_html(&b, &s, None, None, &Library::new());
        let at = |t: &str| h.find(t).unwrap_or_else(|| panic!("no {t}"));
        assert!(h.contains("Ada &lt;Vale&gt;") && !h.contains("<Vale>"));
        assert!(at("Dusty Wings") < at("Sneak Attack") && !h.contains("What Size does"), "each feature in its box, without the plain numbers");
        assert!(at("Pact One") < at("Pact Two") && at("Pact Two") < at("continued</h1>") && at("continued</h1>") < at("Pact Three"), "two boxes, so the third is on the last page");
        assert_eq!(h.matches("What Pact Three does").count(), 1);
        assert!(h.contains("2nd chance") && h.contains("Rope ×2") && !h.contains("Cursed ring"), "nothing the DM hides");
        assert!(h.contains("class=\"m ex\""), "expertise is marked twice");
        // with the character: each bargain's parts share its box
        let ch = Character { setting_features: vec!["pact_one".into(), "pact_three".into()], ..Default::default() };
        let h = book_sheet_html(&b, &s, Some(&ch), None, &Library::new());
        assert!(h.contains("What Pact One does.</p><p><b>Pact Two.</b>") && h.contains("id=\"more\" hidden"), "two bargains, one of them in two parts");
    }

    #[test]
    fn a_box_for_nothing_the_app_knows_is_reported() {
        let b = sheet(r#"{ show = "hp.max", at = [0, 0, 1, 1] }, { show = "sanity", at = [0, 0, 1, 1] }, { show = "spell.*.name", at = [0, 0, 1, 1], rows = [1, 2] }, { show = "score.luck", at = [0, 0, 1, 1] }"#);
        assert_eq!(b.unknown(), ["sanity", "score.luck"]);
    }

    #[test]
    fn times_and_ranges_are_short() {
        assert_eq!((short_time("1 action").as_str(), short_time("1 bonus action").as_str(), short_time("10 minutes").as_str()), ("Action", "Bonus", "10 min"));
        assert_eq!(short_time("1 reaction, which you take when hit"), "Reaction");
        assert_eq!((short_range("60 feet").as_str(), short_range("Self (15-foot cone)").as_str()), ("60 ft", "Self (15 ft cone)"));
    }
}
