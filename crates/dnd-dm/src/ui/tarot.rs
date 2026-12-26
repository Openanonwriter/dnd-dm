//! The tarot deck a book brings (see `dnd_core::tarot`): draw cards for a
//! reading, give each character their Fated Tarot card, draw a Chaotic
//! Curse, and look through the deck card by card.

use crate::app::DmApp;
use crate::ui::theme;
use dnd_core::model::Character;
use dnd_core::rng::Rng;
use dnd_core::tarot::{self, Deck, Drawn, Pile, TarotCard};
use dnd_core::Library;
use eframe::egui;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// A card's height for its width (the pictures are 900 × 1543).
const TALL: f32 = 1543.0 / 900.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Readings,
    Deck,
    /// The book's chance encounter cards.
    Encounters,
    /// The book's Threads of Fate.
    Fate,
}

pub struct TarotState {
    pub tab: Tab,
    /// The Fateweaving tab.
    pub fate: crate::ui::fateweaving::FateState,
    /// The deck page shows this group ("" for every card).
    pub group: String,
    /// The card open on the deck page.
    pub selected: Option<String>,
    pub pile: Pile,
    pub count: usize,
    pub reversals: bool,
    /// Drawn cards stay out of the deck until shuffled back.
    pub keep_out: bool,
    /// The cards on the table from the last draw.
    pub drawn: Vec<Drawn>,
    /// Cards out of the deck.
    pub out: Vec<String>,
    /// The last quick reading: the d12 roll and the card.
    pub quick: Option<(u32, String)>,
    /// A card picked by hand for a character's Fated Tarot Reading.
    pub fated_pick: HashMap<String, String>,
    /// The last curse drawn, and who it is for.
    pub curse: Option<Drawn>,
    pub curse_for: String,
    /// What the last button did.
    pub note: String,
    /// The encounter card open, the ones drawn so far, the party's level
    /// its creatures are for (0: the campaign's), and what to open on the
    /// Content screen.
    pub encounter: Option<String>,
    pub encounters_out: Vec<String>,
    pub party_level: u32,
    pub open: Option<(dnd_core::Kind, String)>,
    textures: Textures,
    rng: Rng,
}

impl Default for TarotState {
    fn default() -> Self {
        Self {
            tab: Tab::Readings,
            fate: Default::default(),
            group: String::new(),
            selected: None,
            pile: Pile::All,
            count: 3,
            reversals: true,
            keep_out: true,
            drawn: Vec::new(),
            out: Vec::new(),
            quick: None,
            fated_pick: HashMap::new(),
            curse: None,
            curse_for: String::new(),
            note: String::new(),
            encounter: None,
            encounters_out: Vec::new(),
            party_level: 0,
            open: None,
            textures: Textures::default(),
            rng: Rng::from_time(),
        }
    }
}

impl TarotState {
    /// Picture-taking runs: cards on the table, a quick reading and a curse.
    pub fn shot_draw(&mut self, lib: &Library, n: usize) {
        self.rng = Rng::seeded(18);
        self.drawn = tarot::draw(&lib.tarot, Pile::All, n, true, &[], &mut self.rng);
        if let Some(d) = self.drawn.get_mut(1) {
            d.reversed = true;
        }
        if let Some(c) = lib.tarot.cards.iter().find(|c| c.short_roll == 10) {
            self.quick = Some((10, c.id.clone()));
        }
        let d = Drawn { card: "the_moon".into(), reversed: true };
        if lib.setting_features.contains_key(&tarot::curse_id(&d)) {
            self.curse = Some(d);
        }
    }
}

/// Card pictures loaded for drawing.
#[derive(Default)]
pub struct Textures {
    loaded: HashMap<PathBuf, Option<egui::TextureHandle>>,
}

impl Textures {
    pub fn get(&mut self, ctx: &egui::Context, path: &Path) -> Option<egui::TextureHandle> {
        if let Some(t) = self.loaded.get(path) {
            return t.clone();
        }
        let tex = image::open(path).ok().map(|img| {
            let rgba = img.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let pixels = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
            // mipmaps, so a big picture drawn small isn't grainy
            ctx.load_texture(path.display().to_string(), pixels, egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR })
        });
        self.loaded.insert(path.to_path_buf(), tex.clone());
        tex
    }
}

