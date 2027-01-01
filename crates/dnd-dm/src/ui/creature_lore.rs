//! The Lore tab of a creature: the DM's own history of it, and what the books
//! in the homebrew folder tell (`dnd_core::creature_lore`).

use crate::ui::theme;
use dnd_core::creature_lore::{paragraphs, Lore, Para};
use dnd_core::creature_links::{hint, is_list, of_book};
use dnd_core::creature_ties::is_own;
use dnd_core::{Creature, Library};
use egui::text::{LayoutJob, LayoutSection};
use std::collections::BTreeMap;

/// Lines of text are easier to read when they aren't as wide as the window.
const WIDTH: f32 = 760.0;

/// Whose lore is read, to make links of the other creatures' names in it.
#[derive(Clone, Copy)]
struct Reading<'a> {
    lib: &'a Library,
    /// The creature it is read for: its own name is no link.
    id: &'a str,
    /// The book the text is from: of two creatures of one name, its own.
    book: &'a str,
}

/// The parts of `job` at these places underlined as links, in orange.
fn underline(job: LayoutJob, links: &[std::ops::Range<usize>]) -> LayoutJob {
    let mut sections = Vec::new();
    for s in &job.sections {
        let mut at = s.byte_range.start;
        let mut space = s.leading_space;
        let mut add = |to: usize, link: bool| {
            if to > at {
                let mut format = s.format.clone();
                if link {
                    format.color = theme::ORANGE;
                    format.underline = egui::Stroke::new(1.0_f32, theme::ORANGE);
                }
                sections.push(LayoutSection { leading_space: std::mem::take(&mut space), byte_range: at..to, format });
                at = to;
            }
        };
        let end = s.byte_range.end;
        for l in links {
            add(l.start.min(end), false);
            add(l.end.min(end), true);
        }
        add(end, false);
    }
    LayoutJob { sections, ..job }
}

/// A paragraph with the creatures named in it as links. Returns those of the
/// name clicked. The text can still be selected and copied.
fn paragraph(ui: &mut egui::Ui, job: LayoutJob, list: bool, from: Option<Reading>) -> Option<Vec<String>> {
    let found = from.map(|r| r.lib.creature_names().find(&job.text, list, |ids, _| is_own(r.lib, ids, r.id, r.book))).unwrap_or_default();
    let Some(r) = from.filter(|_| !found.is_empty()) else {
        ui.add(egui::Label::new(job).wrap());
        return None;
    };
    let ranges: Vec<_> = found.iter().map(|f| f.range.clone()).collect();
    let job = underline(job, &ranges);
    // galleys count in characters
    let chars: Vec<_> = ranges.iter().map(|l| job.text[..l.start].chars().count()..job.text[..l.end].chars().count()).collect();
    let text = job.text.clone();
    let (pos, galley, response) = egui::Label::new(job).wrap().layout_in_ui(ui);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, ui.is_enabled(), &text));
    if !ui.is_rect_visible(response.rect) {
        return None;
    }
    // a name can go on to the next line: a box for each part of it
    let mut boxes: Vec<(usize, egui::Rect)> = Vec::new();
    let mut n = 0;
    for row in &galley.rows {
        let mut last = None;
        for g in &row.glyphs {
            let link = chars.iter().position(|c| c.contains(&n));
            if let Some(l) = link {
                let at = g.logical_rect().translate(pos.to_vec2());
                match boxes.last_mut() {
                    Some((b, rect)) if last == Some(l) && *b == l => *rect = rect.union(at),
                    _ => boxes.push((l, at)),
                }
            }
            last = link;
            n += 1;
        }
        n += usize::from(row.ends_with_newline);
    }
    egui::text_selection::LabelSelectionState::label_text_selection(ui, &response, pos, galley, ui.visuals().text_color(), egui::Stroke::NONE);
    let mut clicked = None;
    for (i, (l, rect)) in boxes.into_iter().enumerate() {
        let click = ui.interact(rect, response.id.with(("creature", i)), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        click.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Link, true, &text[ranges[l].clone()]));
        let ids = || of_book(r.lib, &found[l].ids, r.book);
        if click.on_hover_ui(|ui| { ui.label(hint(r.lib, &ids())); }).clicked() {
            clicked = Some(ids());
        }
    }
    clicked
}

