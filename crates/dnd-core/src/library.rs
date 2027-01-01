//! Content library: loads every `*.toml` under one or more content packs.
//!
//! Layout of a pack (any folder):
//! ```text
//! pack.toml            optional: name / author / description
//! rules.toml           optional: overrides for skills, PB table, XP table...
//! creature_numbers.toml  optional, in any folder: a book's table for making
//!                      creatures (see `creature_book`)
//! treasure.toml        optional, in any folder: a book's treasure tables
//!                      (see `treasure`)
//! weather.toml         optional, in any folder: a book's weather tables
//!                      (see `weather`)
//! item_power.toml      optional, in any folder: what a magic item of each
//!                      rarity should do (see `item_power`)
//! downtime.toml        optional, in any folder: lifestyles and downtime
//!                      activities, added together (see `downtime`)
//! traps.toml, hazards.toml  optional, in any folder: traps and hazards
//!                      (see `traps`)
//! tool_uses.toml       optional, in any folder: what each tool is good for
//!                      (see `tools`)
//! conditions.toml      optional, in any folder: homebrew conditions with
//!                      rules of their own (see `conditions`)
//! species/*.toml
//! classes/*.toml
//! subclasses/*.toml
//! backgrounds/*.toml
//! items/*.toml
//! feats/*.toml
//! spells/*.toml
//! creatures/*.toml
//! setting_features/*.toml   a setting's own rules: dark bargains, curses...
//! tokens/                  token pictures for the map (png, webp, jpg)
//! tarot/                   a tarot deck: cards in .toml files, with their pictures
//! encounter_cards/         a deck of chance encounters, in .toml files
//! fateweaving/             Threads of Fate: personal story arcs, in .toml files
//! sheet/                   the book's own character sheet: page pictures and a .toml file
//! maps/                    battle maps, a .toml file each with its picture beside it
//! dm/                      entries only the DM uses (dm/items/...): never in
//!                          the players' lists, nor in the homebrew zip
//! ```
//! Files may be nested in sub-folders. A file outside a kind folder needs a
//! `kind = "spell"` key. Packs loaded later override earlier entries with the
//! same id, so a `homebrew/` pack can patch the base pack. A class file with
//! `add_to = "barbarian"` instead adds its `[[features]]` to that class (a
//! book's optional class features), so the class itself stays the one file.

use crate::model::*;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The tag of the options [`Library`] makes from the rules and items
/// (tools, languages, weapons) rather than reads from a pack.
pub const GENERATED: &str = "generated";

/// A folder of entries only the DM uses (see [`Library::dm_only`]).
pub const DM_FOLDER: &str = "dm";

/// The books' tables that are the DM's business: the homebrew zip leaves
/// them out, and the player app skips them if an older zip brought them.
pub const DM_FILES: [&str; 16] = [
    crate::works_with::FILE,
    crate::creature_lore::FILE,
    crate::creature_templates::FILE,
    crate::creature_book::TABLE_FILE,
    crate::treasure::TABLE_FILE,
    crate::weather::TABLE_FILE,
    crate::item_power::FILE,
    crate::downtime::FILE,
    crate::traps::FILES[0],
    crate::traps::FILES[1],
    crate::higher_start::FILE,
    crate::loyalty::FILE,
    crate::sidekicks::FILE,
    crate::tools::FILE,
    crate::optional_rules::FILE,
    crate::difficulty::FILE,
];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PackInfo {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub license: String,
    /// The world its entries belong to ("Spelljammer", "Ravnica"...). The
    /// apps list setting-specific options after the general ones, grouped by
    /// setting. Empty for general content.
    #[serde(default)]
    pub setting: String,
    /// A book players turn on themselves: the player app leaves its entries
    /// out of the builder and Browse until the player switches the book on
    /// (a Kickstarter supplement, a friend's homebrew). A pack inside an
    /// optional pack is optional too. Whether a campaign accepts the book is
    /// up to the DM, apart from this.
    #[serde(default)]
    pub optional: bool,
    /// Off in every campaign until the DM turns it on for one (in the
    /// campaign's content list); until then players don't see its entries.
    #[serde(default)]
    pub campaign_off: bool,
    /// Your own copy of something that must not be passed on (a book typed in
    /// word for word). The apps use it as any other pack; `build-linux.sh` and
    /// the `build-homebrew` scripts leave the whole folder out of what they make.
    #[serde(default)]
    pub private: bool,
    /// Tools the book adds to the rules' list (`[[tools]]` with `name` and
    /// `group`), so its backgrounds and classes can offer them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<crate::model::Tool>,
    /// A standard array of ability scores the book gives the builder.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub standard_array: Vec<i32>,
    /// A point-buy table the book gives the builder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point_buy: Option<crate::model::PointBuy>,
    #[serde(skip)]
    pub path: PathBuf,
    /// Stable key, as campaigns name it: the top folder's name ("homebrew"),
    /// or that and the path below it ("homebrew/XGE") for a pack inside a pack.
    #[serde(skip)]
    pub id: String,
    /// A folder with its own `pack.toml` inside another pack: loaded as part
    /// of that pack, and listed so a campaign can leave it out.
    #[serde(skip)]
    pub nested: bool,
}