/// A card's picture, `width` wide, upside down when reversed. Only a card
/// on screen is loaded.
fn picture(ui: &mut egui::Ui, tex: &mut Textures, card: &TarotCard, width: f32, reversed: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, width * TALL), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        match card.image_path.as_deref().and_then(|p| tex.get(ui.ctx(), p)) {
            Some(t) => {
                let mut img = egui::Image::new(&t).corner_radius(width / 18.0);
                if reversed {
                    img = img.rotate(std::f32::consts::PI, egui::Vec2::splat(0.5));
                }
                img.paint_at(ui, rect);
            }
            None => {
                ui.painter().rect_filled(rect, 6.0, theme::CARD_HI);
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, &card.name, egui::FontId::proportional(12.0), theme::TEXT);
            }
        }
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// "The Moon (reversed)".
fn drawn_name(card: &TarotCard, d: &Drawn) -> String {
    if d.reversed {
        format!("{} (reversed)", card.name)
    } else {
        card.name.clone()
    }
}

/// The Fated Tarot cards every character in the campaign has.
fn fated_taken(chars: &[Character]) -> Vec<String> {
    chars.iter().flat_map(|c| c.fated_tarot.iter().cloned()).collect()
}

/// A curse card can be drawn when its curse is one this library has and no
/// character in the campaign has it yet.
fn curse_free(lib: &Library, chars: &[Character], d: &Drawn) -> bool {
    let id = tarot::curse_id(d);
    lib.setting_features.contains_key(&id) && !chars.iter().any(|c| c.setting_features.contains(&id))
}

pub fn show(app: &mut DmApp, ui: &mut egui::Ui) {
    let world = app.world.clone();
    let mut guard = world.write().unwrap();
    let w = &mut *guard;
    let st = &mut app.tarot;
    let lib = &w.library;
    let deck = &lib.tarot;
    ui.horizontal(|ui| {
        ui.heading(if deck.name.is_empty() { "Tarot" } else { deck.name.as_str() });
        if !deck.book.is_empty() {
            ui.label(theme::muted(format!("from {}", deck.book)));
        }
    });
    let encounters = &lib.encounter_cards;
    let fateweaving = &lib.fateweaving;
    if deck.is_empty() && encounters.is_empty() && fateweaving.is_empty() {
        ui.add_space(8.0);
        ui.label("No tarot deck is loaded. A book brings one in a tarot/ folder: the cards in .toml files, with their pictures (see docs/CONTENT_FORMAT.md).");
        return;
    }
    if deck.is_empty() && matches!(st.tab, Tab::Readings | Tab::Deck) {
        st.tab = if encounters.is_empty() { Tab::Fate } else { Tab::Encounters };
    }
    ui.horizontal(|ui| {
        if !deck.is_empty() {
            if theme::chip(ui, st.tab == Tab::Readings, "Readings").clicked() {
                st.tab = Tab::Readings;
            }
            if theme::chip(ui, st.tab == Tab::Deck, format!("The deck  {}", deck.cards.len())).clicked() {
                st.tab = Tab::Deck;
            }
        }
        let label = if encounters.name.is_empty() { "Encounters" } else { encounters.name.as_str() };
        if !encounters.is_empty() && theme::chip(ui, st.tab == Tab::Encounters, format!("{label}  {}", encounters.cards.iter().filter(|c| !c.hidden).count())).clicked() {
            st.tab = Tab::Encounters;
        }
        if !fateweaving.is_empty() && theme::chip(ui, st.tab == Tab::Fate, format!("Fateweaving  {}", fateweaving.threads.len())).clicked() {
            st.tab = Tab::Fate;
        }
        if !st.note.is_empty() {
            ui.add_space(12.0);
            ui.label(theme::accent(&st.note));
        }
    });
    ui.separator();
    let changed = match st.tab {
        Tab::Readings => theme::edge_scroll(ui, egui::ScrollArea::vertical().auto_shrink([false, false]), |ui| readings(ui, st, lib, &mut w.campaign.characters, app.no_campaign)),
        Tab::Deck => {
            deck_page(ui, st, lib, &w.campaign.characters);
            false
        }
        Tab::Encounters => encounters_page(ui, st, w),
        Tab::Fate => crate::ui::fateweaving::page(ui, &mut st.fate, lib, &mut w.campaign.characters),
    };
    if changed {
        w.revision += 1;
    }
    drop(guard);
    if let Some((kind, id)) = app.tarot.open.take() {
        crate::ui::content::open_entry(app, kind, &id);
    }
}

