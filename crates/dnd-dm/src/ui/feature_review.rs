//! The Content screen's Review tab: homebrew features that do nothing on
//! the sheet or the map yet, each with what Suggest from text reads in it,
//! to accept, edit or skip (see `dnd_core::feature_review`). Nothing is
//! written without a click.

use std::collections::HashSet;

use crate::app::DmApp;
use crate::ui::content::{homebrew_dir, save_target, select, write_entry};
use crate::ui::theme::{self, section};
use dnd_core::feature_review::{accept, candidates, counts, Candidate, Skipped};
use eframe::egui;

#[derive(Default)]
pub struct ReviewState {
    /// The features to look at, worked out when the tab opens and after a change.
    list: Option<Vec<Candidate>>,
    /// The features that do nothing yet, and how many get a suggestion.
    counts: (usize, usize),
    /// Ticked rows, by key.
    checked: HashSet<String>,
    /// Only this kind's ("" for all).
    kind: String,
    /// A line on what the last click did.
    said: String,
}

impl ReviewState {
    /// Work the list out again next time.
    pub fn stale(&mut self) {
        self.list = None;
    }
}

/// Put each one's suggestion (or what it works like) into its entry's file.
/// How many were saved, and the errors.
fn accept_all(app: &mut DmApp, rows: &[(Candidate, bool)]) -> (usize, Vec<String>) {
    let mut done = 0;
    let mut bad = Vec::new();
    for (c, like) in rows {
        let entry = app.world.read().unwrap().library.get(c.kind, &c.id);
        let Some(mut entry) = entry else { continue };
        let (effect, like) = if *like { (None, c.like.as_str()) } else { (Some(c.suggestion.clone()), "") };
        if !accept(&mut entry, &c.feature, effect, like) {
            bad.push(format!("{}: not found in {}", c.feature, c.entry_name));
            continue;
        }
        let (path, _) = save_target(app, c.kind, &c.id);
        match write_entry(&path, &entry) {
            Ok(()) => {
                // the library holds the new one at once, for the next in the same entry
                app.world.write().unwrap().library.insert(entry, Some(path));
                done += 1;
            }
            Err(e) => bad.push(format!("{}: {e}", c.feature)),
        }
    }
    if done > 0 {
        app.world.write().unwrap().reload_content();
    }
    (done, bad)
}