#[derive(Debug, Default, Clone)]
pub struct Library {
    pub rules: Rules,
    pub species: BTreeMap<String, Species>,
    pub classes: BTreeMap<String, Class>,
    pub subclasses: BTreeMap<String, Subclass>,
    pub backgrounds: BTreeMap<String, Background>,
    pub items: BTreeMap<String, Item>,
    pub feats: BTreeMap<String, Feat>,
    pub spells: BTreeMap<String, Spell>,
    pub creatures: BTreeMap<String, Creature>,
    pub setting_features: BTreeMap<String, SettingFeature>,
    /// Books' own decks, tables and lists (see [`Extra`]).
    pub extras: BTreeMap<String, Extra>,
    /// Token pictures from the packs' `tokens/` folders, by key (see [`crate::tokens`]).
    pub tokens: BTreeMap<String, crate::tokens::Token>,
    /// The tarot deck the packs' `tarot/` folders bring (see [`crate::tarot`]).
    pub tarot: crate::tarot::Deck,
    /// The chance encounters the packs' `encounter_cards/` folders bring
    /// (see [`crate::encounter_cards`]).
    pub encounter_cards: crate::encounter_cards::EncounterDeck,
    /// The Threads of Fate the packs' `fateweaving/` folders bring (see
    /// [`crate::fateweaving`]).
    pub fateweaving: crate::fateweaving::Fateweaving,
    /// Battle maps the packs' `maps/` folders bring (see [`crate::book_maps`]).
    pub maps: Vec<crate::book_maps::BookMap>,
    /// Adventures in the packs' `dm/modules/` folders (see [`crate::modules`]).
    pub modules: Vec<crate::modules::Module>,
    /// Character sheets the packs' `sheet/` folders bring (see [`crate::book_sheet`]).
    pub sheets: Vec<crate::book_sheet::BookSheet>,
    /// A book's table for making a creature, from a pack's
    /// `creature_numbers.toml` (see [`crate::creature_book`]); the last one wins.
    pub creature_table: Option<crate::creature_book::BookTable>,
    /// What the books tell of creatures, from their `creature_lore.toml` (see
    /// [`crate::creature_lore`]). Shared, as the library is copied often.
    pub creature_lore: std::sync::Arc<Vec<crate::creature_lore::Lore>>,
    /// Who works with whom, as the DM set it (see [`crate::works_with`]).
    pub works_with: crate::works_with::WorksWith,
    /// Found when first asked for: see [`Library::creature_names`].
    pub creature_names: std::sync::Arc<std::sync::OnceLock<crate::creature_links::Names>>,
    /// Found when first asked for: see [`Library::creature_ties`].
    pub creature_ties: std::sync::Arc<std::sync::OnceLock<crate::creature_ties::Ties>>,
    /// Changes that make a creature another one, from the packs'
    /// `creature_templates.toml` (see [`crate::creature_templates`]); a later one with the same id wins.
    pub creature_templates: std::sync::Arc<Vec<crate::creature_templates::Template>>,
    /// What books add to other packs' creatures, from the same files.
    pub creature_additions: Vec<crate::creature_templates::Addition>,
    /// A book's treasure tables, from a pack's `treasure.toml` (see
    /// [`crate::treasure`]); the last one wins.
    pub treasure: Option<crate::treasure::TreasureTables>,
    /// A book's weather tables, from a pack's `weather.toml` (see
    /// [`crate::weather`]); the last one wins.
    pub weather: Option<crate::weather::WeatherTables>,
    /// How much a magic item of each rarity should do, from `item_power.toml`
    /// files (see [`crate::item_power`]).
    pub item_power: crate::item_power::ItemPower,
    /// Gold and magic items for starting above 1st level, from
    /// `higher_level_start.toml` files (see [`crate::higher_start`]).
    pub higher_start: crate::higher_start::HigherStart,
    /// The loyalty rule's numbers, from a `loyalty.toml` (see [`crate::loyalty`]).
    pub loyalty: crate::loyalty::LoyaltyRules,
    /// How fights are rated, from a book's `encounter_difficulty.toml` (see
    /// [`crate::difficulty`]); none in the base pack.
    pub difficulty: Option<crate::difficulty::Table>,
    /// The sidekick classes, from a book's `sidekicks.toml` (see [`crate::sidekicks`]).
    pub sidekicks: crate::sidekicks::SidekickRules,
    /// The optional rules the app can apply, from `optional_rules.toml` (see
    /// [`crate::optional_rules`]).
    pub optional_rules: crate::optional_rules::OptionalRules,
    /// Lifestyles and downtime activities from `downtime.toml` files, added
    /// together (see [`crate::downtime`]).
    pub downtime: crate::downtime::Downtime,
    /// Traps and hazards from packs' `traps.toml` and `hazards.toml` files
    /// (see [`crate::traps`]), by id.
    pub traps: BTreeMap<String, crate::traps::Trap>,
    /// What each tool is good for, from books' `tool_uses.toml` (see [`crate::tools`]).
    pub tools: crate::tools::Tools,
    /// Homebrew conditions from packs' `conditions.toml` files (see
    /// [`crate::conditions`]), by name in lower case.
    pub condition_rules: BTreeMap<String, crate::conditions::Condition>,
    /// Where each entry came from, for "open in editor".
    pub sources: BTreeMap<(Kind, String), PathBuf>,
    pub packs: Vec<PackInfo>,
    pub warnings: Vec<String>,
    /// The setting of each setting-specific entry (see [`PackInfo::setting`]).
    pub settings: BTreeMap<(Kind, String), String>,
    /// The book of each entry from an optional pack (see [`PackInfo::optional`]):
    /// the innermost pack holding its file, by name.
    pub optional: BTreeMap<(Kind, String), String>,
    /// Entries a later pack replaced (the same id loaded again from another
    /// file). An optional book's replacement of one is never left out: the
    /// entry it replaced is gone, so leaving it out would lose both.
    pub replaced: std::collections::BTreeSet<(Kind, String)>,
    /// Features books add to a class from a file of their own (see
    /// [`ClassAddition`]), in the order they loaded.
    pub class_additions: Vec<ClassAddition>,
    /// Optional books (by name) whose [`ClassAddition`]s were rebuilt without
    /// their files, as the DM sent them (see `builder::library_from_options`).
    pub added_optional: std::collections::BTreeSet<String>,
}

/// A class file with `add_to = "<class id>"`: features a book adds to a
/// class (Tasha's optional class features) without copying the class. They
/// go on the end of that class, marked with the book's name
/// ([`Feature::added_by`]), and are never written back to its file.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ClassAddition {
    #[serde(rename = "add_to")]
    pub class: String,
    #[serde(default)]
    pub features: Vec<Feature>,
    /// Spells the book adds to the class's list (Tasha's expanded lists):
    /// linked like the class's own `[spellcasting] list`.
    #[serde(default, rename = "spell_list")]
    pub spells: Vec<String>,
    #[serde(skip)]
    pub source: PathBuf,
    /// The book's name when it is known without a file (the player app,
    /// rebuilding these from what the DM sent); "" to go by `source`.
    #[serde(skip)]
    pub book: String,
}

#[derive(Deserialize)]
struct KindProbe {
    kind: Option<String>,
}

/// The name of the pack a file is in, from the nearest `pack.toml` above it.
fn book_above(path: &Path) -> String {
    path.ancestors().skip(1).find_map(|d| std::fs::read_to_string(d.join("pack.toml")).ok()).and_then(|t| toml::from_str::<PackInfo>(&t).ok()).map(|i| i.name).unwrap_or_default()
}

impl Library {
    pub fn new() -> Self {
        Self::default()
    }

    /// The mundane weapons or armor a magic item with a `base` can be made
    /// from (Flame Tongue: the swords), in name order. Empty for any other item.
    pub fn base_options(&self, magic: &Item) -> Vec<&Item> {
        let mut v: Vec<&Item> = self.items.values().filter(|o| magic.fits_base(o)).collect();
        v.sort_by(|a, b| a.name.cmp(&b.name));
        v
    }

