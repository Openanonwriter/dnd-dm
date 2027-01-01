//! The entries of the Content screen laid out to be read, each kind in its
//! own way, and what the list says of each on its row. A class has its
//! subclasses under it. Spells and creatures have theirs elsewhere.

use crate::ui::entry_table::{Look, Row};
use crate::ui::theme;
use dnd_core::creature_list::capital;
use dnd_core::model::*;
use dnd_core::traps::ability_name;
use dnd_core::Library;
use dnd_mapview::read::{fact, para};
use eframe::egui;
use std::collections::BTreeMap;
use std::path::PathBuf;

const EDIT: &str = "✏ Edit";

/// The list of a kind: its columns, and which of them can be filtered by.
pub fn look(kind: Kind) -> &'static Look {
    const RACES: Look = Look::new(&[("Name", 190.0), ("Ability bonuses", 190.0), ("Size", 80.0), ("Speed", 60.0), ("Darkvision", 80.0), ("Book", 170.0)], &[2, 5], (EDIT, "Change this race"));
    const CLASSES: Look = Look::new(&[("Name", 150.0), ("Subclasses", 84.0), ("Hit die", 60.0), ("Saving throws", 170.0), ("Spellcasting", 110.0), ("Book", 170.0)], &[5], (EDIT, "Change this class"));
    const BACKGROUNDS: Look = Look::new(&[("Name", 180.0), ("Skills", 210.0), ("Feature", 180.0), ("Book", 170.0)], &[3], (EDIT, "Change this background"));
    const ITEMS: Look = Look::new(&[("Name", 220.0), ("Type", 120.0), ("Rarity", 90.0), ("Attunement", 84.0), ("Cost", 80.0), ("Weight", 60.0), ("Book", 170.0)], &[1, 2, 6], (EDIT, "Change this item"));
    const FEATS: Look = Look::new(&[("Name", 200.0), ("Prerequisite", 240.0), ("Book", 170.0)], &[2], (EDIT, "Change this feat"));
    const SETTING: Look = Look::new(&[("Name", 200.0), ("Category", 140.0), ("Prerequisite", 180.0), ("Book", 170.0)], &[1, 3], (EDIT, "Change this setting feature"));
    const EXTRAS: Look = Look::new(&[("Name", 220.0), ("Type", 80.0), ("Entries", 60.0), ("Who sees it", 90.0), ("Book", 170.0)], &[1, 3, 4], ("Open", "Change it, or draw, roll or pick from it at the table"));
    match kind {
        Kind::Species => &RACES,
        Kind::Class | Kind::Subclass => &CLASSES,
        Kind::Background => &BACKGROUNDS,
        Kind::Item => &ITEMS,
        Kind::Feat => &FEATS,
        Kind::Spell => &super::entry_table::SPELLS,
        Kind::Creature => &super::entry_table::CREATURES,
        Kind::SettingFeature => &SETTING,
        Kind::Extra => &EXTRAS,
    }
}

fn skills(lib: &Library, fixed: &[String], pick: &SkillChoice) -> String {
    let names = |v: &[String]| v.iter().map(|k| lib.rules.skill(k).map(|s| s.name.clone()).unwrap_or_else(|| k.replace('_', " "))).collect::<Vec<_>>().join(", ");
    let mut v = Vec::new();
    if !fixed.is_empty() {
        v.push(names(fixed));
    }
    if pick.count > 0 {
        v.push(format!("choose {} from {}", pick.count, if pick.from.is_empty() { "any".into() } else { names(&pick.from) }));
    }
    v.join("; ")
}

fn bonuses(s: &Species) -> String {
    let one = |m: &Modifier| {
        let name = ability_name(m.target.strip_prefix("ability.")?);
        (m.op == ModOp::Add && !name.is_empty()).then(|| format!("{name} {}{}", if m.value.starts_with('-') { "" } else { "+" }, m.value))
    };
    s.modifiers.iter().filter_map(one).collect::<Vec<_>>().join(", ")
}

fn abilities(v: &[String]) -> String {
    v.iter().map(|a| ability_name(a)).collect::<Vec<_>>().join(", ")
}