pub fn draw(ui: &mut egui::Ui, text: &str) {
    draw_linked(ui, text, None);
}

fn draw_linked(ui: &mut egui::Ui, text: &str, from: Option<Reading>) -> Option<Vec<String>> {
    let mut clicked = None;
    let add = |job: &mut LayoutJob, ui: &egui::Ui, t: egui::RichText| t.append_to(job, ui.style(), egui::FontSelection::Default, egui::Align::BOTTOM);
    for p in paragraphs(text) {
        let mut job = LayoutJob::default();
        let mut list = false;
        match p {
            Para::Heading(h) => {
                ui.add_space(6.0);
                add(&mut job, ui, egui::RichText::new(h).size(17.0).strong().color(theme::ORANGE));
            }
            Para::Quote(q) => add(&mut job, ui, theme::muted(q).italics()),
            Para::Text(name, rest) => {
                let font = egui::TextStyle::Body.resolve(ui.style());
                if !name.is_empty() {
                    add(&mut job, ui, egui::RichText::new(format!("{name} ")).strong().color(theme::ORANGE));
                }
                job.append(rest, 0.0, egui::TextFormat { font_id: font, color: ui.visuals().text_color(), ..Default::default() });
                list = name.is_empty() && is_list(rest);
            }
        }
        clicked = clicked.or(paragraph(ui, job, list, from));
        ui.add_space(4.0);
    }
    clicked
}

/// What was clicked in a creature's lore.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    /// Open the creature of a name (or one of several that have it).
    Go(Vec<String>),
    /// Put this one in its Works with, and it in that one's.
    Add(String),
    /// Take these out of its Works with.
    Remove(Vec<String>),
    /// Undo that; `named`: its lore names it, so it is there by itself.
    PutBack { who: String, named: bool },
}

/// The other creatures named in these texts, the ones named most first.
fn named<'a>(texts: &[(&'a str, &'a str)], lib: &'a Library, id: &str) -> Vec<Vec<String>> {
    let mut seen: BTreeMap<String, (usize, usize, Vec<String>)> = BTreeMap::new();
    for (text, book) in texts {
        for line in text.lines() {
            for f in lib.creature_names().find(line, is_list(line), |ids, _| is_own(lib, ids, id, book)) {
                let n = seen.len();
                let e = seen.entry(f.ids[0].clone()).or_insert_with(|| (0, n, of_book(lib, &f.ids, book)));
                e.0 += 1;
            }
        }
    }
    let mut v: Vec<_> = seen.into_values().collect();
    v.sort_by_key(|(times, first, _)| (std::cmp::Reverse(*times), *first));
    v.into_iter().map(|(.., ids)| ids).collect()
}

/// A creature's Works with.
#[derive(Debug, Default, PartialEq)]
struct Works {
    /// Put there by the DM, then those its lore names, then those whose
    /// lore names it.
    others: Vec<Vec<String>>,
    /// How many of them the DM put there.
    added: usize,
    /// Its own variants, and what it is one of.
    variants: Vec<String>,
    /// The rest of its family: a goblin's boss and king.
    family: Vec<Vec<String>>,
    /// Taken out by the DM, and whether they would be there by themselves.
    removed: Vec<(String, bool)>,
}

impl Works {
    fn new(texts: &[(&str, &str)], lib: &Library, id: &str) -> Self {
        let w = &lib.works_with;
        let there = |x: &str| lib.creatures.contains_key(x);
        let mut named = named(texts, lib, id);
        // each only once, and only where it comes first
        let fresh = |had: &[Vec<String>], more: &[Vec<String>]| -> Vec<Vec<String>> {
            more.iter().filter(|ids| !had.iter().flatten().any(|x| ids.contains(x))).cloned().collect()
        };
        let ties = lib.creature_ties();
        named.extend(fresh(&named, ties.named_by(id)));
        let family = fresh(&named, ties.family(id));
        let added: Vec<String> = w.with(id).filter(|x| there(x)).map(str::to_string).collect();
        let variants: Vec<String> = lib.creature_names().variants(id).iter().filter(|x| !added.contains(x)).cloned().collect();
        let rest = |ids: &&Vec<String>| !ids.iter().any(|x| added.contains(x) || variants.contains(x)) && !ids.iter().all(|x| w.is_removed(id, x));
        Works {
            others: added.iter().map(|x| vec![x.clone()]).chain(named.iter().filter(rest).cloned()).collect(),
            family: family.iter().filter(rest).cloned().collect(),
            added: added.len(),
            removed: w.removed.get(id).into_iter().flatten().filter(|x| there(x)).map(|x| (x.clone(), variants.contains(x) || named.iter().chain(&family).any(|ids| ids.contains(x)))).collect(),
            variants: variants.into_iter().filter(|x| !w.is_removed(id, x)).collect(),
        }
    }
}