    /// What an inventory line is: its item, or for a magic item made from a
    /// weapon or armor (Flame Tongue), that weapon with the magic folded in.
    /// The base is the one picked on the line, or the only one that fits.
    pub fn item_for(&self, inv: &InventoryItem) -> Option<std::borrow::Cow<'_, Item>> {
        let magic = self.items.get(&inv.item)?;
        if magic.base.trim().is_empty() {
            return Some(std::borrow::Cow::Borrowed(magic));
        }
        let options = self.base_options(magic);
        let base = options.iter().find(|o| o.id == inv.base).or(if options.len() == 1 { options.first() } else { None });
        Some(match base {
            Some(b) => std::borrow::Cow::Owned(made_from(magic, b, options.len() > 1)),
            None => std::borrow::Cow::Borrowed(magic),
        })
    }

    /// Load (or re-load) every pack in order.
    pub fn load_packs(dirs: &[PathBuf]) -> Self {
        let mut lib = Library::new();
        for d in dirs {
            if let Err(e) = lib.load_pack(d) {
                lib.warnings.push(format!("{}: {e:#}", d.display()));
            }
        }
        lib
    }

    pub fn load_pack(&mut self, dir: &Path) -> Result<()> {
        if !dir.is_dir() {
            anyhow::bail!("content pack folder does not exist");
        }
        let mut info = PackInfo::default();
        let pack_file = dir.join("pack.toml");
        if pack_file.is_file() {
            let text = std::fs::read_to_string(&pack_file)?;
            info = toml::from_str(&text).with_context(|| format!("parsing {}", pack_file.display()))?;
        }
        if info.name.is_empty() {
            info.name = dir.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "pack".into());
        }
        info.path = dir.to_path_buf();
        info.id = dir.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "pack".into());
        let root_id = info.id.clone();
        let rules_file = dir.join("rules.toml");
        if rules_file.is_file() {
            let text = std::fs::read_to_string(&rules_file)?;
            self.rules = toml::from_str(&text).with_context(|| format!("parsing {}", rules_file.display()))?;
        }
        self.add_tools(&info.tools);
        self.add_score_methods(&info);
        self.walk(dir, None)?;
        self.packs.push(info);
        self.find_nested(&root_id, dir, dir);
        self.note_settings(dir);
        self.apply_class_additions();
        for a in self.class_additions.iter().filter(|a| a.source.starts_with(dir)) {
            if !self.classes.contains_key(&a.class) {
                self.warnings.push(format!("{}: there is no class \"{}\" to add to", a.source.display(), a.class));
            }
        }
        self.link_class_lists();
        Ok(())
    }

    /// Put every [`ClassAddition`] on the end of its class, afresh: the
    /// features added before come off first, so this can run after any load,
    /// and a class loaded again keeps what books add to it.
    pub fn apply_class_additions(&mut self) {
        self.apply_creature_additions();
        for c in self.classes.values_mut() {
            c.features.retain(|f| f.added_by.is_empty());
        }
        let books: Vec<String> = self.class_additions.iter().map(|a| if a.book.is_empty() { self.book_name_at(&a.source) } else { a.book.clone() }).collect();
        for (a, book) in self.class_additions.iter().zip(books) {
            if let Some(c) = self.classes.get_mut(&a.class) {
                c.features.extend(a.features.iter().cloned().map(|f| Feature { added_by: book.clone(), ..f }));
            }
        }
    }

    /// The same for what books add to creatures. One that already has a trait
    /// or action of that name keeps its own.
    fn apply_creature_additions(&mut self) {
        // lairs afresh: a book read later may bring the lair another adds to
        for id in self.creature_additions.iter().filter(|a| a.lair.is_some()).flat_map(|a| &a.creatures) {
            let Some(c) = self.creatures.get_mut(id) else { continue };
            c.lair = c.lair.take().filter(|l| l.added_by.is_empty());
            if let Some(l) = &mut c.lair {
                l.actions.retain(|f| f.added_by.is_empty());
            }
        }
        // lairs before what other books add to them
        let more = |a: &&crate::creature_templates::Addition| a.lair.as_ref().is_some_and(|l| l.more);
        for a in self.creature_additions.iter().filter(|a| !more(a)).chain(self.creature_additions.iter().filter(more)) {
            for id in &a.creatures {
                let Some(c) = self.creatures.get_mut(id) else { continue };
                let book = if a.book.is_empty() { "a book".to_string() } else { a.book.clone() };
                match (&mut c.lair, &a.lair) {
                    (None, Some(l)) => c.lair = Some(crate::creature_lairs::Lair { added_by: book, more: false, ..l.clone() }),
                    (Some(has), Some(l)) if l.more => {
                        for f in &l.actions {
                            if !has.actions.iter().any(|x| x.name == f.name) {
                                has.actions.push(Feature { added_by: book.clone(), ..f.clone() });
                            }
                        }
                    }
                    _ => {}
                }
                for (list, more) in [(&mut c.traits, &a.traits), (&mut c.actions, &a.actions)] {
                    for f in more {
                        if !list.iter().any(|x| x.name == f.name) {
                            list.push(Feature { added_by: if a.book.is_empty() { "a book".into() } else { a.book.clone() }, ..f.clone() });
                        }
                    }
                }
            }
        }
    }

    /// The name of the innermost pack holding a file, or for a file in no
    /// known pack, the folder above its kind folder ("TCE" for
    /// `TCE/classes/barbarian.toml`). Never empty.
    pub fn book_name_at(&self, file: &Path) -> String {
        let pack = self.packs.iter().filter(|p| file.starts_with(&p.path)).max_by_key(|p| p.path.components().count()).map(|p| p.name.trim().to_string());
        let folder = || file.parent().and_then(Path::parent).and_then(Path::file_name).map(|s| s.to_string_lossy().to_string());
        pack.filter(|n| !n.is_empty()).or_else(folder).filter(|n| !n.is_empty()).unwrap_or_else(|| "a book".into())
    }

    /// Content loaded from files under `dir` with [`Library::load_file`]
    /// (the player app's own homebrew): note the setting each entry's
    /// `pack.toml` gives it, like [`Library::load_pack`] does.
    pub fn settings_from_folder(&mut self, dir: &Path) {
        let mut info = PackInfo::default();
        if let Ok(t) = std::fs::read_to_string(dir.join("pack.toml")) {
            info = toml::from_str(&t).unwrap_or_default();
        }
        info.id = "local".into();
        info.path = dir.to_path_buf();
        self.packs.push(info);
        self.find_nested("local", dir, dir);
        self.note_settings(dir);
        self.apply_class_additions();
    }

    /// Set (or clear) the setting of every entry whose file is under `dir`.
    fn note_settings(&mut self, dir: &Path) {
        let under: Vec<((Kind, String), PathBuf)> = self.sources.iter().filter(|(_, p)| p.starts_with(dir)).map(|(k, p)| (k.clone(), p.clone())).collect();
        for (key, src) in under {
            // the innermost pack holding the file that names a setting
            let setting = self.packs.iter().filter(|p| !p.setting.trim().is_empty() && src.starts_with(&p.path)).max_by_key(|p| p.path.components().count()).map(|p| p.setting.trim().to_string());
            match setting {
                Some(s) => self.settings.insert(key.clone(), s),
                None => self.settings.remove(&key),
            };
            // optional when any pack holding the file is; its book is the innermost pack
            let holding: Vec<&PackInfo> = self.packs.iter().filter(|p| src.starts_with(&p.path)).collect();
            let book = holding.iter().max_by_key(|p| p.path.components().count()).map(|p| p.name.trim().to_string()).filter(|n| !n.is_empty());
            match book.filter(|_| holding.iter().any(|p| p.optional) && !self.replaced.contains(&key)) {
                Some(b) => self.optional.insert(key, b),
                None => self.optional.remove(&key),
            };
        }
    }

    /// The optional book a file is in, or "" when it isn't in one: the
    /// innermost pack holding it, when any pack holding it is optional.
    pub fn optional_book_at(&self, file: &Path) -> String {
        let holding: Vec<&PackInfo> = self.packs.iter().filter(|p| file.starts_with(&p.path)).collect();
        if !holding.iter().any(|p| p.optional) {
            return String::new();
        }
        holding.iter().max_by_key(|p| p.path.components().count()).map(|p| p.name.trim().to_string()).unwrap_or_default()
    }

    /// The optional book an entry comes from, or "" when it isn't from one.
    pub fn optional_book(&self, kind: Kind, id: &str) -> &str {
        self.optional.get(&(kind, id.to_string())).map(String::as_str).unwrap_or("")
    }

    /// The setting an entry belongs to, or "" for general content.
    pub fn setting_of(&self, kind: Kind, id: &str) -> &str {
        self.settings.get(&(kind, id.to_string())).map(String::as_str).unwrap_or("")
    }

    /// A book's standard array and point-buy table become the rules' own.
    fn add_score_methods(&mut self, info: &PackInfo) {
        if !info.standard_array.is_empty() {
            self.rules.standard_array = info.standard_array.clone();
        }
        if let Some(p) = &info.point_buy {
            self.rules.point_buy = p.clone();
        }
    }

    /// Add a book's tools to the rules' list, skipping the ones already there.
    fn add_tools(&mut self, tools: &[crate::model::Tool]) {
        for t in tools {
            if !self.rules.tools.iter().any(|x| x.name.eq_ignore_ascii_case(&t.name)) {
                self.rules.tools.push(t.clone());
            }
        }
    }

    /// List the folders inside a pack that have a `pack.toml` of their own
    /// (homebrew/XGE...). Their entries were loaded with the pack already.
    fn find_nested(&mut self, root_id: &str, root: &Path, dir: &Path) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut subs: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).collect();
        subs.sort();
        for sub in subs {
            let name = sub.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            if name.starts_with('.') || name.starts_with('_') {
                continue;
            }
            let file = sub.join("pack.toml");
            if file.is_file() {
                let mut info: PackInfo = match std::fs::read_to_string(&file).map_err(anyhow::Error::from).and_then(|t| toml::from_str(&t).map_err(anyhow::Error::from)) {
                    Ok(i) => i,
                    Err(e) => {
                        self.warnings.push(format!("{}: {e:#}", file.display()));
                        PackInfo::default()
                    }
                };
                if info.name.is_empty() {
                    info.name = name.clone();
                }
                let rel: Vec<String> = sub.strip_prefix(root).unwrap_or(&sub).components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect();
                info.id = format!("{root_id}/{}", rel.join("/"));
                info.path = sub.clone();
                info.nested = true;
                self.add_tools(&info.tools);
                self.add_score_methods(&info);
                self.packs.push(info);
            }
            self.find_nested(root_id, root, &sub);
        }
    }

    /// The pack an entry came from: the innermost one holding its file.
    /// Is this entry the DM's alone: from a [`DM_FOLDER`] in its pack
    /// (homebrew/XGE/dm/items/...)? Players never get it in their lists; a
    /// copy the DM gives a character goes with that character's sheet.
    pub fn dm_only(&self, kind: Kind, id: &str) -> bool {
        let Some(src) = self.sources.get(&(kind, id.to_string())) else { return false };
        let rel = match self.pack_of(kind, id) {
            Some(p) => src.strip_prefix(&p.path).unwrap_or(src).to_path_buf(),
            // no pack: only the folders just above the file count
            None => src.components().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect(),
        };
        let folders: Vec<_> = rel.parent().map(|p| p.components().collect()).unwrap_or_default();
        folders.iter().any(|c| c.as_os_str().to_string_lossy().eq_ignore_ascii_case(DM_FOLDER))
    }

    /// The names of the creatures, to find them in a text.
    pub fn creature_names(&self) -> &crate::creature_links::Names {
        self.creature_names.get_or_init(|| crate::creature_links::Names::new(self))
    }

    /// Which creatures name which in their lore, and which are a family.
    pub fn creature_ties(&self) -> &crate::creature_ties::Ties {
        self.creature_ties.get_or_init(|| crate::creature_ties::Ties::new(self))
    }

    pub fn pack_of(&self, kind: Kind, id: &str) -> Option<&PackInfo> {
        // a weapon made into an option ("weapon_pistol") is of its weapon's pack
        if kind == Kind::Feat && !self.sources.contains_key(&(kind, id.to_string())) {
            if let Some(item) = id.strip_prefix("weapon_").filter(|_| self.feats.get(id).is_some_and(|f| f.tags.iter().any(|t| t == GENERATED))) {
                return self.pack_of(Kind::Item, item);
            }
        }
        let src = self.sources.get(&(kind, id.to_string()))?;
        self.packs.iter().filter(|p| src.starts_with(&p.path)).max_by_key(|p| p.path.components().count())
    }

    /// Is this entry from one of the packs named in `off` (a pack inside an
    /// excluded pack is excluded with it)? Returns that pack.
    pub fn excluded_pack(&self, kind: Kind, id: &str, off: &[String]) -> Option<&PackInfo> {
        if off.is_empty() {
            return None;
        }
        let p = self.pack_of(kind, id)?;
        off.iter().any(|o| p.id == *o || p.id.starts_with(&format!("{o}/"))).then_some(p)
    }

    /// The packs a campaign leaves out: those it switched off, and those off
    /// until a campaign turns them on that this one hasn't.
    pub fn off_packs(&self, s: &crate::model::CampaignSettings) -> Vec<String> {
        let mut off = s.excluded_packs.clone();
        off.extend(self.waiting_packs(s));
        off
    }

    /// The packs off until a campaign turns them on that this one hasn't:
    /// their entries are kept from the players.
    pub fn waiting_packs(&self, s: &crate::model::CampaignSettings) -> Vec<String> {
        self.packs.iter().filter(|p| p.campaign_off && !s.included_packs.contains(&p.id) && !s.excluded_packs.contains(&p.id)).map(|p| p.id.clone()).collect()
    }

    /// Is this entry kept from the players of a campaign with these settings?
    pub fn kept_from_players(&self, kind: Kind, id: &str, s: &crate::model::CampaignSettings) -> bool {
        self.excluded_pack(kind, id, &self.waiting_packs(s)).is_some()
    }

    /// The book sheets to offer, without those of the packs named in `off`.
    pub fn sheets_on(&self, off: &[String]) -> Vec<&crate::book_sheet::BookSheet> {
        let is_off = |dir: &Path| self.packs.iter().any(|p| dir.starts_with(&p.path) && off.iter().any(|o| p.id == *o || p.id.starts_with(&format!("{o}/"))));
        self.sheets.iter().filter(|b| !is_off(&b.dir)).collect()
    }

    /// Put every class (or subclass) with a `[spellcasting] list` on the
    /// `classes` of the spells it names, so the rest of the code only ever
    /// looks at `spell.classes`. Runs after each pack, so a later pack's
    /// class can list an earlier pack's spells and a spell replaced by a
    /// later pack is linked again. Safe to run more than once.
    pub fn link_class_lists(&mut self) {
        let lists: Vec<(String, Vec<String>)> = self
            .classes
            .values()
            .map(|c| (c.id.clone(), c.spellcasting.as_ref()))
            .chain(self.subclasses.values().map(|s| (s.id.clone(), s.spellcasting.as_ref())))
            .filter_map(|(id, sc)| sc.filter(|sc| !sc.list.is_empty()).map(|sc| (id, sc.list.clone())))
            .chain(self.class_additions.iter().filter(|a| !a.spells.is_empty()).map(|a| (a.class.clone(), a.spells.clone())))
            .collect();
        for (owner, ids) in lists {
            for id in ids {
                match self.spells.get_mut(&id) {
                    Some(s) if !s.classes.contains(&owner) => s.classes.push(owner.clone()),
                    Some(_) => {}
                    None => {
                        let w = format!("{owner}: spell list names unknown spell {id}");
                        if !self.warnings.contains(&w) {
                            self.warnings.push(w);
                        }
                    }
                }
            }
        }
        self.add_choice_options();
    }

    /// The tools, languages and weapons of the rules and items as options a
    /// feature can offer (Skilled, Linguist, Weapon Master): feats tagged
    /// `tool_choice` (and `tool_artisan`, `tool_instrument`, `tool_gaming`,
    /// `tool_other` by group), `language_choice` and `weapon_choice` (and
    /// `weapon_simple`, `weapon_martial`). Made again on every run, so they
    /// follow the rules a later pack brings; a feat a pack writes with the
    /// same id wins.
    fn add_choice_options(&mut self) {
        self.feats.retain(|_, f| !f.tags.iter().any(|t| t == GENERATED));
        let key = |s: &str| s.trim().to_lowercase().replace([' ', '-'], "_");
        let id_part = |s: &str| key(s).chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').collect::<String>();
        let mut made: Vec<Feat> = Vec::new();
        for (k, name) in ABILITY_KEYS.iter().zip(["Strength", "Dexterity", "Constitution", "Intelligence", "Wisdom", "Charisma"]) {
            made.push(Feat {
                id: format!("ability_increase_{k}"),
                name: format!("+1 {name}"),
                description: format!("Your {name} score increases by 1 (max 20)."),
                modifiers: vec![Modifier::new(format!("ability.{k}"), ModOp::Add, "1")],
                tags: vec!["option".into(), GENERATED.into(), "ability_choice".into(), format!("ability_{k}")],
                ..Default::default()
            });
            // the ability a feat's spells are cast with, when the feat lets the player choose
            made.push(Feat {
                id: format!("casting_{k}"),
                name: name.to_string(),
                description: format!("You cast this feat's spells with {name}."),
                tags: vec!["option".into(), GENERATED.into(), "casting_choice".into(), format!("casting_{k}")],
                ..Default::default()
            });
        }
        for t in &self.rules.tools {
            let group = if t.group.is_empty() { "other" } else { t.group.as_str() };
            made.push(Feat {
                id: crate::model::tool_option_id(&t.name),
                name: t.name.clone(),
                description: format!("You gain proficiency with {}.", t.name),
                modifiers: vec![Modifier::new(format!("proficiency.tool.{}", key(&t.name)), ModOp::Grant, "")],
                tags: vec!["option".into(), GENERATED.into(), "tool_choice".into(), format!("tool_{group}")],
                ..Default::default()
            });
        }
        for l in &self.rules.languages {
            made.push(Feat {
                id: format!("language_{}", id_part(l)),
                name: l.clone(),
                description: format!("You can speak, read and write {l}."),
                modifiers: vec![Modifier::new(format!("proficiency.language.{}", key(l)), ModOp::Grant, "")],
                tags: vec!["option".into(), GENERATED.into(), "language_choice".into()],
                ..Default::default()
            });
        }
        for item in self.items.values().filter(|i| !i.hidden && (i.rarity.is_empty() || i.rarity.eq_ignore_ascii_case("common") || i.rarity.eq_ignore_ascii_case("mundane"))) {
            let Some(w) = &item.weapon else { continue };
            let cat = w.category.to_lowercase();
            if cat != "simple" && cat != "martial" {
                continue;
            }
            made.push(Feat {
                id: format!("weapon_{}", item.id),
                name: item.name.clone(),
                description: format!("You are proficient with the {}.", item.name.to_lowercase()),
                modifiers: vec![Modifier::new(format!("proficiency.weapon.{}", item.id), ModOp::Grant, "")],
                tags: vec!["option".into(), GENERATED.into(), "weapon_choice".into(), format!("weapon_{cat}")],
                ..Default::default()
            });
        }
        for f in made {
            self.feats.entry(f.id.clone()).or_insert(f);
        }
    }

    fn walk(&mut self, dir: &Path, kind: Option<Kind>) -> Result<()> {
        let mut entries: Vec<_> = std::fs::read_dir(dir)?.filter_map(|e| e.ok()).collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || name.starts_with('_') {
                continue;
            }
            if path.is_dir() && (name.eq_ignore_ascii_case(crate::drawing::DRAWINGS_FOLDER) || name.eq_ignore_ascii_case(crate::drawing::BRUSHES_FOLDER)) {
                continue; // the map maker's, not content
            }
            if path.is_dir() && name.eq_ignore_ascii_case(crate::modules::FOLDER) {
                // adventures are the DM's: only its folder stays out of what players get
                if !dir.file_name().is_some_and(|d| d.to_string_lossy().eq_ignore_ascii_case(DM_FOLDER)) {
                    self.warnings.push(format!("{}: a book's modules go in its dm/modules folder", path.display()));
                    continue;
                }
                let (found, w) = crate::modules::load_folder(&path, &book_above(&path));
                self.warnings.extend(w);
                for m in found {
                    if self.modules.iter().any(|x| x.id == m.id) {
                        self.warnings.push(format!("{}: another book has a module of this folder's name", m.dir.display()));
                    } else {
                        self.modules.push(m);
                    }
                }
                continue;
            }
            if path.is_dir() && name.eq_ignore_ascii_case(crate::tokens::TOKENS_FOLDER) {
                // pictures for the map, not content
                for t in crate::tokens::scan(&path) {
                    self.tokens.insert(t.id.clone(), t);
                }
            } else if path.is_dir() && (name.eq_ignore_ascii_case(crate::tarot::TAROT_FOLDER) || name.eq_ignore_ascii_case(crate::encounter_cards::ENCOUNTER_FOLDER) || name.eq_ignore_ascii_case(crate::book_maps::MAPS_FOLDER) || name.eq_ignore_ascii_case(crate::fateweaving::FATE_FOLDER) || name.eq_ignore_ascii_case(crate::book_sheet::SHEET_FOLDER)) {
                // a deck of cards (tarot, chance encounters) or battle maps, not content of a kind
                let book = std::fs::read_to_string(dir.join("pack.toml"))
                    .ok()
                    .and_then(|t| toml::from_str::<PackInfo>(&t).ok())
                    .map(|p| p.name)
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| dir.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default());
                let w = if name.eq_ignore_ascii_case(crate::book_maps::MAPS_FOLDER) {
                    let (maps, w) = crate::book_maps::load_folder(&path, &book);
                    self.maps.extend(maps);
                    w
                } else if name.eq_ignore_ascii_case(crate::book_sheet::SHEET_FOLDER) {
                    let (sheets, w) = crate::book_sheet::load_folder(&path, &book);
                    self.sheets.extend(sheets);
                    w
                } else if name.eq_ignore_ascii_case(crate::fateweaving::FATE_FOLDER) { self.fateweaving.load_folder(&path, &book) } else if name.eq_ignore_ascii_case(crate::tarot::TAROT_FOLDER) { self.tarot.load_folder(&path, &book) } else { self.encounter_cards.load_folder(&path, &book) };
                self.warnings.extend(w);
            } else if path.is_dir() {
                let k = Kind::from_folder(&name).or(kind);
                self.walk(&path, k)?;
            } else if path.extension().map(|e| e == "toml").unwrap_or(false) {
                if name == "pack.toml" || name == "rules.toml" {
                    continue;
                }
                if name == crate::creature_book::TABLE_FILE {
                    match std::fs::read_to_string(&path).map_err(anyhow::Error::from).and_then(|t| crate::creature_book::BookTable::parse(&t)) {
                        Ok(t) => self.creature_table = Some(t),
                        Err(e) => self.warnings.push(format!("{}: {e:#}", path.display())),
                    }
                    continue;
                }
                if name == crate::creature_lore::FILE {
                    match std::fs::read_to_string(&path).map_err(anyhow::Error::from).and_then(|t| crate::creature_lore::parse(&t)) {
                        Ok(mut l) => {
                            // packs inside a pack are listed after their files are read, so ask the folders
                            let book = book_above(&path);
                            l.iter_mut().for_each(|x| x.book = book.clone());
                            std::sync::Arc::make_mut(&mut self.creature_lore).extend(l);
                        }
                        Err(e) => self.warnings.push(format!("{}: {e:#}", path.display())),
                    }
                    continue;
                }
                if name == crate::works_with::FILE {
                    match std::fs::read_to_string(&path).map_err(anyhow::Error::from).and_then(|t| crate::works_with::WorksWith::parse(&t)) {
                        Ok(w) => self.works_with.extend(w),
                        Err(e) => self.warnings.push(format!("{}: {e:#}", path.display())),
                    }
                    continue;
                }
                if name == crate::creature_templates::FILE {
                    match std::fs::read_to_string(&path).map_err(anyhow::Error::from).and_then(|t| crate::creature_templates::parse(&t)) {
                        Ok(l) => {
                            let book = book_above(&path);
                            let all = std::sync::Arc::make_mut(&mut self.creature_templates);
                            for mut t in l.template {
                                t.book = book.clone();
                                all.retain(|x| x.id != t.id);
                                all.push(t);
                            }
                            self.creature_additions.extend(l.addition.into_iter().map(|a| crate::creature_templates::Addition { book: book.clone(), ..a }));
                        }
                        Err(e) => self.warnings.push(format!("{}: {e:#}", path.display())),
                    }
                    continue;
                }
                if crate::traps::FILES.contains(&name.as_str()) {
                    match std::fs::read_to_string(&path).map_err(anyhow::Error::from).and_then(|t| crate::traps::parse(&t)) {
                        Ok(ts) => {
                            for t in ts {
                                self.traps.insert(t.id.clone(), t);
                            }
                        }
                        Err(e) => self.warnings.push(format!("{}: {e:#}", path.display())),
                    }
                    continue;
                }
                if name == crate::higher_start::FILE {
                    match std::fs::read_to_string(&path).map_err(anyhow::Error::from).and_then(|t| crate::higher_start::HigherStart::parse(&t)) {
                        Ok(h) => self.higher_start.add(h),
                        Err(e) => self.warnings.push(format!("{}: {e:#}", path.display())),
                    }
                    continue;
                }
                if name == crate::optional_rules::FILE {
                    match std::fs::read_to_string(&path).map_err(anyhow::Error::from).and_then(|t| crate::optional_rules::OptionalRules::parse(&t)) {
                        Ok(r) => self.optional_rules.add(r),
                        Err(e) => self.warnings.push(format!("{}: {e:#}", path.display())),
                    }
                    continue;
                }
                if name == crate::difficulty::FILE {
                    match std::fs::read_to_string(&path).map_err(anyhow::Error::from).and_then(|t| crate::difficulty::Table::parse(&t)) {
                        Ok(t) => self.difficulty = Some(t),
                        Err(e) => self.warnings.push(format!("{}: {e:#}", path.display())),
                    }
                    continue;
                }
                if name == crate::loyalty::FILE {
                    match std::fs::read_to_string(&path).map_err(anyhow::Error::from).and_then(|t| crate::loyalty::LoyaltyRules::parse(&t)) {
                        Ok(l) => self.loyalty = l,
                        Err(e) => self.warnings.push(format!("{}: {e:#}", path.display())),
                    }
                    continue;
                }
                if name == crate::sidekicks::FILE {
                    match std::fs::read_to_string(&path).map_err(anyhow::Error::from).and_then(|t| crate::sidekicks::SidekickRules::parse(&t)) {
                        Ok(r) => self.sidekicks.add(r),
                        Err(e) => self.warnings.push(format!("{}: {e:#}", path.display())),
                    }
                    continue;
                }
                if name == crate::item_power::FILE {
                    match std::fs::read_to_string(&path).map_err(anyhow::Error::from).and_then(|t| crate::item_power::ItemPower::parse(&t)) {
                        Ok(p) => self.item_power.add(p),
                        Err(e) => self.warnings.push(format!("{}: {e:#}", path.display())),
                    }
                    continue;
                }
                if name == crate::downtime::FILE {
                    match std::fs::read_to_string(&path).map_err(anyhow::Error::from).and_then(|t| crate::downtime::Downtime::parse(&t)) {
                        Ok(d) => self.downtime.add(d),
                        Err(e) => self.warnings.push(format!("{}: {e:#}", path.display())),
                    }
                    continue;
                }
                if name == crate::conditions::FILE {
                    match std::fs::read_to_string(&path).map_err(anyhow::Error::from).and_then(|t| crate::conditions::parse(&t)) {
                        Ok(cs) => {
                            let book = self.optional_book_at(&path);
                            for mut c in cs {
                                c.book = book.clone();
                                c.source = path.to_path_buf();
                                let key = c.key();
                                if !self.rules.conditions.contains(&key) {
                                    self.rules.conditions.push(key.clone());
                                }
                                self.condition_rules.insert(key, c);
                            }
                        }
                        Err(e) => self.warnings.push(format!("{}: {e:#}", path.display())),
                    }
                    continue;
                }
                if name == crate::tools::FILE {
                    match std::fs::read_to_string(&path).map_err(anyhow::Error::from).and_then(|t| crate::tools::Tools::parse(&t)) {
                        Ok(t) => self.tools.add(t),
                        Err(e) => self.warnings.push(format!("{}: {e:#}", path.display())),
                    }
                    continue;
                }
                if name == crate::weather::TABLE_FILE {
                    match std::fs::read_to_string(&path).map_err(anyhow::Error::from).and_then(|t| crate::weather::WeatherTables::parse(&t)) {
                        Ok(t) => self.weather = Some(t),
                        Err(e) => self.warnings.push(format!("{}: {e:#}", path.display())),
                    }
                    continue;
                }
                if name == crate::treasure::TABLE_FILE {
                    match std::fs::read_to_string(&path).map_err(anyhow::Error::from).and_then(|t| crate::treasure::TreasureTables::parse(&t)) {
                        Ok(t) => {
                            self.warnings.extend(t.problems().into_iter().map(|p| format!("{}: {p}", path.display())));
                            self.treasure = Some(t);
                        }
                        Err(e) => self.warnings.push(format!("{}: {e:#}", path.display())),
                    }
                    continue;
                }
                if let Err(e) = self.load_file(&path, kind) {
                    self.warnings.push(format!("{}: {e:#}", path.display()));
                }
            }
        }
        Ok(())
    }

    /// Load one file. It holds either a single entry, or several under an
    /// `[[entries]]` array (or `[[items]]`, `[[spells]]`... matching its kind).
    pub fn load_file(&mut self, path: &Path, kind_hint: Option<Kind>) -> Result<()> {
        let text = std::fs::read_to_string(path)?;
        let probe: KindProbe = toml::from_str(&text).context("not valid TOML")?;
        let kind = match probe.kind.as_deref().and_then(Kind::from_folder) {
            Some(k) => k,
            None => kind_hint.context("file is not inside a content folder and has no `kind = \"...\"` key")?,
        };
        let table: toml::Table = toml::from_str(&text).context("not valid TOML")?;
        if kind == Kind::Class && table.contains_key("add_to") {
            let mut add: ClassAddition = toml::from_str(&text).context("reading the features to add")?;
            add.source = path.to_path_buf();
            self.class_additions.retain(|a| a.source != add.source);
            self.class_additions.push(add);
            self.apply_class_additions();
            return Ok(());
        }
        let multi = table
            .get("entries")
            .or_else(|| table.get(kind.folder()))
            .and_then(|v| v.as_array())
            .cloned();
        match multi {
            Some(list) => {
                for (i, v) in list.iter().enumerate() {
                    let sub = toml::to_string(v).context("re-serializing entry")?;
                    match parse_entry(kind, &sub) {
                        Ok(entry) => self.insert(entry, Some(path.to_path_buf())),
                        Err(e) => self.warnings.push(format!("{} entry #{}: {e:#}", path.display(), i + 1)),
                    }
                }
            }
            None => {
                let entry = parse_entry(kind, &text)?;
                self.insert(entry, Some(path.to_path_buf()));
            }
        }
        Ok(())
    }

    pub fn insert(&mut self, entry: Entry, source: Option<PathBuf>) {
        let kind = entry.kind();
        let id = entry.id().to_string();
        if id.is_empty() {
            self.warnings.push(format!("{} entry without id skipped ({:?})", kind.label(), source));
            return;
        }
        // an entry with this id from somewhere else is being replaced: an
        // optional book's replacement stays in (see `note_settings`). One
        // from an optional book itself doesn't count: the phone loads its own
        // copy of a book the DM sent, and the book stays optional
        let key = (kind, id.clone());
        if self.get(kind, &id).is_some() && self.sources.get(&key) != source.as_ref() && !self.optional.contains_key(&key) {
            self.replaced.insert(key);
        }
        match entry {
            Entry::Species(x) => {
                self.species.insert(id.clone(), x);
            }
            Entry::Class(x) => {
                self.classes.insert(id.clone(), x);
                if self.class_additions.iter().any(|a| a.class == id) {
                    self.apply_class_additions();
                }
            }
            Entry::Subclass(x) => {
                self.subclasses.insert(id.clone(), x);
            }
            Entry::Background(x) => {
                self.backgrounds.insert(id.clone(), x);
            }
            Entry::Item(x) => {
                self.items.insert(id.clone(), x);
            }
            Entry::Feat(x) => {
                self.feats.insert(id.clone(), x);
            }
            Entry::Spell(mut x) => {
                x.tidy();
                self.spells.insert(id.clone(), x);
            }
            Entry::SettingFeature(x) => {
                self.setting_features.insert(id.clone(), x);
            }
            Entry::Creature(x) => {
                if self.creature_names.get().is_some() {
                    self.creature_names = Default::default();
                    self.creature_ties = Default::default();
                }
                self.creatures.insert(id.clone(), x);
                if self.creature_additions.iter().any(|a| a.creatures.contains(&id)) {
                    self.apply_creature_additions();
                }
            }
            Entry::Extra(x) => {
                self.extras.insert(id.clone(), x);
            }
        }
        if let Some(p) = source {
            self.sources.insert((kind, id), p);
        }
    }

    pub fn get(&self, kind: Kind, id: &str) -> Option<Entry> {
        Some(match kind {
            Kind::Species => Entry::Species(self.species.get(id)?.clone()),
            Kind::Class => Entry::Class(self.classes.get(id)?.clone()),
            Kind::Subclass => Entry::Subclass(self.subclasses.get(id)?.clone()),
            Kind::Background => Entry::Background(self.backgrounds.get(id)?.clone()),
            Kind::Item => Entry::Item(self.items.get(id)?.clone()),
            Kind::Feat => Entry::Feat(self.feats.get(id)?.clone()),
            Kind::Spell => Entry::Spell(self.spells.get(id)?.clone()),
            Kind::Creature => Entry::Creature(self.creatures.get(id)?.clone()),
            Kind::SettingFeature => Entry::SettingFeature(self.setting_features.get(id)?.clone()),
            Kind::Extra => Entry::Extra(self.extras.get(id)?.clone()),
        })
    }

    /// (id, name) pairs sorted by name.
    pub fn list(&self, kind: Kind) -> Vec<(String, String)> {
        let mut v: Vec<(String, String)> = match kind {
            Kind::Species => self.species.values().map(|x| (x.id.clone(), x.name.clone())).collect(),
            Kind::Class => self.classes.values().map(|x| (x.id.clone(), x.name.clone())).collect(),
            Kind::Subclass => self.subclasses.values().map(|x| (x.id.clone(), x.name.clone())).collect(),
            Kind::Background => self.backgrounds.values().map(|x| (x.id.clone(), x.name.clone())).collect(),
            Kind::Item => self.items.values().map(|x| (x.id.clone(), x.name.clone())).collect(),
            Kind::Feat => self.feats.values().map(|x| (x.id.clone(), x.name.clone())).collect(),
            Kind::Spell => self.spells.values().map(|x| (x.id.clone(), x.name.clone())).collect(),
            Kind::Creature => self.creatures.values().filter(|x| !crate::calling::made(&x.id)).map(|x| (x.id.clone(), x.name.clone())).collect(),
            Kind::SettingFeature => self.setting_features.values().map(|x| (x.id.clone(), x.name.clone())).collect(),
            Kind::Extra => self.extras.values().map(|x| (x.id.clone(), x.name.clone())).collect(),
        };
        v.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
        v
    }

    pub fn count(&self, kind: Kind) -> usize {
        match kind {
            Kind::Species => self.species.len(),
            Kind::Class => self.classes.len(),
            Kind::Subclass => self.subclasses.len(),
            Kind::Background => self.backgrounds.len(),
            Kind::Item => self.items.len(),
            Kind::Feat => self.feats.len(),
            Kind::Spell => self.spells.len(),
            Kind::Creature => self.creatures.keys().filter(|id| !crate::calling::made(id)).count(),
            Kind::SettingFeature => self.setting_features.len(),
            Kind::Extra => self.extras.len(),
        }
    }

    pub fn subclasses_of(&self, class_id: &str) -> Vec<&Subclass> {
        self.subclasses.values().filter(|s| s.class == class_id).collect()
    }

    pub fn spells_for_class(&self, class_id: &str) -> Vec<&Spell> {
        let mut v: Vec<&Spell> = self.spells.values().filter(|s| s.classes.iter().any(|c| c == class_id)).collect();
        v.sort_by(|a, b| a.level.cmp(&b.level).then_with(|| a.name.cmp(&b.name)));
        v
    }

    pub fn source_of(&self, kind: Kind, id: &str) -> Option<&PathBuf> {
        self.sources.get(&(kind, id.to_string()))
    }

    /// Write an entry as TOML into `pack_dir/<kind folder>/<id>.toml`.
    pub fn save_entry(&mut self, entry: &Entry, pack_dir: &Path) -> Result<PathBuf> {
        let folder = pack_dir.join(entry.kind().folder());
        std::fs::create_dir_all(&folder)?;
        let path = folder.join(format!("{}.toml", entry.id()));
        std::fs::write(&path, entry_to_toml(entry)?)?;
        self.insert(entry.clone(), Some(path.clone()));
        self.link_class_lists();
        Ok(path)
    }
}