/// The party's level for an encounter: the highest of the campaign's
/// characters (1 with none).
fn campaign_level(chars: &[Character]) -> u32 {
    chars.iter().map(|c| c.total_level()).max().unwrap_or(1).max(1)
}

/// The encounter cards: draw one or pick one, read it, and put its
/// creatures for the party's level into the fight.
fn encounters_page(ui: &mut egui::Ui, st: &mut TarotState, w: &mut dnd_core::World) -> bool {
    let mut changed = false;
    let mut to_add: Vec<(String, String)> = Vec::new();
    let mut added_from = String::new();
    let deck = &w.library.encounter_cards;
    let level = if st.party_level == 0 { campaign_level(&w.campaign.characters) } else { st.party_level };
    let party = w.campaign.characters.len() as u32;
    if st.encounter.as_ref().and_then(|id| deck.card(id)).is_none() {
        st.encounter = None;
    }

    // ---- the list of cards, with the draw
    egui::SidePanel::left("encounter_list").resizable(true).default_width(300.0).show_inside(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            if ui.button("🎲 Draw an encounter").on_hover_text("A card at random, leaving out the ones drawn already").clicked() {
                if let Some(c) = deck.draw(&st.encounters_out, &mut st.rng) {
                    if !st.encounters_out.contains(&c.id) {
                        st.encounters_out.push(c.id.clone());
                    }
                    st.note = format!("Drew {}", c.name);
                    st.encounter = Some(c.id.clone());
                }
            }
            if !st.encounters_out.is_empty() && ui.small_button("Shuffle back").on_hover_text(format!("{} drawn so far", st.encounters_out.len())).clicked() {
                st.encounters_out.clear();
            }
        });
        ui.add_space(4.0);
        theme::edge_scroll(ui, egui::ScrollArea::vertical().auto_shrink([false, false]), |ui| {
            for c in deck.cards.iter().filter(|c| !c.hidden) {
                ui.horizontal(|ui| {
                    let open = st.encounter.as_deref() == Some(c.id.as_str());
                    let name = if st.encounters_out.contains(&c.id) { egui::RichText::new(&c.name).italics() } else { egui::RichText::new(&c.name) };
                    if ui.selectable_label(open, name).clicked() {
                        st.encounter = Some(c.id.clone());
                    }
                    ui.label(egui::RichText::new(&c.difficulty).small().color(difficulty_color(&c.difficulty)));
                });
            }
        });
    });

    // ---- the open card
    theme::edge_scroll(ui, egui::ScrollArea::vertical().auto_shrink([false, false]), |ui| {
        let Some(card) = st.encounter.as_ref().and_then(|id| deck.card(id)).cloned() else {
            ui.label(theme::muted("Draw an encounter, or pick one from the list."));
            if !deck.description.is_empty() {
                ui.add_space(8.0);
                theme::card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(egui::RichText::new("How to use them").strong());
                    ui.label(&deck.description);
                });
            }
            return;
        };
        ui.horizontal(|ui| {
            ui.heading(&card.name);
            if !card.difficulty.is_empty() {
                ui.label(egui::RichText::new(format!("{} Encounter", card.difficulty)).color(difficulty_color(&card.difficulty)));
            }
        });
        ui.add_space(4.0);
        for (head, text) in [("", &card.setup), ("Development", &card.development), ("Outcome", &card.outcome)] {
            if text.is_empty() {
                continue;
            }
            if !head.is_empty() {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(head).strong());
            }
            ui.label(text);
        }

        // creatures for the party's level
        if !card.foes.is_empty() {
            ui.add_space(10.0);
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Creatures").strong());
                    ui.label(theme::muted("for a party of level"));
                    let mut l = level;
                    if ui.add(egui::DragValue::new(&mut l).range(1..=20)).changed() {
                        st.party_level = l;
                    }
                    if st.party_level != 0 && ui.small_button("the campaign's").on_hover_text("The highest level among the campaign's characters").clicked() {
                        st.party_level = 0;
                    }
                    let tiers = card.tiers();
                    if tiers.len() > 1 {
                        ui.label(theme::muted(format!("(levels {})", tiers.iter().map(|t| format!("{t}+")).collect::<Vec<_>>().join(", "))));
                    }
                });
                let foes = card.foes_for(level);
                for f in &foes {
                    ui.horizontal(|ui| {
                        let count = match f.count.as_str() {
                            "party" => format!("{} (one per character)", party.max(1)),
                            "level" => format!("{level} (the party's level)"),
                            c => c.to_string(),
                        };
                        ui.label(format!("{count} ×"));
                        if !f.creature.is_empty() && w.library.creatures.contains_key(&f.creature) {
                            if ui.link(&f.name).on_hover_text("Open its stat block").clicked() {
                                st.open = Some((dnd_core::Kind::Creature, f.creature.clone()));
                            }
                        } else {
                            ui.label(&f.name);
                            ui.label(theme::muted("(not in the library)"));
                        }
                    });
                }
                let ready: Vec<_> = foes.iter().filter(|f| w.library.creatures.contains_key(&f.creature)).collect();
                if !ready.is_empty() {
                    ui.add_space(4.0);
                    if ui.button("⚔ Add to the fight").on_hover_text("Put these creatures in the Encounter screen's fight (dice counts are rolled)").clicked() {
                        for f in ready {
                            let n = f.how_many(party, level, &mut st.rng);
                            for i in 0..n {
                                let label = if n > 1 { format!("{} {}", f.name, i + 1) } else { f.name.clone() };
                                to_add.push((f.creature.clone(), label));
                            }
                        }
                        added_from = card.name.clone();
                    }
                }
            });
        }

        // what else it names
        if !card.creatures.is_empty() || !card.items.is_empty() {
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::muted("Also:"));
                for id in &card.creatures {
                    match w.library.creatures.get(id) {
                        Some(c) => {
                            if ui.link(&c.name).on_hover_text("A creature: open its stat block").clicked() {
                                st.open = Some((dnd_core::Kind::Creature, id.clone()));
                            }
                        }
                        None => {
                            ui.label(theme::muted(id));
                        }
                    }
                }
                for id in &card.items {
                    match w.library.items.get(id) {
                        Some(i) => {
                            if ui.link(format!("🎒 {}", i.name)).on_hover_text("An item: open it").clicked() {
                                st.open = Some((dnd_core::Kind::Item, id.clone()));
                            }
                        }
                        None => {
                            ui.label(theme::muted(id));
                        }
                    }
                }
            });
        }
    });
    if !added_from.is_empty() {
        let mut added = 0;
        for (creature, label) in &to_add {
            if let Some(c) = w.combatant_from_creature(creature, Some(label)) {
                w.campaign.encounter.combatants.push(c);
                added += 1;
            }
        }
        st.note = format!("Added {added} to the fight from {added_from}");
        changed = true;
    }
    changed
}