/// What one starts with, the items by their names: "chain_mail or
/// leather_armor + longbow" is "Chain mail, or Leather armor and Longbow".
fn equipment(lib: &Library, list: &[String]) -> String {
    let item = |t: &str| lib.items.get(t.trim()).map(|i| i.name.clone()).unwrap_or_else(|| t.trim().replace('_', " "));
    let one = |t: &String| t.split(" or ").map(|side| side.split(" + ").map(item).collect::<Vec<_>>().join(" and ")).collect::<Vec<_>>().join(", or ");
    list.iter().map(one).collect::<Vec<_>>().join("; ")
}

/// The rows of a kind's list, in order of name. `homebrew` says whether an
/// entry is the DM's own or a book's.
pub fn rows(lib: &Library, kind: Kind, homebrew: impl Fn(&str) -> bool) -> Vec<Row> {
    let book = |kind, id: &str| lib.pack_of(kind, id).map(|p| p.name.clone()).unwrap_or_default();
    let of = |id: &str| -> Option<(Vec<String>, String)> {
        let mut words = String::new();
        let cells = match kind {
            Kind::Species => {
                let s = lib.species.get(id)?;
                vec![s.name.clone(), bonuses(s), capital(&s.size), format!("{} ft", s.speed), if s.darkvision > 0 { format!("{} ft", s.darkvision) } else { "–".into() }]
            }
            Kind::Class => {
                let c = lib.classes.get(id)?;
                let subs = lib.subclasses_of(id);
                words = subs.iter().map(|s| s.name.to_lowercase()).collect::<Vec<_>>().join("\n");
                vec![c.name.clone(), subs.len().to_string(), format!("d{}", c.hit_die), abilities(&c.saving_throws), c.spellcasting.as_ref().map_or("–", |s| ability_name(&s.ability)).to_string()]
            }
            Kind::Background => {
                let b = lib.backgrounds.get(id)?;
                vec![b.name.clone(), skills(lib, &b.skill_proficiencies, &b.skill_choices), b.feature.as_ref().map(|f| f.name.clone()).unwrap_or_default()]
            }
            Kind::Item => {
                let i = lib.items.get(id)?;
                // one without a rarity is an everyday thing
                let rarity = if i.rarity.is_empty() { "–".into() } else { capital(&i.rarity) };
                let weight = if i.weight > 0.0 { format!("{} lb", i.weight) } else { "–".into() };
                vec![i.name.clone(), capital(&i.kind.replace('_', " ")), rarity, if i.requires_attunement { "Needed" } else { "–" }.into(), i.cost.clone(), weight]
            }
            Kind::Feat => {
                let f = lib.feats.get(id)?;
                vec![f.name.clone(), f.prerequisite.clone()]
            }
            Kind::SettingFeature => {
                let f = lib.setting_features.get(id)?;
                vec![f.name.clone(), f.category_label().to_string(), f.prerequisite.clone()]
            }
            Kind::Extra => {
                let x = lib.extras.get(id).filter(|x| !dnd_core::rule_book::is_rule(x))?;
                vec![x.name.clone(), x.mode.label().into(), x.entries.len().to_string(), if x.hidden { "Only you" } else { "Everyone" }.into()]
            }
            Kind::Subclass | Kind::Spell | Kind::Creature => return None,
        };
        Some((cells, words))
    };
    let mut v: Vec<Row> = lib
        .list(kind)
        .into_iter()
        .filter_map(|(id, _)| {
            let (mut cells, words) = of(&id)?;
            cells.push(book(kind, &id));
            let homebrew = homebrew(&id);
            Some(Row::new(id, cells, words, homebrew))
        })
        .collect();
    if kind == Kind::Class {
        // those whose class isn't in any book here still have to be found
        let mut lost: Vec<&Subclass> = lib.subclasses.values().filter(|s| !lib.classes.contains_key(&s.class)).collect();
        lost.sort_by_key(|s| s.name.to_lowercase());
        v.extend(lost.into_iter().map(|s| {
            let name = if s.class.is_empty() { format!("{} (no class yet)", s.name) } else { format!("{} (of {}, not in your books)", s.name, s.class) };
            Row::new(format!("{LOST}{}", s.id), vec![name, String::new(), String::new(), String::new(), String::new(), book(Kind::Subclass, &s.id)], String::new(), homebrew(&s.id))
        }));
    }
    v
}

/// Before the id of a subclass that has a row of its own.
pub const LOST: &str = "subclass:";