pub fn show(app: &mut DmApp, ui: &mut egui::Ui) {
    let homebrew = homebrew_dir(app);
    if app.content.review.list.is_none() {
        let skipped = Skipped::load(&homebrew);
        let w = app.world.read().unwrap();
        let list = candidates(&w.library, &homebrew, &skipped);
        let n = counts(&w.library, &homebrew, &skipped);
        drop(w);
        let r = &mut app.content.review;
        r.checked.retain(|k| list.iter().any(|c| &c.key() == k));
        r.counts = n;
        r.list = Some(list);
    }
    let list = app.content.review.list.clone().unwrap_or_default();
    section(ui, "Review homebrew features");
    ui.label(theme::muted(format!(
        "{} of your homebrew features do nothing on the sheet or the map yet. Suggest from text reads something in {} of them, shown here to check: Accept saves it into the entry's file, Edit opens the entry, Skip hides it for good.",
        app.content.review.counts.0, app.content.review.counts.1
    )));
    let mut accept_rows: Vec<(Candidate, bool)> = Vec::new();
    let mut skip: Vec<String> = Vec::new();
    let mut edit: Option<(dnd_core::Kind, String, String)> = None;
    ui.horizontal_wrapped(|ui| {
        let r = &mut app.content.review;
        if theme::chip(ui, r.kind.is_empty(), format!("All  {}", list.len())).clicked() {
            r.kind.clear();
        }
        for k in dnd_core::feature_review::KINDS {
            let n = list.iter().filter(|c| c.kind == k).count();
            if n > 0 && theme::chip(ui, r.kind == k.label(), format!("{}  {n}", k.label())).clicked() {
                r.kind = k.label().to_string();
            }
        }
        ui.separator();
        let ticked: Vec<Candidate> = list.iter().filter(|c| r.checked.contains(&c.key())).cloned().collect();
        if ui.add_enabled(!ticked.is_empty(), egui::Button::new(format!("Accept the {} ticked", ticked.len()))).clicked() {
            accept_rows = ticked.iter().map(|c| (c.clone(), false)).collect();
        }
        if ui.add_enabled(!ticked.is_empty(), egui::Button::new("Skip the ticked")).clicked() {
            skip = ticked.iter().map(Candidate::key).collect();
        }
        if ui.button("Refresh").on_hover_text("Read the homebrew again").clicked() {
            r.stale();
        }
    });
    if !app.content.review.said.is_empty() {
        ui.label(theme::accent(&app.content.review.said).small());
    }
    ui.separator();
    let kind = app.content.review.kind.clone();
    let shown: Vec<&Candidate> = list.iter().filter(|c| kind.is_empty() || c.kind.label() == kind).collect();
    if shown.is_empty() {
        ui.label(theme::muted("Nothing to review: every homebrew feature whose text Suggest can read already does something, or was skipped."));
    }
    egui::ScrollArea::vertical().id_salt("feature_review").show(ui, |ui| {
        let mut last = String::new();
        for c in shown {
            let head = format!("{} · {}", c.kind.label(), c.entry_name);
            if head != last {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(&head).strong().color(theme::ORANGE));
                last = head;
            }
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let key = c.key();
                    let mut on = app.content.review.checked.contains(&key);
                    if ui.checkbox(&mut on, "").changed() {
                        if on {
                            app.content.review.checked.insert(key.clone());
                        } else {
                            app.content.review.checked.remove(&key);
                        }
                    }
                    ui.label(egui::RichText::new(&c.feature).strong());
                    if c.level > 0 {
                        ui.label(theme::muted(format!("level {}", c.level)).small());
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Skip").on_hover_text("Don't show it here again").clicked() {
                            skip.push(key.clone());
                        }
                        if ui.button("Edit").on_hover_text("Open the entry, to fill it in yourself").clicked() {
                            edit = Some((c.kind, c.id.clone(), c.feature.clone()));
                        }
                        if !c.like.is_empty() && ui.button(format!("Works like {}", c.like)).on_hover_text("Its text names this feature: work like it").clicked() {
                            accept_rows.push((c.clone(), true));
                        }
                        if !c.said().is_empty() && ui.button("Accept").on_hover_text("Save this into the entry's file").clicked() {
                            accept_rows.push((c.clone(), false));
                        }
                    });
                });
                let said = c.said();
                if !said.is_empty() {
                    ui.label(theme::accent(format!("Suggested: {said}")));
                }
                let text: String = c.description.chars().take(240).collect();
                let more = if c.description.chars().count() > 240 { "…" } else { "" };
                ui.label(theme::muted(format!("{text}{more}")).small());
            });
        }
    });
    if !accept_rows.is_empty() {
        let (done, bad) = accept_all(app, &accept_rows);
        let r = &mut app.content.review;
        r.said = if bad.is_empty() { format!("Saved {done}.") } else { format!("Saved {done}. {}", bad.join("; ")) };
        r.stale();
    }
    if !skip.is_empty() {
        let mut s = Skipped::load(&homebrew);
        let n = skip.len();
        for k in skip {
            s.skip(k);
        }
        let r = &mut app.content.review;
        r.said = match s.save(&homebrew) {
            Ok(()) => format!("Skipped {n}."),
            Err(e) => format!("Couldn't keep the skip list: {e}"),
        };
        r.stale();
    }
    if let Some((kind, id, feature)) = edit {
        app.content.review_open = false;
        app.content.kind = Some(kind);
        select(app, kind, &id);
        app.content.info = format!("{feature} is under Features: fill in What it does there.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnd_core::feature_review::SKIP_FILE;
    use dnd_core::{Entry, Kind, Library};

    #[test]
    fn homebrew_features_are_suggested_accepted_and_skipped() {
        let root = std::env::temp_dir().join(format!("dnd-dm-review-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let hb = root.join("homebrew");
        std::fs::create_dir_all(hb.join("subclasses")).unwrap();
        // two made-up subclasses in one file
        let file = hb.join("subclasses").join("made_up_paths.toml");
        std::fs::write(
            &file,
            r#"
[[subclasses]]
id = "made_up_sting"
name = "Path of the Made-up Sting"
class = "barbarian"
[[subclasses.features]]
name = "Made-up Sting"
level = 3
description = "When you hit a creature with a melee weapon, it takes an extra 1d4 poison damage."
[[subclasses.features]]
name = "Made-up Calm"
level = 6
description = "You feel calm."
[[subclasses.features]]
name = "Made-up Mist"
level = 10
description = "Each creature within 10 feet of you must make a Wisdom saving throw or be frightened."
[[subclasses.features]]
name = "Made-up Second"
level = 14
works_like = "Second Wind"
description = "You regain 1d10 hit points."

[[subclasses]]
id = "made_up_other"
name = "Path of the Made-up Other"
class = "barbarian"
[[subclasses.features]]
name = "Made-up Other"
description = "Nothing to read here."
"#,
        )
        .unwrap();
        let load = || Library::load_packs(std::slice::from_ref(&hb));
        let lib = load();
        let list = candidates(&lib, &hb, &Skipped::default());
        let names: Vec<&str> = list.iter().map(|c| c.feature.as_str()).collect();
        assert_eq!(names, ["Made-up Sting", "Made-up Mist"], "the calm one says nothing to read; the one that works like Second Wind is filled in");
        assert_eq!(counts(&lib, &hb, &Skipped::default()), (4, 2));
        let sting = &list[0];
        assert_eq!(sting.said(), "on a melee weapon hit · 1d4 poison");

        // accepting writes it into the file, and leaves the other subclass in the file alone
        let mut entry = lib.get(Kind::Subclass, "made_up_sting").unwrap();
        assert!(accept(&mut entry, "Made-up Sting", Some(sting.suggestion.clone()), ""));
        write_entry(&file, &entry).unwrap();
        let lib = load();
        let Some(Entry::Subclass(s)) = lib.get(Kind::Subclass, "made_up_sting") else { panic!() };
        let e = s.features.iter().find(|f| f.name == "Made-up Sting").and_then(|f| f.effect.clone()).unwrap();
        assert_eq!((e.when.as_str(), e.damage.as_str(), e.damage_type.as_str()), ("on_hit", "1d4", "poison"));
        assert!(lib.get(Kind::Subclass, "made_up_other").is_some());
        assert_eq!(candidates(&lib, &hb, &Skipped::default()).len(), 1);

        // skipping keeps it out, in a file of the homebrew folder
        let mut skipped = Skipped::load(&hb);
        skipped.skip(list[1].key());
        skipped.save(&hb).unwrap();
        assert!(hb.join(SKIP_FILE).exists());
        assert!(candidates(&lib, &hb, &Skipped::load(&hb)).is_empty());
        // and features outside the homebrew folder aren't looked at
        assert!(candidates(&lib, &root.join("elsewhere"), &Skipped::default()).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }
}
