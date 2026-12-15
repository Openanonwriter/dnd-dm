use crate::paths::Paths;
use crate::ui;
use crate::ui::theme;
use dnd_core::{Kind, World};
use dnd_server::{ServerHandle, SharedWorld};
use eframe::egui;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Dashboard,
    Content,
    Characters,
    Encounter,
    Map,
    Setting,
    Campaign,
    Tarot,
    Soundboard,
}

impl View {
    pub const ALL: [View; 9] = [View::Dashboard, View::Campaign, View::Setting, View::Characters, View::Encounter, View::Map, View::Soundboard, View::Tarot, View::Content];
    pub fn label(self) -> &'static str {
        match self {
            View::Dashboard => "🏠  Dashboard",
            View::Content => "📚  Content",
            View::Characters => "👤  Characters",
            View::Encounter => "⚔  Encounters",
            View::Map => "🗺  Map",
            View::Setting => "🌍  Setting",
            View::Campaign => "💾  Campaign",
            View::Tarot => "🃏  Tarot",
            View::Soundboard => "🔊  Soundboard",
        }
    }
}

pub struct Status {
    pub text: String,
    pub error: bool,
    pub at: Instant,
}

pub struct DmApp {
    pub world: SharedWorld,
    pub paths: Paths,
    pub view: View,
    pub server: Option<ServerHandle>,
    pub server_error: String,
    pub ips: Vec<String>,
    pub status: Option<Status>,
    pub dice_formula: String,
    pub dice_log: Vec<String>,
    pub content: ui::content::ContentState,
    pub characters: ui::characters::CharState,
    pub encounter: ui::encounter::EncounterState,
    pub map: ui::map::MapViewState,
    pub campaign: ui::campaign::CampaignState,
    pub dashboard: ui::dashboard::DashState,
    pub tarot: ui::tarot::TarotState,
    // autosave
    pub seen_revision: u64,
    pub saved_revision: u64,
    pub last_change: Instant,
    pub autosave: bool,
    pub shot: crate::shot::Shot,
    /// A campaign opened from a folder (DND_DM_CAMPAIGN) saves back there,
    /// never over the campaign of the same name in saves/.
    pub campaign_dir: Option<std::path::PathBuf>,
    /// Sound playing from tracks kept with content, the setting and the campaign.
    pub audio: crate::audio::AudioPlayer,
    /// The Soundboard screen and the DM's board.
    pub board: ui::soundboard::BoardState,
    /// Picture-taking runs (DND_DM_SHOT) never save anything.
    pub no_save: bool,
    /// No campaign is running (picked "None" on the dashboard): a blank one
    /// stands in, is never saved, and the campaign pages say so.
    pub no_campaign: bool,
}

pub const AUTOSAVE_DELAY: Duration = Duration::from_millis(1200);