/// What is picked in the boxes over a list: of a column one of its values,
/// and the column the list is sorted by.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Filter {
    pub picked: BTreeMap<usize, String>,
    pub sort: Option<usize>,
}

impl Filter {
    /// The rows that have what was typed and picked, under headings when
    /// they are sorted.
    pub fn apply(&self, rows: &[Row], typed: &str) -> Vec<Row> {
        let typed = typed.trim().to_lowercase();
        let found = |r: &Row| typed.is_empty() || r.cells[0].to_lowercase().contains(&typed) || r.id.contains(&typed) || r.words.contains(&typed);
        let mut v: Vec<Row> = rows.iter().filter(|r| found(r) && self.picked.iter().all(|(n, t)| r.cells.get(*n) == Some(t))).cloned().collect();
        if let Some(n) = self.sort {
            v.iter_mut().for_each(|r| r.group = r.cells.get(n).filter(|t| !matches!(t.as_str(), "" | "–")).cloned().unwrap_or_else(|| "Others".into()));
            // the names stay in order under each
            v.sort_by_key(|r| (r.group == "Others", rarity_order(&r.group), r.group.to_lowercase()));
        }
        v
    }
}

/// Rarities go from common up; anything else by its letters.
fn rarity_order(t: &str) -> usize {
    ["Common", "Uncommon", "Rare", "Very rare", "Legendary", "Artifact"].iter().position(|r| *r == t).unwrap_or(0)
}

/// The boxes over a list: one for each column to filter by, and sorting.
pub fn filters(ui: &mut egui::Ui, f: &mut Filter, kind: Kind, rows: &[Row], count: usize) {
    let look = look(kind);
    let width = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
    let boxes: Vec<Option<usize>> = look.filters.iter().copied().map(Some).chain([None]).collect();
    for pair in boxes.chunks(2) {
        ui.horizontal(|ui| {
            for b in pair {
                let Some(n) = *b else {
                    let shown = format!("Sort: {}", f.sort.map_or("Name", |n| look.columns[n].0));
                    theme::short_combo(ui, ("entry_sort", kind), shown, width, |ui| {
                        ui.selectable_value(&mut f.sort, None, "Name");
                        for n in look.filters {
                            ui.selectable_value(&mut f.sort, Some(*n), look.columns[*n].0);
                        }
                    });
                    continue;
                };
                let name = look.columns[n].0;
                let shown = match f.picked.get(&n) {
                    Some(t) => egui::RichText::new(t).color(theme::ORANGE),
                    None => egui::RichText::new(name),
                };
                let r = theme::short_combo(ui, ("entry_filter", kind, n), shown, width, |ui| {
                    if ui.selectable_label(!f.picked.contains_key(&n), "Any").clicked() {
                        f.picked.remove(&n);
                    }
                    let mut all: Vec<&String> = rows.iter().filter_map(|r| r.cells.get(n)).filter(|t| !t.is_empty()).collect();
                    all.sort_by_key(|t| (rarity_order(t), t.to_lowercase()));
                    all.dedup();
                    for t in all {
                        if ui.selectable_label(f.picked.get(&n) == Some(t), if t == "–" { "None" } else { t }).clicked() {
                            f.picked.insert(n, t.clone());
                        }
                    }
                });
                r.response.on_hover_text(format!("Show only those with this: {}", name.to_lowercase()));
            }
        });
    }
    ui.horizontal(|ui| {
        ui.label(theme::muted(format!("{count} of {}", rows.len())).small());
        if *f != Filter::default() && ui.small_button("Clear filters").clicked() {
            *f = Filter::default();
        }
    });
}

fn heading(ui: &mut egui::Ui, text: &str) {
    ui.add_space(6.0);
    ui.label(theme::accent(text).strong().size(16.0));
}

fn feature(ui: &mut egui::Ui, f: &Feature, level: bool) {
    let name = if level || f.level > 1 { format!("Level {} · {}", f.level, f.name) } else { f.name.clone() };
    ui.add_space(4.0);
    ui.label(egui::RichText::new(name).strong());
    if !f.added_by.is_empty() {
        ui.label(theme::muted(format!("Added by {}", f.added_by)).small());
    }
    para(ui, &f.description);
}