/// A magic item made from `base`: the base's weapon or armor stats, weight
/// and kind, with the magic item's name, rarity, text and modifiers, and its
/// bonus added. `named` adds the base to the name ("Flame Tongue (Rapier)").
pub fn made_from(magic: &Item, base: &Item, named: bool) -> Item {
    let mut it = base.clone();
    it.id = magic.id.clone();
    it.name = if named { format!("{} ({})", magic.name, base.name) } else { magic.name.clone() };
    it.description = magic.description.clone();
    it.cost = magic.cost.clone();
    it.rarity = magic.rarity.clone();
    it.requires_attunement = magic.requires_attunement;
    it.cursed = magic.cursed;
    it.attunement_by = magic.attunement_by.clone();
    it.modifiers = magic.modifiers.clone();
    it.tags = magic.tags.clone();
    it.hidden = magic.hidden;
    it.picture = magic.picture.clone();
    it.audio = magic.audio.clone();
    it.base = magic.base.clone();
    it.bonus = magic.bonus;
    it.charges = magic.charges.clone();
    it.on_use = magic.on_use.clone();
    if magic.weight > 0.0 {
        it.weight = magic.weight;
    }
    if let Some(w) = &mut it.weapon {
        w.bonus += magic.bonus;
    }
    if let Some(a) = &mut it.armor {
        a.bonus += magic.bonus;
        // mithral: no Stealth disadvantage and no Strength requirement
        if magic.description.to_lowercase().contains("version of the armor doesn") {
            a.stealth_disadvantage = false;
            a.strength_requirement = 0;
        }
    }
    it
}