fn difficulty_color(d: &str) -> egui::Color32 {
    match d {
        "Deadly" => theme::BAD,
        "Hard" => theme::ORANGE,
        "Medium" => egui::Color32::from_rgb(255, 214, 10),
        _ => theme::GOOD,
    }
}

fn readings(ui: &mut egui::Ui, st: &mut TarotState, lib: &Library, chars: &mut Vec<Character>, no_campaign: bool) -> bool {
    let deck = &lib.tarot;
    let mut changed = false;
    if deck.majors().any(|c| !c.fated_reading.is_empty() || !c.fated_reward.is_empty()) {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            changed |= fated(ui, st, lib, chars, no_campaign);
        });
        ui.add_space(10.0);
    }
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        draw_cards(ui, st, deck);
    });
    if deck.short_die() > 0 {
        ui.add_space(10.0);
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            quick(ui, st, deck);
        });
    }
    if lib.setting_features.keys().any(|k| k.starts_with("curse_")) {
        ui.add_space(10.0);
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            changed |= curse(ui, st, lib, chars, no_campaign);
        });
    }
    changed
}

fn fated(ui: &mut egui::Ui, st: &mut TarotState, lib: &Library, chars: &mut [Character], no_campaign: bool) -> bool {
    let deck = &lib.tarot;
    let mut changed = false;
    ui.label(egui::RichText::new("Fated Tarot Reading").strong().size(16.0));
    ui.label(theme::muted(
        "One Major Arcana card for each character, upright. The card decides which Fabled Heirloom or boon they can find in the adventure. Players see their card and the reading on their sheet, not the reward.",
    ));
    if no_campaign || chars.is_empty() {
        ui.label(theme::muted("No characters in this campaign yet."));
        return false;
    }
    let die = deck.fated_die();
    let majors: Vec<(String, String)> = deck.majors().map(|c| (c.id.clone(), c.name.clone())).collect();
    for i in 0..chars.len() {
        ui.add_space(8.0);
        let taken = fated_taken(chars);
        let ch = &mut chars[i];
        ui.label(egui::RichText::new(&ch.name).strong());
        let mut remove = None;
        for (n, id) in ch.fated_tarot.iter().enumerate() {
            let Some(card) = deck.card(id) else {
                ui.horizontal(|ui| {
                    ui.colored_label(theme::BAD, format!("Unknown card '{id}'"));
                    if ui.small_button("✖").clicked() {
                        remove = Some(n);
                    }
                });
                continue;
            };
            ui.horizontal_top(|ui| {
                if picture(ui, &mut st.textures, card, 60.0, false).clicked() {
                    st.selected = Some(card.id.clone());
                    st.tab = Tab::Deck;
                }
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(&card.name).color(theme::ORANGE).strong());
                        if card.fated_roll > 0 {
                            ui.label(theme::muted(format!("d{die}: {}", card.fated_roll)));
                        }
                        if ui.small_button("✖").on_hover_text("Take this card away").clicked() {
                            remove = Some(n);
                        }
                    });
                    if !card.fated_reward.is_empty() {
                        ui.label(&card.fated_reward);
                    }
                    if let Some(item) = lib.items.get(&card.fated_item) {
                        ui.horizontal(|ui| {
                            ui.label(theme::muted("Heirloom:"));
                            ui.label(&item.name);
                            dnd_mapview::help::entry(ui, lib, dnd_core::Kind::Item, &item.id);
                        });
                    }
                    if !card.fated_reading.is_empty() {
                        ui.label(egui::RichText::new(&card.fated_reading).italics().color(theme::MUTED));
                    }
                });
            });
        }
        if let Some(n) = remove {
            ch.fated_tarot.remove(n);
            changed = true;
        }
        ui.horizontal(|ui| {
            let free: Vec<&TarotCard> = deck.majors().filter(|c| !taken.contains(&c.id)).collect();
            let label = if ch.fated_tarot.is_empty() { "Draw a card" } else { "Draw another" };
            if ui.add_enabled(!free.is_empty(), egui::Button::new(label)).on_hover_text("Shuffle the Major Arcana and pull one (no card another character has)").clicked() {
                let pick = free[(st.rng.roll_die(free.len() as u32) - 1) as usize];
                st.note = format!("{} drew {}", ch.name, pick.name);
                ch.fated_tarot.push(pick.id.clone());
                changed = true;
            }
            if die > 0 {
                let open: Vec<&TarotCard> = free.iter().copied().filter(|c| c.fated_roll > 0).collect();
                if ui.add_enabled(!open.is_empty(), egui::Button::new(format!("Roll d{die}"))).on_hover_text("Roll on the Fated Tarot table, rolling again for a card another character has").clicked() {
                    // roll until a free card comes up, as the table is used at the table
                    let mut tries = 0;
                    loop {
                        let roll = st.rng.roll_die(die);
                        tries += 1;
                        if let Some(c) = deck.fated_roll(roll).filter(|c| !taken.contains(&c.id)) {
                            st.note = format!("{} rolled {roll}: {}", ch.name, c.name);
                            ch.fated_tarot.push(c.id.clone());
                            changed = true;
                            break;
                        }
                        if tries > 500 {
                            break;
                        }
                    }
                }
            }
            let pick = st.fated_pick.entry(ch.id.clone()).or_default();
            let opts: Vec<(String, String)> = majors.iter().filter(|(id, _)| !ch.fated_tarot.contains(id)).cloned().collect();
            crate::ui::id_combo(ui, ("fatedpick", &ch.id), pick, &opts, "— or choose a card —");
            if ui.add_enabled(!pick.is_empty(), egui::Button::new("Give")).clicked() {
                let id = std::mem::take(pick);
                if taken.contains(&id) {
                    st.note = "Another character has that card too".into();
                }
                ch.fated_tarot.push(id);
                changed = true;
            }
        });
    }
    changed
}