impl DmApp {
    pub fn new(cc: &eframe::CreationContext<'_>, paths: Paths) -> Self {
        theme::apply(&cc.egui_ctx);
        let mut world = World::new(paths.content_dirs.clone());
        world.campaign.settings.port = paths.config.port;
        // reopen the most recent campaign, if any
        // development aid: DND_DM_CAMPAIGN opens that campaign folder instead
        let wanted = std::env::var("DND_DM_CAMPAIGN").ok().map(std::path::PathBuf::from).map(|d| (String::new(), d, String::new()));
        let saves = dnd_core::save::list_campaigns(&paths.saves_dir);
        // saves from before the shared roster move their characters into it
        // (once; a picture-taking run changes nothing)
        if std::env::var("DND_DM_SHOT").is_err() {
            for (name, dir, _) in saves.iter().rev() {
                if let Err(e) = dnd_core::save::move_to_roster(dir, &paths.characters_dir) {
                    eprintln!("couldn't move the characters of '{name}' into the roster: {e:#}");
                }
            }
        }
        // the campaign picked last time on the dashboard (or none), else the newest
        let remembered = ui::dashboard::remembered(&paths.saves_dir);
        let no_campaign = wanted.is_none() && remembered.as_deref() == Some("");
        let pick = remembered.filter(|r| !r.is_empty()).and_then(|r| saves.iter().find(|(_, d, _)| d.file_name().map(|n| n.to_string_lossy() == r.as_str()).unwrap_or(false)).cloned());
        if no_campaign {
            world.campaign = dnd_core::Campaign::new("");
        }
        if let Some((_, dir, _)) = wanted.or(pick).or_else(|| if no_campaign { None } else { saves.into_iter().next() }) {
            if let Ok(c) = dnd_core::save::load_campaign_with_roster(&dir, &paths.characters_dir) {
                let port = world.campaign.settings.port;
                world.replace_campaign(c);
                world.campaign.settings.game_live = false;
                if world.campaign.settings.port == 0 {
                    world.campaign.settings.port = port;
                }
            }
        }
        // every other character the DM has, in or out of other campaigns
        world.set_roster(dnd_core::save::load_roster(&paths.characters_dir));
        let rev = world.revision;
        let world: SharedWorld = Arc::new(RwLock::new(world));
        let mut app = Self {
            world,
            paths,
            view: View::Dashboard,
            server: None,
            server_error: String::new(),
            ips: dnd_server::local_ips(),
            status: None,
            dice_formula: "1d20".into(),
            dice_log: Vec::new(),
            content: Default::default(),
            characters: Default::default(),
            encounter: Default::default(),
            map: Default::default(),
            campaign: Default::default(),
            dashboard: Default::default(),
            tarot: Default::default(),
            seen_revision: rev,
            saved_revision: rev,
            last_change: Instant::now(),
            autosave: true,
            shot: crate::shot::Shot::from_env(),
            campaign_dir: std::env::var("DND_DM_CAMPAIGN").ok().map(std::path::PathBuf::from),
            audio: Default::default(),
            board: Default::default(),
            no_save: std::env::var("DND_DM_SHOT").is_ok(),
            no_campaign,
        };
        if let Ok(v) = std::env::var("DND_DM_VIEW") {
            app.view = match v.as_str() {
                "map" => View::Map,
                "encounter" => View::Encounter,
                "characters" => View::Characters,
                "content" => View::Content,
                "setting" => View::Setting,
                "campaign" => View::Campaign,
                "tarot" => View::Tarot,
                "soundboard" => View::Soundboard,
                _ => View::Dashboard,
            };
        }
        if std::env::var("DND_DM_CONTENT_KIND").is_ok_and(|k| k == "tokens") {
            app.content.tokens = true;
        }
        if let Some(k) = std::env::var("DND_DM_CONTENT_KIND").ok().and_then(|k| dnd_core::Kind::from_folder(&k)) {
            app.content.kind = Some(k);
            app.content.selected = std::env::var("DND_DM_SELECT").ok();
        }
        if let Ok(t) = std::env::var("DND_DM_CAMPAIGN_TAB") {
            app.campaign.tab = match t.as_str() {
                "notes" => ui::campaign::Tab::Notes,
                "sheets" => ui::campaign::Tab::Sheets,
                _ => ui::campaign::Tab::Game,
            };
        }
        if let Ok(t) = std::env::var("DND_DM_SETTING_TAB") {
            use ui::setting::Tab;
            app.campaign.setting.tab = match t.as_str() {
                "calendar" => Tab::Calendar,
                "timeline" => Tab::Timeline,
                "graph" => Tab::Graph,
                "maps" => {
                    app.campaign.setting.maps.selected = std::env::var("DND_DM_SELECT").ok();
                    Tab::Maps
                }
                "files" => {
                    app.campaign.setting.files_selected = std::env::var("DND_DM_SELECT").ok();
                    Tab::Files
                }
                "content" => Tab::Content,
                _ => Tab::Overview,
            };
        }
        if std::env::var("DND_DM_ADD_SETTING").is_ok() {
            ui::setting::start_adding(&mut app);
        }
        app.encounter.selected = std::env::var("DND_DM_SELECT").ok();
        app.characters.selected = std::env::var("DND_DM_SELECT").ok();
        if std::env::var("DND_DM_TAROT_TAB").as_deref() == Ok("deck") {
            app.tarot.tab = ui::tarot::Tab::Deck;
            app.tarot.selected = std::env::var("DND_DM_SELECT").ok();
        }
        if std::env::var("DND_DM_TAROT_TAB").as_deref() == Ok("fate") {
            app.tarot.tab = ui::tarot::Tab::Fate;
        }
        if std::env::var("DND_DM_TAROT_TAB").as_deref() == Ok("encounters") {
            app.tarot.tab = ui::tarot::Tab::Encounters;
            app.tarot.encounter = std::env::var("DND_DM_SELECT").ok();
        }
        if let Some(n) = std::env::var("DND_DM_TAROT_DRAW").ok().and_then(|n| n.parse().ok()) {
            let w = app.world.read().unwrap();
            app.tarot.shot_draw(&w.library, n);
        }
        if let Ok(t) = std::env::var("DND_DM_CHAR_TAB") {
            use crate::ui::characters::Tab;
            app.characters.tab = match t.as_str() {
                "sheet" => Tab::Sheet,
                "inventory" => Tab::Inventory,
                "spells" => Tab::Spells,
                "modifiers" => Tab::Modifiers,
                "notes" => Tab::Notes,
                "player_notes" => Tab::PlayerNotes,
                _ => Tab::Build,
            };
        }
        // a picture-taking run stays off the network
        if app.paths.config.autostart_server && std::env::var("DND_DM_SHOT").is_err() {
            app.start_server();
        }
        app
    }