pub fn parse_entry(kind: Kind, text: &str) -> Result<Entry> {
    Ok(match kind {
        Kind::Species => Entry::Species(toml::from_str(text)?),
        Kind::Class => Entry::Class(toml::from_str(text)?),
        Kind::Subclass => Entry::Subclass(toml::from_str(text)?),
        Kind::Background => Entry::Background(toml::from_str(text)?),
        Kind::Item => Entry::Item(toml::from_str(text)?),
        Kind::Feat => Entry::Feat(toml::from_str(text)?),
        Kind::Spell => Entry::Spell(toml::from_str(text)?),
        Kind::Creature => Entry::Creature(toml::from_str(text)?),
        Kind::SettingFeature => Entry::SettingFeature(toml::from_str(text)?),
        Kind::Extra => Entry::Extra(toml::from_str(text)?),
    })
}

/// Serialize an entry to TOML without the internal `kind` tag.
pub fn entry_to_toml(entry: &Entry) -> Result<String> {
    Ok(match entry {
        Entry::Species(x) => toml::to_string_pretty(x)?,
        Entry::Class(x) => {
            // what books add stays in the books' own files
            let mut own = x.clone();
            own.features.retain(|f| f.added_by.is_empty());
            toml::to_string_pretty(&own)?
        }
        Entry::Subclass(x) => toml::to_string_pretty(x)?,
        Entry::Background(x) => toml::to_string_pretty(x)?,
        Entry::Item(x) => toml::to_string_pretty(x)?,
        Entry::Feat(x) => toml::to_string_pretty(x)?,
        Entry::Spell(x) => toml::to_string_pretty(x)?,
        Entry::Creature(x) => {
            let mut own = x.clone();
            own.traits.retain(|f| f.added_by.is_empty());
            own.actions.retain(|f| f.added_by.is_empty());
            own.lair = own.lair.filter(|l| l.added_by.is_empty());
            if let Some(l) = &mut own.lair {
                l.actions.retain(|f| f.added_by.is_empty());
            }
            toml::to_string_pretty(&own)?
        }
        Entry::SettingFeature(x) => toml::to_string_pretty(x)?,
        Entry::Extra(x) => toml::to_string_pretty(x)?,
    })
}