fn draw_cards(ui: &mut egui::Ui, st: &mut TarotState, deck: &Deck) {
    ui.label(egui::RichText::new("Draw cards").strong().size(16.0));
    let in_pile = |p: Pile, c: &TarotCard| match p {
        Pile::All => true,
        Pile::Major => c.is_major(),
        Pile::Minor => !c.is_major(),
    };
    let left = deck.cards.iter().filter(|c| in_pile(st.pile, c) && !st.out.contains(&c.id)).count();
    ui.horizontal_wrapped(|ui| {
        for (p, name) in [(Pile::All, "Whole deck"), (Pile::Major, "Major Arcana"), (Pile::Minor, "Minor Arcana")] {
            if theme::chip(ui, st.pile == p, name).clicked() {
                st.pile = p;
            }
        }
        ui.separator();
        let suffix = if st.count == 1 { " card" } else { " cards" };
        ui.add(egui::DragValue::new(&mut st.count).range(1..=10).suffix(suffix));
        ui.checkbox(&mut st.reversals, "Reversed cards").on_hover_text("Each card may land upside down");
        ui.checkbox(&mut st.keep_out, "Keep drawn cards out").on_hover_text("Drawn cards stay out of the deck until you shuffle them back");
        if ui.add(theme::primary("Draw")).clicked() {
            let skip = if st.keep_out { st.out.clone() } else { Vec::new() };
            let drawn = tarot::draw(deck, st.pile, st.count, st.reversals, &skip, &mut st.rng);
            st.note = if drawn.is_empty() { "No cards left: shuffle them back".into() } else { String::new() };
            if st.keep_out {
                st.out.extend(drawn.iter().map(|d| d.card.clone()));
            }
            st.drawn = drawn;
        }
        if ui.add_enabled(!st.out.is_empty(), egui::Button::new("Shuffle all back")).clicked() {
            st.out.clear();
            st.note = "Every card is back in the deck".into();
        }
        ui.label(theme::muted(format!("{left} left in the deck")));
    });
    if st.drawn.is_empty() {
        return;
    }
    ui.add_space(6.0);
    ui.with_layout(egui::Layout::left_to_right(egui::Align::TOP).with_main_wrap(true), |ui| {
        for (n, d) in st.drawn.clone().iter().enumerate() {
            let Some(card) = deck.card(&d.card) else { continue };
            ui.allocate_ui(egui::vec2(230.0, 0.0), |ui| {
                ui.vertical(|ui| {
                    ui.set_width(230.0);
                    ui.label(theme::muted(format!("Card {}", n + 1)));
                    if picture(ui, &mut st.textures, card, 130.0, d.reversed).on_hover_text("Open in the deck").clicked() {
                        st.selected = Some(card.id.clone());
                        st.tab = Tab::Deck;
                    }
                    ui.label(egui::RichText::new(drawn_name(card, d)).color(theme::ORANGE).strong());
                    if !card.figure.is_empty() {
                        ui.label(theme::muted(&card.figure));
                    }
                    ui.label(card.reading(d.reversed));
                });
            });
        }
    });
}