/// How many of them are shown before "more" is clicked.
const NAMED: usize = 14;

/// The box over the lore: who else it has to do with, to open, and for the
/// DM to change.
fn works_with(ui: &mut egui::Ui, works: &Works, lib: &Library, id: &str) -> Option<Act> {
    let mut act = None;
    let name = |id: &str| lib.creatures.get(id).map(|c| c.name.clone()).unwrap_or_else(|| id.to_string());
    let (all_key, edit_key) = (egui::Id::new(("lore_names", id)), egui::Id::new(("works_with_edit", id)));
    let mut all = ui.data(|d| d.get_temp(all_key)).unwrap_or(false);
    let kin_key = egui::Id::new(("lore_family", id));
    let mut all_kin = ui.data(|d| d.get_temp(kin_key)).unwrap_or(false);
    let mut editing = ui.data(|d| d.get_temp(edit_key)).unwrap_or(false);
    // a name to open, or while editing to take out
    let button = |ui: &mut egui::Ui, ids: &[String], editing: bool| -> Option<Act> {
        let n = name(&ids[0]);
        if editing {
            return ui.small_button(format!("{n} ✖")).on_hover_text("Take it out. Its name in the lore stays a link").clicked().then(|| Act::Remove(ids.to_vec()));
        }
        ui.small_button(n).on_hover_ui(|ui| { ui.label(hint(lib, ids)); }).clicked().then(|| Act::Go(ids.to_vec()))
    };
    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(theme::accent("Works with").strong().size(16.0)).on_hover_text("Those you add, then others its lore names, then those whose lore names it: servants and allies, and enemies too. Only you see it");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(if editing { "✔ Done" } else { "✏ Edit" }).on_hover_text("Take creatures out, or put them back").clicked() {
                    editing = !editing;
                }
                if let Some(who) = crate::ui::creature_jump::search_menu(ui, ("works_with_add", id), "➕ Add", lib, &[id]) {
                    act = Some(Act::Add(who));
                }
            });
        });
        ui.spacing_mut().interact_size.y = 24.0;
        ui.horizontal_wrapped(|ui| {
            let most = if all || editing { works.others.len() } else { NAMED.max(works.added) };
            for ids in works.others.iter().take(most) {
                let kin = lib.creature_names().variants(&ids[0]);
                if !kin.is_empty() && !editing {
                    // a name and its arrow stay on one line
                    let text = egui::WidgetText::from(name(&ids[0])).into_galley(ui, None, f32::INFINITY, egui::TextStyle::Button);
                    if ui.available_size_before_wrap().x < text.size().x + 80.0 {
                        ui.end_row();
                    }
                }
                act = act.take().or(button(ui, ids, editing));
                if !kin.is_empty() && !editing {
                    // close to the name it belongs to
                    ui.add_space(-6.0);
                    egui::menu::menu_custom_button(ui, egui::Button::new("⏷").small(), |ui| {
                        ui.label(theme::muted(format!("Variants of {}", name(&ids[0]))).small());
                        for k in kin {
                            if ui.button(dnd_core::creature_links::about(lib, k)).clicked() {
                                act = Some(Act::Go(vec![k.clone()]));
                                ui.close_menu();
                            }
                        }
                    });
                }
            }
            if !editing && (works.others.len() > most || all) && ui.link(if all { "Fewer".to_string() } else { format!("{} more", works.others.len() - most) }).clicked() {
                all = !all;
            }
            if works.others.is_empty() && works.family.is_empty() && works.variants.is_empty() {
                ui.label(theme::muted("Nobody yet: press Add to put in those it is found with."));
            }
        });
        if !works.variants.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::accent("Variants")).on_hover_text("Others of its kind, and those made from it with a template");
                for v in &works.variants {
                    act = act.take().or(button(ui, std::slice::from_ref(v), editing));
                }
            });
        }
        if !works.family.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::accent("Family")).on_hover_text("Others of its kind: with its name in theirs, or told of in the same piece of a book");
                let most = if all_kin || editing { works.family.len() } else { NAMED };
                for ids in works.family.iter().take(most) {
                    act = act.take().or(button(ui, ids, editing));
                }
                if !editing && works.family.len() > NAMED && ui.link(if all_kin { "Fewer".to_string() } else { format!("{} more", works.family.len() - most) }).clicked() {
                    all_kin = !all_kin;
                }
            });
        }
        if editing && !works.removed.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::muted("Taken out"));
                for (who, named) in &works.removed {
                    if ui.small_button(format!("➕ {}", name(who))).on_hover_text("Put it back").clicked() {
                        act = Some(Act::PutBack { who: who.clone(), named: *named });
                    }
                }
            });
        }
    });
    ui.data_mut(|d| {
        d.insert_temp(all_key, all);
        d.insert_temp(kin_key, all_kin);
        d.insert_temp(edit_key, editing);
    });
    act
}