/// A starter file for a new entry of the given kind, with comments.
pub fn template(kind: Kind, id: &str, name: &str) -> String {
    match kind {
        Kind::Species => format!(
            "id = \"{id}\"\nname = \"{name}\"\nsize = \"Medium\"\nspeed = 30\ndarkvision = 0\nlanguages = [\"Common\"]\ndescription = \"\"\n\n# [[modifiers]]\n# target = \"ability.con\"\n# op = \"add\"\n# value = \"2\"\n\n# [[traits]]\n# name = \"Keen Senses\"\n# description = \"You have proficiency in the Perception skill.\"\n# modifiers = [{{ target = \"proficiency.skill.perception\", op = \"grant\" }}]\n"
        ),
        Kind::Class => format!(
            "id = \"{id}\"\nname = \"{name}\"\nhit_die = 8\nprimary_abilities = [\"str\"]\nsaving_throws = [\"str\", \"con\"]\narmor_proficiencies = [\"light\", \"medium\", \"shields\"]\nweapon_proficiencies = [\"simple\", \"martial\"]\nsubclass_level = 3\nsubclass_label = \"Archetype\"\ndescription = \"\"\n\n[skill_choices]\ncount = 2\nfrom = [\"athletics\", \"perception\"]\n\n[[features]]\nname = \"Example Feature\"\nlevel = 1\ndescription = \"What it does.\"\n# modifiers = [{{ target = \"ac\", op = \"add\", value = \"1\" }}]\n\n# [spellcasting]\n# ability = \"wis\"\n# progression = \"full\"\n# prepared = \"max(1, wis_mod + class.{id}.level)\"\n# cantrips_known = [3,3,3,4,4,4,4,4,4,5,5,5,5,5,5,5,5,5,5,5]\n"
        ),
        Kind::Subclass => format!(
            "id = \"{id}\"\nname = \"{name}\"\nclass = \"fighter\"\ndescription = \"\"\n\n[[features]]\nname = \"Example Feature\"\nlevel = 3\ndescription = \"\"\n"
        ),
        Kind::Background => format!(
            "id = \"{id}\"\nname = \"{name}\"\nskill_proficiencies = [\"insight\", \"religion\"]\ntool_proficiencies = []\nlanguages = []\nlanguage_choices = 2\nstarting_equipment = [\"holy symbol\", \"15 gp\"]\ndescription = \"\"\n\n[feature]\nname = \"Feature Name\"\ndescription = \"\"\n"
        ),
        Kind::Item => format!(
            "id = \"{id}\"\nname = \"{name}\"\nkind = \"weapon\"   # weapon | armor | shield | gear | consumable | wondrous | tool\ncost = \"15 gp\"\nweight = 3.0\nrarity = \"common\"\nrequires_attunement = false\ndescription = \"\"\n\n[weapon]\ndamage = \"1d8\"\ndamage_type = \"slashing\"\ncategory = \"martial\"   # simple | martial\nkind = \"melee\"         # melee | ranged\nproperties = [\"versatile\"]\nversatile = \"1d10\"\nbonus = 0\n\n# [armor]\n# base_ac = 14\n# category = \"medium\"\n# dex_cap = 2\n# strength_requirement = 0\n# stealth_disadvantage = false\n\n# [[modifiers]]      # applied while equipped\n# target = \"ac\"\n# op = \"add\"\n# value = \"1\"\n"
        ),
        Kind::Feat => format!(
            "id = \"{id}\"\nname = \"{name}\"\nprerequisite = \"\"\ndescription = \"\"\n\n[[modifiers]]\ntarget = \"hp.max\"\nop = \"add\"\nvalue = \"2 * level\"\n"
        ),
        Kind::Spell => format!(
            "id = \"{id}\"\nname = \"{name}\"\nlevel = 1\nschool = \"evocation\"\ncasting_time = \"1 action\"\nrange = \"120 feet\"\ncomponents = \"V, S\"\nduration = \"Instantaneous\"\nconcentration = false\nritual = false\nclasses = [\"wizard\"]\ndamage = \"3d8\"\ndamage_type = \"fire\"\nsave = \"\"\nattack = true\ndescription = \"\"\nhigher_levels = \"\"\n\n# [area]\n# shape = \"sphere\"   # sphere | cube | cone | line | cylinder\n# size = 20\n"
        ),
        Kind::SettingFeature => format!(
            "id = \"{id}\"\nname = \"{name}\"\ncategory = \"Dark Bargain\"   # how the book groups it: Dark Bargain, Chaotic Curse, Tarot Card...\nprerequisite = \"\"\ndescription = \"\"\ncost = \"\"                     # the price or drawback, shown after the description\n\n# [[modifiers]]                 # applied while the character has it\n# target = \"save.wis\"\n# op = \"add\"\n# value = \"1\"\n\n# [[features]]                  # picks, limited uses, attacks\n# name = \"Boon\"\n# description = \"\"\n"
        ),
        Kind::Extra => format!(
            "id = \"{id}\"\nname = \"{name}\"\ndescription = \"\"\nmode = \"table\"   # list | deck | table\ndie = \"1d6\"      # a table's dice; left out, a die as big as the highest roll\nhidden = true    # DM only; false lets players read it\n\n[[rows]]\nname = \"First\"\nroll = \"1-3\"\ntext = \"\"\n# picture = \"first.png\"   # a file beside this one\n# dm_notes = \"\"           # never sent to players\n\n[[rows]]\nname = \"Second\"\nroll = \"4-6\"\ntext = \"\"\n"
        ),
        Kind::Creature => format!(
            "id = \"{id}\"\nname = \"{name}\"\nsize = \"Medium\"\nkind = \"humanoid\"\nalignment = \"neutral\"\nac = 13\nac_note = \"leather armor\"\nhp = 11\nhp_formula = \"2d8 + 2\"\ncr = \"1/4\"\nxp = 50\nsenses = [\"darkvision 60 ft.\", \"passive Perception 10\"]\nlanguages = [\"Common\"]\ndescription = \"\"\n\n[speed]\nwalk = 30\n\n[abilities]\nstr = 12\ndex = 14\ncon = 12\nint = 10\nwis = 10\ncha = 8\n\n[skills]\nstealth = 4\n\n[[traits]]\nname = \"Nimble Escape\"\ndescription = \"Can take the Disengage or Hide action as a bonus action.\"\n\n[[actions]]\nname = \"Scimitar\"\ndescription = \"Melee Weapon Attack.\"\nattack = {{ to_hit = 4, reach = \"reach 5 ft.\", damage = \"1d6 + 2\", damage_type = \"slashing\" }}\n"
        ),
    }
}