fn quick(ui: &mut egui::Ui, st: &mut TarotState, deck: &Deck) {
    let die = deck.short_die();
    ui.label(egui::RichText::new("Quick reading").strong().size(16.0));
    ui.label(theme::muted(format!(
        "A card for one character from the d{die} table, upright. Every character who participates gains the benefit of the Bless spell for 1 hour."
    )));
    ui.horizontal(|ui| {
        if ui.button(format!("Roll d{die}")).clicked() {
            let roll = st.rng.roll_die(die);
            if let Some(c) = deck.cards.iter().find(|c| c.short_roll == roll) {
                st.quick = Some((roll, c.id.clone()));
            }
        }
        if st.quick.is_some() && ui.small_button("Clear").clicked() {
            st.quick = None;
        }
    });
    if let Some((roll, id)) = st.quick.clone() {
        if let Some(card) = deck.card(&id) {
            ui.horizontal_top(|ui| {
                picture(ui, &mut st.textures, card, 70.0, false);
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(format!("{roll}: {}", card.name)).color(theme::ORANGE).strong());
                    ui.label(&card.short_meaning);
                });
            });
        }
    }
}

fn curse(ui: &mut egui::Ui, st: &mut TarotState, lib: &Library, chars: &mut [Character], no_campaign: bool) -> bool {
    let deck = &lib.tarot;
    let mut changed = false;
    ui.label(egui::RichText::new("Chaotic Curse").strong().size(16.0));
    ui.label(theme::muted("Draw a card, upright or reversed: it picks the curse. Curses a character in this campaign already has are left out."));
    ui.horizontal(|ui| {
        if ui.button("Draw a curse").clicked() {
            let free: Vec<Drawn> = deck
                .cards
                .iter()
                .flat_map(|c| [Drawn { card: c.id.clone(), reversed: false }, Drawn { card: c.id.clone(), reversed: true }])
                .filter(|d| curse_free(lib, chars, d))
                .collect();
            if free.is_empty() {
                st.note = "Every curse is taken".into();
            } else {
                st.curse = Some(free[(st.rng.roll_die(free.len() as u32) - 1) as usize].clone());
            }
        }
        if st.curse.is_some() && ui.small_button("Clear").clicked() {
            st.curse = None;
        }
    });
    let Some(d) = st.curse.clone() else { return false };
    let Some(card) = deck.card(&d.card) else { return false };
    let id = tarot::curse_id(&d);
    let Some(sf) = lib.setting_features.get(&id) else { return false };
    ui.horizontal_top(|ui| {
        picture(ui, &mut st.textures, card, 90.0, d.reversed);
        ui.vertical(|ui| {
            ui.label(egui::RichText::new(drawn_name(card, &d)).color(theme::ORANGE).strong());
            ui.label(egui::RichText::new(&sf.name).strong());
            ui.label(&sf.description);
            if no_campaign || chars.is_empty() {
                return;
            }
            ui.horizontal(|ui| {
                let opts: Vec<(String, String)> = chars.iter().filter(|c| !c.setting_features.contains(&id)).map(|c| (c.id.clone(), c.name.clone())).collect();
                crate::ui::id_combo(ui, "cursefor", &mut st.curse_for, &opts, "— who? —");
                if ui.add_enabled(!st.curse_for.is_empty(), theme::primary("Give the curse")).clicked() {
                    if let Some(ch) = chars.iter_mut().find(|c| c.id == st.curse_for) {
                        ch.setting_features.push(id.clone());
                        st.note = format!("{} has {}", ch.name, sf.name);
                        changed = true;
                    }
                    st.curse = None;
                    st.curse_for.clear();
                }
            });
        });
    });
    changed
}

