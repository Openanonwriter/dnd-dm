//! Manual dice: the DM rolls real dice and types what they show.
//!
//! With Manual on, every roll the DM makes in the app (the top bar's Roll,
//! initiative, attacks and their damage, spells and the saves against them)
//! stops at a box asking for the next die. Under the hood the action is run
//! with the numbers typed so far; at the first die with no number yet,
//! everything it did is put back and that die is asked for. Once every die
//! has a number the action is done for real, and recorded as usual.
//!
//! A roll button calls [`start`] with a key, and reads what happened with
//! [`finished`] each frame (at once, with Manual off).

use dnd_core::rng::Ask;
use dnd_core::World;
use eframe::egui;
use std::cell::RefCell;

use crate::ui::theme;

/// What a roll did: the text to show, or why it couldn't.
pub type Outcome = Result<String, String>;

type Action = Box<dyn FnMut(&mut World) -> Outcome>;

struct Pending {
    key: &'static str,
    what: String,
    run: Action,
    given: Vec<u32>,
    ask: Ask,
    input: String,
}

#[derive(Default)]
struct State {
    on: bool,
    pending: Option<Pending>,
    done: Vec<(&'static str, Outcome)>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

pub fn is_on() -> bool {
    STATE.with(|s| s.borrow().on)
}

/// Turn Manual on or off. Turned off, a roll waiting for a number is dropped.
pub fn set_on(on: bool) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.on = on;
        if !on {
            s.pending = None;
        }
    });
}

/// The die a roll is waiting for, if one is.
#[cfg(test)]
fn asking() -> Option<Ask> {
    STATE.with(|s| s.borrow().pending.as_ref().map(|p| p.ask.clone()))
}

/// The DM typed `n` for the die asked for. False when that die can't show it.
/// Done, the roll's result is waiting in [`finished`]; else the next die is asked.
fn give(w: &mut World, n: u32) -> bool {
    let Some(mut p) = STATE.with(|s| s.borrow_mut().pending.take()) else { return false };
    if !p.ask.range().contains(&n) {
        STATE.with(|s| s.borrow_mut().pending = Some(p));
        return false;
    }
    p.given.push(n);
    p.input.clear();
    match attempt(w, &mut p.run, &p.given) {
        Ok(out) => STATE.with(|s| s.borrow_mut().done.push((p.key, out))),
        Err(ask) => {
            p.ask = ask;
            STATE.with(|s| s.borrow_mut().pending = Some(p));
        }
    }
    true
}

/// Make a roll. `what` says whose and which ("Goblin: Scimitar"); `key`
/// is how the button finds its result again in [`finished`].
pub fn start(w: &mut World, key: &'static str, what: impl Into<String>, run: impl FnMut(&mut World) -> Outcome + 'static) {
    let mut run: Action = Box::new(run);
    if !is_on() {
        let out = run(w);
        STATE.with(|s| s.borrow_mut().done.push((key, out)));
        return;
    }
    let what = what.into();
    match attempt(w, &mut run, &[]) {
        Ok(out) => STATE.with(|s| s.borrow_mut().done.push((key, out))),
        Err(ask) => STATE.with(|s| s.borrow_mut().pending = Some(Pending { key, what, run, given: Vec::new(), ask, input: String::new() })),
    }
}

/// What the roll made with `key` did, once it is done.
pub fn finished(key: &str) -> Option<Outcome> {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let i = s.done.iter().position(|(k, _)| *k == key)?;
        Some(s.done.remove(i).1)
    })
}

/// Run the action with these numbers for its dice. When it needs one more,
/// what it did is put back and the die it needs is returned.
fn attempt(w: &mut World, run: &mut Action, given: &[u32]) -> Result<Outcome, Ask> {
    w.with_dice(given, |w| run(w))
}