/// Is there anything on a creature's Lore tab to read?
pub fn any(lib: &Library, c: &Creature) -> bool {
    !c.lore.trim().is_empty() || !of(lib, &c.id).is_empty() || lib.works_with.with(&c.id).next().is_some() || !lib.creature_names().variants(&c.id).is_empty()
}

fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new().fill(theme::CARD).stroke(egui::Stroke::new(1.0_f32, theme::ORANGE_DIM)).corner_radius(theme::R_CARD).inner_margin(12.0).show(ui, |ui| {
        ui.set_width(ui.available_width().min(WIDTH));
        add(ui);
    });
    ui.add_space(8.0);
}

/// The books' pieces about a creature: those about it alone first, then
/// those of the creatures it was made from.
pub fn of<'a>(lib: &'a Library, id: &str) -> Vec<&'a Lore> {
    let from = lib.creatures.get(id).map(|c| c.made_from.as_slice()).unwrap_or_default();
    let mut v: Vec<&Lore> = Vec::new();
    for id in std::iter::once(id).chain(from.iter().map(String::as_str)) {
        let mut some: Vec<&Lore> = lib.creature_lore.iter().filter(|l| l.creatures.iter().any(|c| c == id) && !v.contains(l)).collect();
        some.sort_by_key(|l| l.creatures.len());
        v.extend(some);
    }
    v
}

/// Its lore to read: who it works with, the DM's own, then the books'.
/// Returns false when there is no lore, and what was clicked.
pub fn read(ui: &mut egui::Ui, c: &Creature, lib: &Library) -> (bool, Option<Act>) {
    let books = of(lib, &c.id);
    let own = dnd_core::creature_links::book_of(lib, &c.id);
    let texts: Vec<(&str, &str)> = std::iter::once((c.lore.as_str(), own)).chain(books.iter().map(|l| (l.text.as_str(), l.book.as_str()))).collect();
    let works = Works::new(&texts, lib, &c.id);
    let act = works_with(ui, &works, lib, &c.id);
    let mut clicked = None;
    if !c.lore.trim().is_empty() {
        card(ui, |ui| clicked = draw_linked(ui, &c.lore, Some(Reading { lib, id: &c.id, book: own })));
    }
    for l in &books {
        card(ui, |ui| {
            ui.add(egui::Label::new(egui::RichText::new(&l.title).size(22.0).strong().color(theme::ORANGE)).wrap());
            let from = match (l.book.is_empty(), l.page) {
                (_, 0) => l.book.clone(),
                (true, p) => format!("page {p}"),
                (false, p) => format!("{}, page {p}", l.book),
            };
            ui.label(theme::muted(from).small());
            clicked = clicked.take().or(draw_linked(ui, &l.text, Some(Reading { lib, id: &c.id, book: &l.book })));
        });
    }
    (!books.is_empty() || !c.lore.trim().is_empty(), act.or(clicked.map(Act::Go)))
}