    pub fn set_status(&mut self, text: impl Into<String>, error: bool) {
        self.status = Some(Status { text: text.into(), error, at: Instant::now() });
    }

    pub fn start_server(&mut self) {
        if self.server.is_some() {
            return;
        }
        let port = self.world.read().unwrap().campaign.settings.port;
        match dnd_server::start(self.world.clone(), port) {
            Ok(h) => {
                self.server_error.clear();
                self.set_status(format!("Server listening on port {}", h.addr.port()), false);
                self.server = Some(h);
                self.ips = dnd_server::local_ips();
            }
            Err(e) => {
                self.server_error = format!("{e:#}");
                self.set_status(format!("Server failed: {e:#}"), true);
            }
        }
    }

    pub fn stop_server(&mut self) {
        if let Some(h) = self.server.take() {
            h.stop();
            self.set_status("Server stopped", false);
        }
    }

    pub fn roll_dice(&mut self) {
        let formula = self.dice_formula.trim().to_string();
        if formula.is_empty() {
            return;
        }
        let mut w = self.world.write().unwrap();
        match w.roll(&formula) {
            Ok(r) => {
                let detail: Vec<String> = r.rolls.iter().map(|d| d.to_string()).collect();
                let line = if detail.is_empty() { format!("{formula} = {}", r.int()) } else { format!("{formula} = {}   [{}]", r.int(), detail.join(", ")) };
                w.campaign.log(format!("DM rolled {line}"));
                self.dice_log.insert(0, line);
                self.dice_log.truncate(12);
            }
            Err(e) => {
                self.dice_log.insert(0, format!("{formula}: {e}"));
            }
        }
    }

    /// Save the campaign a moment after the last change.
    fn maybe_autosave(&mut self, force: bool) {
        let rev = self.world.read().unwrap().revision;
        if rev != self.seen_revision {
            // whatever moved, the party remembers what it can now see
            let mut w = self.world.write().unwrap();
            if w.update_explored() {
                w.touch();
            }
            drop(w);
            self.seen_revision = rev;
            self.last_change = Instant::now();
        }
        if rev == self.saved_revision || self.no_save {
            return;
        }
        if force || (self.autosave && self.last_change.elapsed() >= AUTOSAVE_DELAY) {
            match ui::campaign::save_quiet(self) {
                Ok(_) => self.saved_revision = rev,
                Err(e) => {
                    self.set_status(format!("Autosave failed: {e:#}"), true);
                    self.saved_revision = rev; // don't retry every frame
                }
            }
        }
    }