/// The box asking for the next die, over everything else.
pub fn window(ctx: &egui::Context, world: &dnd_server::SharedWorld) {
    let Some(mut p) = STATE.with(|s| s.borrow_mut().pending.take()) else { return };
    let mut accept = false;
    let mut cancel = false;
    egui::Window::new("Roll it yourself").id(egui::Id::new("manual_roll")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).default_width(340.0).show(ctx, |ui| {
        ui.label(egui::RichText::new(&p.what).strong().size(16.0));
        if !p.ask.about.is_empty() && !p.what.contains(p.ask.about.as_str()) {
            ui.label(&p.ask.about);
        }
        let dice = p.ask.dice();
        let say = if p.ask.count > 1 { format!("Roll {dice} and type their total") } else { format!("Roll a {dice} and type what it shows") };
        ui.label(theme::accent(say));
        if !p.given.is_empty() {
            let so_far: Vec<String> = p.given.iter().map(|n| n.to_string()).collect();
            ui.label(theme::muted(format!("Typed so far: {}", so_far.join(", "))).small());
        }
        ui.horizontal(|ui| {
            let r = ui.add(theme::line_edit(&mut p.input).desired_width(80.0).hint_text(format!("{}–{}", p.ask.range().start(), p.ask.range().end())));
            // numbers only
            p.input.retain(|c| c.is_ascii_digit());
            p.input.truncate(4);
            if !r.has_focus() && p.input.is_empty() {
                r.request_focus();
            }
            let valid = p.input.parse::<u32>().ok().filter(|n| p.ask.range().contains(n));
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.add_enabled(valid.is_some(), theme::primary("Accept")).clicked() || (enter && valid.is_some()) {
                accept = true;
            }
            if ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                cancel = true;
            }
        });
        if !p.input.is_empty() && p.input.parse::<u32>().ok().filter(|n| p.ask.range().contains(n)).is_none() {
            ui.label(egui::RichText::new(format!("A {dice} shows {} to {}.", p.ask.range().start(), p.ask.range().end())).color(theme::BAD).small());
        }

        ui.label(theme::muted("Cancel: nothing is rolled or recorded.").small());
    });
    if cancel {
        return;
    }
    let typed = p.input.parse::<u32>().ok().filter(|_| accept);
    STATE.with(|s| s.borrow_mut().pending = Some(p));
    if let Some(n) = typed {
        give(&mut world.write().unwrap(), n);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two rolls in one action: each die is asked for in turn, nothing is
    /// recorded until the last is in, and then it is, once.
    #[test]
    fn dice_typed_in_one_after_the_other() {
        let mut w = World::default();
        let rev = w.revision;
        let roll = |w: &mut World| -> Outcome {
            let a = w.roll("1d20 + 2").map_err(|e| e.to_string())?;
            let b = w.roll("2d6").map_err(|e| e.to_string())?;
            w.campaign.log(format!("rolled {} and {}", a.int(), b.int()));
            w.touch();
            Ok(format!("{} and {}", a.int(), b.int()))
        };
        set_on(true);
        start(&mut w, "t", "Two rolls", roll);
        assert!(finished("t").is_none());
        assert_eq!(asking().map(|a| (a.dice(), a.about)), Some(("d20".to_string(), "1d20 + 2".to_string())));
        assert!(w.campaign.log.is_empty() && w.revision == rev, "nothing kept while numbers are missing");
        assert!(give(&mut w, 15));
        assert_eq!(asking().map(|a| a.dice()), Some("2d6".into()), "the damage dice next, together");
        assert!(w.campaign.log.is_empty());
        assert!(!give(&mut w, 13), "2d6 can't show 13");
        assert!(give(&mut w, 7));
        assert_eq!(finished("t"), Some(Ok("17 and 7".into())));
        assert!(asking().is_none());
        assert_eq!(w.campaign.log.len(), 1, "recorded once");

        // cancelled: nothing at all
        start(&mut w, "t", "Two rolls", roll);
        STATE.with(|s| s.borrow_mut().pending = None);
        assert!(finished("t").is_none());
        assert_eq!(w.campaign.log.len(), 1);

        // Manual off: rolled at once, as before
        set_on(false);
        start(&mut w, "t", "Two rolls", roll);
        assert!(finished("t").is_some_and(|o| o.is_ok()));
        assert_eq!(w.campaign.log.len(), 2);
    }
}