/// The whole tab: what there is to read, and the box to write in. Returns
/// what was clicked.
pub fn show(ui: &mut egui::Ui, c: &mut Creature, lib: &Library) -> Option<Act> {
    let (any, clicked) = read(ui, c, lib);
    if !any {
        ui.label(theme::muted("No lore yet. Write its history, habits and lair below."));
    }
    ui.add_space(4.0);
    ui.label(theme::accent("Your lore"));
    ui.label(theme::muted("Only you see it. Start a line with ## for a heading, **Name.** for a named paragraph, or > for a quote. Creatures you name become links.").small());
    ui.add(egui::TextEdit::multiline(&mut c.lore).desired_rows(10).desired_width(WIDTH));
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_piece_about_it_alone_comes_first() {
        let l = |title: &str, ids: &[&str]| Lore { title: title.into(), creatures: ids.iter().map(|s| s.to_string()).collect(), ..Default::default() };
        let lib = Library { creature_lore: std::sync::Arc::new(vec![l("Mudfolk", &["mudling", "mud_king"]), l("Mud King", &["mud_king"])]), ..Default::default() };
        assert_eq!(of(&lib, "mud_king").iter().map(|l| l.title.as_str()).collect::<Vec<_>>(), ["Mud King", "Mudfolk"]);
        assert_eq!(of(&lib, "mudling").len(), 1);
        assert!(of(&lib, "mud").is_empty());
    }

    /// The lore of the mudling, clicked at a point.
    fn click(lib: &Library, at: egui::Pos2) -> Option<Vec<String>> {
        let ctx = egui::Context::default();
        let mut out = None;
        let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        // pointed at for a second first, so its hint is out and in its place
        let still = std::iter::repeat_n(vec![], 20);
        let events = std::iter::once(vec![egui::Event::PointerMoved(at)]).chain(still).chain([vec![button(true)], vec![button(false)]]);
        for (n, events) in events.enumerate() {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0))), time: Some(n as f64 * 0.05), events, ..Default::default() };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let r = Reading { lib, id: "mudling", book: "" };
                    out = out.take().or(draw_linked(ui, "The bog newts are friends of mudlings, and of nobody else in the whole wide marsh but the old bog newt.", Some(r)));
                });
            });
        }
        out
    }

    #[test]
    fn a_name_in_the_lore_is_clicked_but_not_its_own() {
        let mut lib = Library::default();
        for (id, name) in [("mudling", "Mudling"), ("newt", "Bog Newt"), ("toad", "Toad")] {
            lib.insert(dnd_core::Entry::Creature(Creature { id: id.into(), name: name.into(), ..Default::default() }), None);
        }
        let hits: Vec<Option<Vec<String>>> = (0..40).map(|i| click(&lib, egui::pos2(12.0 + i as f32 * 9.0, 16.0))).collect();
        assert!(hits[5..8].iter().all(|h| h.as_deref() == Some(&["newt".to_string()][..])), "{hits:?}");
        let on = hits.iter().filter(|h| h.is_some()).count();
        assert!((5..12).contains(&on), "only the name: {on}");
        // the same name again on a lower line
        assert!((0..40).any(|i| click(&lib, egui::pos2(12.0 + i as f32 * 9.0, 32.0)).is_some()));
        // the row over it: the ones named most first, never itself
        let texts = [("A toad, a bog newt and a mudling.\nMore bog newts.", "")];
        assert_eq!(named(&texts, &lib, "mudling"), [["newt"], ["toad"]]);
    }

    #[test]
    fn works_with_has_the_added_the_named_and_the_variants() {
        let mut lib = Library::default();
        for (id, name) in [("king", "Mud King"), ("newt", "Bog Newt"), ("toad", "Toad"), ("frog", "Frog"), ("old", "Mud King, Elder")] {
            lib.insert(dnd_core::Entry::Creature(Creature { id: id.into(), name: name.into(), ..Default::default() }), None);
        }
        let texts = [("Toads, a bog newt, more toads and an elder mud king.", "")];
        let works = |lib: &Library| Works::new(&texts, lib, "king");
        let w = works(&lib);
        assert_eq!((w.others, w.variants, w.added), (vec![vec!["toad".to_string()], vec!["newt".to_string()]], vec!["old".to_string()], 0));
        lib.works_with.add("frog", "king");
        lib.works_with.remove("king", &["toad".into(), "old".into()]);
        let w = works(&lib);
        assert_eq!((w.others, w.added), (vec![vec!["frog".to_string()], vec!["newt".to_string()]], 1));
        assert!(w.variants.is_empty());
        assert_eq!(w.removed, [("old".to_string(), true), ("toad".to_string(), true)]);
        // one that is named and added is there once
        lib.works_with.add("king", "newt");
        assert_eq!(works(&lib).others, [["frog"], ["newt"]]);
        // a creature that is gone isn't shown
        lib.works_with.add("king", "nobody");
        assert_eq!(works(&lib).added, 2);
    }

    #[test]
    fn works_with_has_those_whose_lore_names_it_and_its_family() {
        let mut lib = Library::default();
        for (id, name, lore) in [("newt", "Newt", ""), ("king", "Newt King", ""), ("toad", "Toad", "Toads serve newts."), ("eel", "Eel", "")] {
            lib.insert(dnd_core::Entry::Creature(Creature { id: id.into(), name: name.into(), lore: lore.into(), ..Default::default() }), None);
        }
        let works = |lib: &Library, id: &str| Works::new(&[], lib, id);
        let w = works(&lib, "newt");
        assert_eq!((w.others, w.family), (vec![vec!["toad".to_string()]], vec![vec!["king".to_string()]]));
        // put there by the DM, it isn't there twice
        lib.works_with.add("newt", "king");
        let w = works(&lib, "newt");
        assert_eq!((w.others, w.family.len()), (vec![vec!["king".to_string()], vec!["toad".to_string()]], 0));
        // taken out, it can be put back
        lib.works_with.remove("newt", &["toad".into(), "king".into()]);
        let w = works(&lib, "newt");
        assert!(w.others.is_empty() && w.family.is_empty());
        assert_eq!(w.removed, [("king".to_string(), true), ("toad".to_string(), true)]);
        assert_eq!(works(&lib, "eel"), Works::default());
    }

    #[test]
    fn a_book_that_has_its_own_of_a_name_leads_to_it() {
        let root = std::env::temp_dir().join(format!("dnd-dm-own-book-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (pack, id, name) in [("Old", "newt", "Newt"), ("Old", "toad", "Toad"), ("New", "newt_new", "Newt (New)"), ("New", "eel_a", "Toad (Wet)"), ("New", "eel_b", "Toad (Dry)")] {
            let dir = root.join(pack).join("creatures");
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(root.join(pack).join("pack.toml"), format!("name = \"{pack}\"\n")).unwrap();
            std::fs::write(dir.join(format!("{id}.toml")), format!("id = \"{id}\"\nname = \"{name}\"\n")).unwrap();
        }
        let lib = Library::load_packs(std::slice::from_ref(&root));
        let _ = std::fs::remove_dir_all(&root);
        assert!(lib.warnings.is_empty(), "{:?}", lib.warnings);
        let of = |book: &str, id: &str| named(&[("Newts and a toad.", book)], &lib, id);
        assert_eq!(of("New", "toad"), [["newt_new"]]);
        assert_eq!(of("Old", "toad"), [["newt"]]);
        assert_eq!(of("", "toad"), [["newt"]]);
        // its own name is no link, and of two in the book neither is taken
        assert_eq!(of("New", "newt_new"), [["toad"]]);
    }

    #[test]
    fn links_split_the_text_they_are_in() {
        let mut job = LayoutJob::default();
        job.append("one ", 0.0, Default::default());
        job.append("two three", 0.0, Default::default());
        let j = underline(job, &[4..7, 8..13]);
        assert_eq!(j.sections.iter().map(|s| (&j.text[s.byte_range.clone()], s.format.underline.width > 0.0)).collect::<Vec<_>>(), [("one ", false), ("two", true), (" ", false), ("three", true)]);
    }
}