fn features(ui: &mut egui::Ui, list: &[Feature]) {
    let mut v: Vec<&Feature> = list.iter().collect();
    v.sort_by_key(|f| f.level);
    for f in v {
        feature(ui, f, true);
    }
}

/// A picture in the file's folder, of an entry.
fn picture(ui: &mut egui::Ui, lib: &Library, pictures: &mut crate::ui::tarot::Textures, kind: Kind, id: &str, file: &str, most: egui::Vec2) {
    if file.is_empty() {
        return;
    }
    let path: Option<PathBuf> = lib.source_of(kind, id).and_then(|p| p.parent()).map(|d| d.join(file));
    if let Some(tex) = path.and_then(|p| pictures.get(ui.ctx(), &p)) {
        let size = tex.size_vec2();
        let fit = (ui.available_width().min(most.x) / size.x).min(most.y / size.y).min(1.0);
        ui.add(egui::Image::new(&tex).fit_to_exact_size(size * fit).corner_radius(6.0));
    }
}

/// An entry opened in the list. `typed` is what is searched for: a subclass
/// found by it is open. Returns the subclass whose Edit was clicked.
pub fn read(ui: &mut egui::Ui, lib: &Library, pictures: &mut crate::ui::tarot::Textures, kind: Kind, id: &str, typed: &str) -> Option<String> {
    let (kind, id) = id.strip_prefix(LOST).map_or((kind, id), |s| (Kind::Subclass, s));
    let e = lib.get(kind, id)?;
    picture(ui, lib, pictures, kind, id, e.picture(), egui::vec2(280.0, 320.0));
    let mut edit = None;
    match &e {
        Entry::Species(s) => {
            para(ui, &s.description);
            fact(ui, "Ability bonuses", &bonuses(s));
            fact(ui, "Size", &capital(&s.size));
            let speeds: Vec<String> = std::iter::once(format!("{} ft", s.speed)).chain(s.speeds.iter().map(|(k, v)| format!("{k} {v} ft"))).collect();
            fact(ui, "Speed", &speeds.join(", "));
            if s.darkvision > 0 {
                fact(ui, "Darkvision", &format!("{} ft", s.darkvision));
            }
            fact(ui, "Languages", &chosen(&s.languages, s.language_choices));
            fact(ui, "Tools", &s.tool_proficiencies.join(", "));
            for t in &s.traits {
                feature(ui, t, false);
            }
        }
        Entry::Class(c) => {
            para(ui, &c.description);
            fact(ui, "Hit die", &format!("d{}", c.hit_die));
            fact(ui, "Best with", &abilities(&c.primary_abilities));
            fact(ui, "Saving throws", &abilities(&c.saving_throws));
            fact(ui, "Armor", &c.armor_proficiencies.join(", "));
            fact(ui, "Weapons", &c.weapon_proficiencies.iter().map(|w| w.replace('_', " ")).collect::<Vec<_>>().join(", "));
            fact(ui, "Tools", &c.tool_proficiencies.join(", "));
            fact(ui, "Skills", &skills(lib, &[], &c.skill_choices));
            if let Some(s) = &c.spellcasting {
                fact(ui, "Spellcasting", &format!("with {}", ability_name(&s.ability)));
            }
            fact(ui, "Equipment", &equipment(lib, &c.starting_equipment));
            let label = if c.subclass_label.is_empty() { "Subclasses" } else { &c.subclass_label };
            heading(ui, &format!("{label} (chosen at level {})", c.subclass_level.max(1)));
            let mut subs = lib.subclasses_of(&c.id);
            subs.sort_by_key(|s| s.name.to_lowercase());
            if subs.is_empty() {
                ui.label(theme::muted("None yet. Make one on the left."));
            }
            let typed = typed.trim().to_lowercase();
            for s in subs {
                let found = !typed.is_empty() && s.name.to_lowercase().contains(&typed);
                let book = lib.pack_of(Kind::Subclass, &s.id).map(|p| p.name.as_str()).unwrap_or_default();
                let name = egui::RichText::new(&s.name).strong().color(theme::ORANGE);
                egui::CollapsingHeader::new(name).id_salt(("read_subclass", &s.id)).open(found.then_some(true)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ui.button(EDIT).on_hover_text("Change this subclass").clicked() {
                            edit = Some(s.id.clone());
                        }
                        ui.label(theme::muted(book).small());
                    });
                    picture(ui, lib, pictures, Kind::Subclass, &s.id, &s.picture, egui::vec2(240.0, 260.0));
                    para(ui, &s.description);
                    features(ui, &s.features);
                });
            }
            if !c.features.is_empty() {
                heading(ui, "Features by level");
                features(ui, &c.features);
            }
        }
        Entry::Subclass(s) => {
            para(ui, &s.description);
            features(ui, &s.features);
        }
        Entry::Background(b) => {
            para(ui, &b.description);
            fact(ui, "Skills", &skills(lib, &b.skill_proficiencies, &b.skill_choices));
            let mut tools = b.tool_proficiencies.clone();
            if b.tool_choices.count > 0 {
                tools.push(format!("{} of your choice{}", b.tool_choices.count, if b.tool_choices.from.is_empty() { String::new() } else { format!(" from {}", b.tool_choices.from.join(", ")) }));
            }
            fact(ui, "Tools", &tools.join(", "));
            fact(ui, "Languages", &chosen(&b.languages, b.language_choices));
            fact(ui, "Equipment", &equipment(lib, &b.starting_equipment));
            for (what, f) in b.feature.iter().map(|f| ("Feature", f)).chain(b.variants.iter().map(|f| ("Variant", f))) {
                feature(ui, &Feature { name: format!("{what}: {}", f.name), ..f.clone() }, false);
            }
            for t in &b.suggestions {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(&t.name).strong());
                for (n, o) in t.options.iter().enumerate() {
                    ui.add(egui::Label::new(format!("{}. {o}", n + 1)).wrap());
                }
            }
        }
        Entry::Item(i) => {
            fact(ui, "Type", &capital(&i.kind.replace('_', " ")));
            fact(ui, "Rarity", &capital(&i.rarity));
            if i.requires_attunement {
                let by = i.attuned_by();
                fact(ui, "Attunement", &if by.is_empty() { "needed".to_string() } else { format!("needed, by {by}") });
            }
            fact(ui, "Cost", &i.cost);
            if i.weight > 0.0 {
                fact(ui, "Weight", &format!("{} lb", i.weight));
            }
            if let Some(w) = &i.weapon {
                fact(ui, "Weapon", &dnd_core::describe::weapon_line(w));
                fact(ui, "Properties", &w.properties.iter().map(|p| p.replace('_', " ")).collect::<Vec<_>>().join(", "));
            }
            if let Some(a) = &i.armor {
                fact(ui, "Armor", &dnd_core::describe::armor_line(a));
                if a.strength_requirement > 0 {
                    fact(ui, "Strength needed", &a.strength_requirement.to_string());
                }
                if a.stealth_disadvantage {
                    fact(ui, "Stealth", "disadvantage");
                }
            }
            if let Some(c) = i.charges.as_ref().filter(|c| c.max > 0) {
                fact(ui, "Charges", &if c.regain.is_empty() { c.max.to_string() } else { format!("{}, regains {} a day", c.max, c.regain) });
            }
            ui.add_space(4.0);
            para(ui, &i.description);
        }
        Entry::Feat(f) => {
            fact(ui, "Prerequisite", &f.prerequisite);
            para(ui, &f.description);
            for x in &f.features {
                feature(ui, x, false);
            }
        }
        Entry::SettingFeature(f) => {
            fact(ui, "Category", f.category_label());
            fact(ui, "Prerequisite", &f.prerequisite);
            para(ui, &f.description);
            fact(ui, "Cost", &f.cost);
            for x in &f.features {
                feature(ui, x, false);
            }
        }
        Entry::Extra(x) => {
            match x.mode {
                ExtraMode::Table => fact(ui, "Rolled with", &x.table_die()),
                ExtraMode::Deck => fact(ui, "Deck of", &x.entries.len().to_string()),
                ExtraMode::List => {}
            }
            para(ui, &x.description);
            for e in &x.entries {
                ui.add_space(4.0);
                let roll = if x.mode == ExtraMode::Table && !e.roll.is_empty() { format!("{}  ", e.roll) } else { String::new() };
                ui.label(theme::accent(format!("{roll}{}", e.name)).strong());
                picture(ui, lib, pictures, kind, id, &e.picture, egui::vec2(200.0, 240.0));
                para(ui, &e.text);
                fact(ui, "Only you see", &e.dm_notes);
            }
        }
        Entry::Spell(_) | Entry::Creature(_) => {}
    }
    edit
}