fn deck_page(ui: &mut egui::Ui, st: &mut TarotState, lib: &Library, chars: &[Character]) {
    let deck = &lib.tarot;
    let mut groups: Vec<String> = Vec::new();
    for c in &deck.cards {
        let g = c.group();
        if !groups.contains(&g) {
            groups.push(g);
        }
    }
    egui::SidePanel::right("tarot_card").resizable(true).default_width(400.0).min_width(300.0).show_inside(ui, |ui| {
        let Some(card) = st.selected.as_deref().and_then(|id| deck.card(id)) else {
            ui.label(theme::muted("Pick a card to read it."));
            return;
        };
        theme::edge_scroll(ui, egui::ScrollArea::vertical().auto_shrink([false, false]), |ui| card_page(ui, &mut st.textures, lib, chars, card));
    });
    ui.horizontal_wrapped(|ui| {
        if theme::chip(ui, st.group.is_empty(), "Every card").clicked() {
            st.group.clear();
        }
        for g in &groups {
            if theme::chip(ui, &st.group == g, g).clicked() {
                st.group = g.clone();
            }
        }
    });
    ui.add_space(4.0);
    theme::edge_scroll(ui, egui::ScrollArea::vertical().auto_shrink([false, false]), |ui| {
        ui.horizontal_wrapped(|ui| {
            for card in deck.cards.iter().filter(|c| st.group.is_empty() || c.group() == st.group) {
                let on = st.selected.as_deref() == Some(card.id.as_str());
                let r = picture(ui, &mut st.textures, card, 96.0, false).on_hover_text(&card.name);
                if on {
                    ui.painter().rect_stroke(r.rect.expand(2.0), 6.0, egui::Stroke::new(2.0_f32, theme::ORANGE), egui::StrokeKind::Outside);
                }
                if r.clicked() {
                    st.selected = Some(card.id.clone());
                }
            }
        });
    });
}