    /// Under the top bar while sound plays: each track, to pause, stop or
    /// fade out.
    fn now_playing(&mut self, ctx: &egui::Context) {
        // an [[audio:Name]] link clicked last frame
        if let Some(name) = self.audio.pending.take() {
            ui::sounds::play_named(self, &name);
        }
        if self.audio.tick() {
            ctx.request_repaint();
        } else if !self.audio.playing.is_empty() {
            // to notice when a track ends
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        if self.audio.playing.is_empty() && self.audio.error.is_empty() {
            return;
        }
        egui::TopBottomPanel::top("now_playing").frame(egui::Frame::new().fill(theme::CARD).inner_margin(egui::Margin::symmetric(10, 4))).show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::accent("♫ Now playing"));
                let mut act: Option<(usize, u8)> = None;
                for (i, p) in self.audio.playing.iter().enumerate() {
                    ui.separator();
                    let title = format!("{}{}", p.title, if p.looped { " 🔁" } else { "" });
                    ui.label(if p.fading() { theme::muted(format!("{title} (fading)")) } else { egui::RichText::new(title) }).on_hover_text(p.path.display().to_string());
                    if ui.small_button(if p.paused() { "▶" } else { "⏸" }).on_hover_text(if p.paused() { "Play on" } else { "Pause" }).clicked() {
                        act = Some((i, 0));
                    }
                    if !p.fading() && ui.small_button("Fade out").clicked() {
                        act = Some((i, 1));
                    }
                    if ui.small_button("⏹").on_hover_text("Stop").clicked() {
                        act = Some((i, 2));
                    }
                }
                match act {
                    Some((i, 0)) => self.audio.pause_or_resume(i),
                    Some((i, 1)) => self.audio.fade_out(i),
                    Some((i, _)) => self.audio.stop(i),
                    None => {}
                }
                if self.audio.playing.len() > 1 {
                    ui.separator();
                    if ui.small_button("Stop all").clicked() {
                        self.audio.stop_all();
                    }
                }
                if !self.audio.error.is_empty() {
                    ui.separator();
                    ui.colored_label(theme::BAD, &self.audio.error);
                    if ui.small_button("✖").clicked() {
                        self.audio.error.clear();
                    }
                }
            });
        });
    }

    fn top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top").frame(egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin::symmetric(10, 6))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("⬣ dnd-dm").color(theme::ORANGE).strong().size(18.0));
                ui.separator();
                let (name, rev, pcs) = {
                    let w = self.world.read().unwrap();
                    (w.campaign.name.clone(), w.revision, w.campaign.characters.len())
                };
                if self.no_campaign {
                    ui.label(theme::muted("No campaign running"));
                } else {
                    ui.label(egui::RichText::new(&name).strong().size(16.0));
                    if let Some(day) = ui::setting::today(self) {
                        ui.label(theme::accent(day));
                    }
                    ui.label(theme::muted(format!("{pcs} PCs")));
                }
                let unsaved = rev != self.saved_revision;
                if unsaved {
                    ui.label(egui::RichText::new("⏺ saving…").color(theme::ORANGE).small());
                } else if !self.no_campaign {
                    ui.label(egui::RichText::new("⏺ saved").color(theme::GOOD).small());
                }
                ui.separator();
                match &self.server {
                    Some(h) => {
                        ui.colored_label(theme::GOOD, format!("⏺ server :{}", h.addr.port()));
                        if ui.button("stop").clicked() {
                            self.stop_server();
                        }
                    }
                    None => {
                        ui.colored_label(theme::MUTED, "○ server off");
                        if ui.button("start").clicked() {
                            self.start_server();
                        }
                    }
                }
                ui.separator();
                ui.label(theme::accent("🎲"));
                let r = ui.add(crate::ui::theme::line_edit(&mut self.dice_formula).desired_width(110.0).hint_text("1d20+5"));
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.add(theme::primary("Roll")).clicked() || enter {
                    self.roll_dice();
                }
                if let Some(last) = self.dice_log.first() {
                    ui.label(egui::RichText::new(last).monospace());
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(s) = &self.status {
                        if s.at.elapsed() < Duration::from_secs(8) {
                            let c = if s.error { theme::BAD } else { theme::GOOD };
                            ui.colored_label(c, &s.text);
                        }
                    }
                });
            });
        });
    }

    fn nav(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("nav")
            .resizable(false)
            .exact_width(160.0)
            .frame(egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin::symmetric(8, 10)))
            .show(ctx, |ui| {
                // footer first, so the list above scrolls instead of running under it in a short window
                egui::TopBottomPanel::bottom("nav_foot").frame(egui::Frame::new().fill(theme::BG)).show_separator_line(false).show_inside(ui, |ui| {
                    ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                        ui.add_space(6.0);
                        ui.label(theme::muted(format!("v{}", env!("CARGO_PKG_VERSION"))).small());
                        ui.checkbox(&mut self.autosave, "Autosave").on_hover_text("Save the campaign ~1 s after every change");
                        if !self.dice_log.is_empty() {
                            ui.collapsing("Roll history", |ui| {
                                for l in &self.dice_log {
                                    ui.label(egui::RichText::new(l).small().monospace());
                                }
                            });
                        }
                    });
                });
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for v in View::ALL {
                        let selected = self.view == v;
                        let text = egui::RichText::new(v.label()).size(15.0).color(if selected { egui::Color32::BLACK } else { theme::TEXT });
                        let btn = egui::Button::new(text)
                            .fill(if selected { theme::ORANGE } else { egui::Color32::TRANSPARENT })
                            .stroke(egui::Stroke::NONE)
                            .min_size(egui::vec2(144.0, 34.0));
                        if ui.add(btn).clicked() {
                            self.view = v;
                        }
                    }
                    ui.add_space(12.0);
                    theme::section(ui, "Library");
                    let counts: Vec<(Kind, usize)> = {
                        let w = self.world.read().unwrap();
                        Kind::ALL.iter().map(|k| (*k, w.library.count(*k))).collect()
                    };
                    for (k, n) in counts {
                        ui.horizontal(|ui| {
                            ui.label(theme::muted(k.label()));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                // room for the scroll bar when the list scrolls
                                ui.add_space(8.0);
                                ui.label(theme::accent(n.to_string()));
                            });
                        });
                    }
                });
            });
    }
}