/// "Common, Elvish and 1 of your choice".
fn chosen(fixed: &[String], more: u32) -> String {
    let mut v = fixed.to_vec();
    if more > 0 {
        v.push(format!("{more} of your choice"));
    }
    v.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lib() -> Library {
        let mut l = Library::default();
        for (id, name, kind, rarity) in [("rope", "Rope", "gear", ""), ("wand", "Wand of Mud", "wand", "rare"), ("cup", "Mud Cup", "wondrous", "common"), ("orb", "Orb", "wondrous", "rare")] {
            l.insert(Entry::Item(Item { id: id.into(), name: name.into(), kind: kind.into(), rarity: rarity.into(), ..Default::default() }), None);
        }
        l.insert(Entry::Class(Class { id: "mudder".into(), name: "Mudder".into(), hit_die: 8, ..Default::default() }), None);
        for (id, name, class) in [("bog", "Path of the Bog", "mudder"), ("fen", "Path of the Fen", "mudder"), ("sky", "Sky Oath", "flier")] {
            l.insert(Entry::Subclass(Subclass { id: id.into(), name: name.into(), class: class.into(), ..Default::default() }), None);
        }
        l
    }

    fn ids(rows: &[Row]) -> Vec<&str> {
        rows.iter().map(|r| r.id.as_str()).collect()
    }

    #[test]
    fn equipment_is_said_by_name() {
        let l = lib();
        let list = ["rope or orb + cup".to_string(), "a mud_pie".into()];
        assert_eq!(equipment(&l, &list), "Rope, or Orb and Mud Cup; a mud pie");
    }

    #[test]
    fn every_row_fills_its_columns() {
        let l = lib();
        for kind in [Kind::Item, Kind::Class] {
            let look = look(kind);
            assert!(rows(&l, kind, |_| false).iter().all(|r| r.cells.len() == look.columns.len()), "{kind:?}");
            assert!(look.filters.iter().all(|n| *n < look.columns.len()));
        }
    }

    #[test]
    fn items_are_filtered_and_sorted_by_rarity() {
        let all = rows(&lib(), Kind::Item, |_| false);
        assert_eq!(ids(&all), ["cup", "orb", "rope", "wand"]);
        let mut f = Filter { sort: Some(2), ..Default::default() };
        let v = f.apply(&all, "");
        assert_eq!(ids(&v), ["cup", "orb", "wand", "rope"]);
        assert_eq!(v.iter().map(|r| r.group.as_str()).collect::<Vec<_>>(), ["Common", "Rare", "Rare", "Others"]);
        f.picked.insert(1, "Wondrous".into());
        assert_eq!(ids(&f.apply(&all, "")), ["cup", "orb"]);
        assert_eq!(ids(&f.apply(&all, "mud")), ["cup"]);
    }

    #[test]
    fn a_class_is_found_by_its_subclasses_and_none_is_lost() {
        let all = rows(&lib(), Kind::Class, |_| false);
        assert_eq!(ids(&all), ["mudder", "subclass:sky"]);
        assert_eq!(all[0].cells[1], "2");
        assert_eq!(ids(&Filter::default().apply(&all, "of the fen")), ["mudder"]);
        assert_eq!(ids(&Filter::default().apply(&all, "sky")), ["subclass:sky"]);
    }

    #[test]
    fn a_class_shows_its_subclasses_and_the_one_searched_for_is_open() {
        let l = lib();
        let ctx = egui::Context::default();
        let texts = |typed: &str| {
            let mut v = Vec::new();
            for n in 0..12 {
                let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 900.0))), time: Some(n as f64 * 0.1), ..Default::default() };
                let out = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        read(ui, &l, &mut Default::default(), Kind::Class, "mudder", typed);
                    });
                });
                v = out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some(t.galley.text().to_string()) } else { None }).collect();
            }
            v
        };
        let closed = texts("");
        assert!(closed.iter().any(|t| t == "Path of the Bog") && closed.iter().any(|t| t == "Path of the Fen") && !closed.iter().any(|t| t == EDIT));
        assert_eq!(texts("fen").iter().filter(|t| *t == EDIT).count(), 1);
    }
}