fn card_page(ui: &mut egui::Ui, tex: &mut Textures, lib: &Library, chars: &[Character], card: &TarotCard) {
    let deck = &lib.tarot;
    ui.vertical_centered(|ui| {
        picture(ui, tex, card, 220.0, false);
    });
    ui.add_space(6.0);
    ui.label(egui::RichText::new(&card.name).size(20.0).strong());
    let mut sub = card.group();
    if !card.figure.is_empty() {
        sub = format!("{sub} · {}", card.figure);
    }
    ui.label(theme::muted(sub));
    let holders: Vec<&str> = chars.iter().filter(|c| c.fated_tarot.contains(&card.id)).map(|c| c.name.as_str()).collect();
    if !holders.is_empty() {
        ui.label(theme::accent(format!("Fated card of {}", holders.join(", "))));
    }
    if !card.meaning.is_empty() {
        ui.add_space(6.0);
        ui.label(&card.meaning);
    }
    for (head, text) in [("Upright", &card.upright), ("Reversed", &card.reversed)] {
        if !text.is_empty() {
            theme::section(ui, head);
            ui.label(text);
        }
    }
    if let Some(s) = deck.suit(&card.suit) {
        ui.collapsing(format!("The suit of {}", s.name), |ui| {
            ui.label(&s.description);
        });
    }
    if !card.fated_reading.is_empty() || !card.fated_reward.is_empty() {
        theme::section(ui, "Fated Tarot Reading");
        if card.fated_roll > 0 {
            ui.label(theme::muted(format!("d{}: {}", deck.fated_die(), card.fated_roll)));
        } else if deck.fated_die() > 0 {
            ui.label(theme::muted(format!("Not on the d{} table: draw or choose it.", deck.fated_die())));
        }
        if !card.fated_reading.is_empty() {
            ui.label(egui::RichText::new(&card.fated_reading).italics());
        }
        if !card.fated_reward.is_empty() {
            ui.label(&card.fated_reward);
        }
        if let Some(item) = lib.items.get(&card.fated_item) {
            ui.horizontal(|ui| {
                ui.label(theme::muted("Heirloom:"));
                ui.label(&item.name);
                dnd_mapview::help::entry(ui, lib, dnd_core::Kind::Item, &item.id);
            });
        }
    }
    if card.short_roll > 0 {
        theme::section(ui, "Quick reading");
        ui.label(format!("d{}: {}. {}", deck.short_die(), card.short_roll, card.short_meaning));
    }
    let curses: Vec<(&str, &dnd_core::model::SettingFeature)> = [("Upright", false), ("Reversed", true)]
        .into_iter()
        .filter_map(|(label, reversed)| lib.setting_features.get(&tarot::curse_id(&Drawn { card: card.id.clone(), reversed })).map(|sf| (label, sf)))
        .collect();
    if !curses.is_empty() {
        theme::section(ui, "Chaotic Curses");
        for (label, sf) in curses {
            ui.label(egui::RichText::new(format!("{label}: {}", sf.name)).strong());
            ui.label(&sf.description);
            ui.add_space(4.0);
        }
    }
}