impl eframe::App for DmApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(400));
        self.shot.tick(ctx);
        // picture-taking runs: files "dropped" on the window once, to see a drop work
        static DROPPED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if let (Ok(_), Ok(files)) = (std::env::var("DND_DM_SHOT"), std::env::var("DND_DM_DROP")) {
            if !DROPPED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                ctx.input_mut(|i| {
                    i.raw.dropped_files.extend(files.split(';').filter(|f| !f.is_empty()).map(|f| egui::DroppedFile { path: Some(f.into()), ..Default::default() }))
                });
            } else if let Ok(name) = std::env::var("DND_DM_PLAY") {
                // and the next frame, once they're in, a track plays
                static PLAYED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
                if !PLAYED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                    self.audio.pending = Some(name);
                }
            }
        }
        ui::setting::sync(self);
        // the world knows where the save is, to find the map pictures kept there
        let dir = ui::campaign::campaign_dir(self);
        if self.world.read().unwrap().save_dir != dir {
            let mut w = self.world.write().unwrap();
            // a renamed campaign saves to a new folder: its map pictures go along
            if let (Some(old), Some(new), false) = (&w.save_dir, &dir, self.no_save) {
                copy_pictures(&old.join("maps").join("pictures"), &new.join("maps").join("pictures"));
            }
            w.save_dir = dir;
        }
        self.maybe_autosave(false);
        self.top_bar(ctx);
        self.now_playing(ctx);
        self.nav(ctx);
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::PANEL).inner_margin(12.0)).show(ctx, |ui| match self.view {
            View::Campaign | View::Encounter | View::Map if self.no_campaign => ui::dashboard::no_campaign(self, ui),
            View::Dashboard => ui::dashboard::show(self, ui),
            View::Content => ui::content::show(self, ui),
            View::Characters => ui::characters::show(self, ui),
            View::Encounter => ui::encounter::show(self, ui),
            View::Map => ui::map::show(self, ui),
            View::Setting => ui::setting::page(self, ui),
            View::Campaign => ui::campaign::show(self, ui),
            View::Tarot => ui::tarot::show(self, ui),
            View::Soundboard => ui::soundboard::show(self, ui),
        });
        ui::setting::add_dialog(self, ctx);
    }

    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        self.shot.pointer(raw_input);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.maybe_autosave(true);
        if !self.no_save {
            ui::content::flush(self);
        }
        self.stop_server();
    }
}

/// Copy the map pictures of a campaign's old save folder into its new one
/// (after a rename). Files already in the new folder are left as they are;
/// the old folder isn't touched.
fn copy_pictures(from: &std::path::Path, to: &std::path::Path) {
    let Ok(rd) = std::fs::read_dir(from) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_file() {
            let target = to.join(e.file_name());
            if !target.exists() && std::fs::create_dir_all(to).is_ok() {
                let _ = std::fs::copy(&p, &target);
            }
        }
    }
}
