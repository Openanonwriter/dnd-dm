//! Network worker. The UI thread sends [`Cmd`]s; a background thread does
//! blocking HTTP with `ureq`, holds a WebSocket for change notifications and
//! answers with [`Evt`]s. Everything is `http://` on the LAN, so no TLS.

use dnd_core::api::*;
use dnd_core::play::{ActionResult, RollMode};
use dnd_core::{Character, Sheet};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Before a Thread of Fate's id where its symbol is kept with the tarot pictures.
pub const FATE_PREFIX: &str = "fate:";

/// Before a token's key where its picture is kept with the tarot pictures.
pub const TOKEN_PREFIX: &str = "token:";
/// A painted model's facing pictures, kept with the tarot pictures by key.
pub const MODEL_PREFIX: &str = "model:";

/// Where a content entry's picture is kept with the tarot pictures.
pub fn picture_key(kind: &str, id: &str, entry: Option<usize>) -> String {
    format!("pic:{kind}:{id}:{}", entry.map(|n| n.to_string()).unwrap_or_default())
}

#[derive(Debug, Clone)]
pub enum Cmd {
    /// Point at a server (base URL like `http://192.168.1.10:8420`) and fetch info + character list.
    Connect { url: String, code: String, device_id: String, name: String },
    /// Ask to play this character (only works when the DM allows picking).
    Claim(String),
    /// Upload a character the player built; it becomes this device's character.
    /// Upload a built character. `add` keeps the player's other characters
    /// (`replace` names the one to update); without it the server replaces
    /// the character this device made, as older apps did.
    Create { character: Box<Character>, gear: Vec<usize>, weapons: Vec<String>, add: bool, replace: Option<String> },
    /// Ask the server to roll this player's ability scores.
    RollAbilities,
    /// Stop following a character (the DM took it away).
    Leave,
    Scan,
    LoadList,
    LoadCharacter(String),
    Patch { id: String, patch: PlayerPatch },
    /// Walk our own token to a square.
    MapMove { x: i32, y: i32, token: String },
    /// Ask what a spell or an item's power would call.
    Calls { key: String, slot: u32, targets: Vec<String> },
    /// Something a creature we called does.
    Companion(Box<dnd_core::companions::CompanionReq>),
    /// Open or close the door nearest this point.
    MapDoor { x: f32, y: f32 },
    /// Send the photo of our character (a PNG) to the DM, or with `None`
    /// take it away there.
    Portrait { id: String, png: Option<Vec<u8>> },
    /// Roll where the whole table sees it.
    Roll { formula: String, label: String, mode: RollMode, key: String },
    /// Attack a combatant with attack number `attack` of our sheet.
    Attack { attack: usize, target: String, mode: RollMode, opts: dnd_core::play::AttackOpts },
    Cast { spell: String, slot: u32, targets: Vec<String>, mode: RollMode, aim: Option<dnd_core::spellfx::Aim>, item: String, opts: dnd_core::class_options::CastOpts },
    /// end_turn, short_rest, long_rest, hit_die (arg "d8"), death_save
    Do { action: String, arg: String },
    /// A roll, attack, spell, hit die or death save with dice the player
    /// rolled themself, in order; a die still to roll comes back as
    /// [`Evt::DieAsk`].
    Own { cmd: Box<Cmd>, dice: Vec<u32> },
    /// Set the spells our character knows.
    ChooseSpells(Vec<String>),
    /// Take a level the DM gave, with these picks.
    LevelUp(Box<dnd_core::levelup::LevelPick>),
    /// Make the roll the DM asked for.
    Asked(u64, Option<dnd_core::play::RollMode>),
    /// The same with Bardic Inspiration added, or after a failed roll the
    /// feature to use on it ("" lets it stand).
    AskMore { id: u64, mode: Option<dnd_core::play::RollMode>, inspire: bool, chance: Option<String> },
    /// Use a limited feature (see `dnd_core::features`).
    Use { feature: String, target: String, amount: u32, choice: String },
    /// Write the DM.
    Message(String),
    /// What the DM and the game sent us has been seen.
    MessagesRead,
    /// Whisper; the Stealth roll for it then comes as a roll asked for.
    Whisper { to: dnd_core::messages::WhisperTo, text: String },
    /// Take back a whisper not rolled for yet (by its roll's id).
    TakeBack(u64),
    /// Fetch the picture of something the DM shared with us.
    GivenPicture { id: String, seq: u64 },
    /// Our answer to what the DM sent us alone: read, accept or refuse.
    Letter { id: u64, answer: String },
    /// Fetch the picture of a tarot card drawn for our character.
    TarotPicture(String),
    /// Fetch a Thread of Fate's symbol.
    FateSymbol(String),
    /// Fetch the picture of a token on the map, by its key.
    TokenPicture(String),
    /// A painted model's facing pictures, by key (`TokenView::model`).
    ModelPictures(String),
    /// Fetch a content entry's picture (`entry`: an extra's entry's). It
    /// arrives as a tarot picture under [`picture_key`].
    EntryPicture { kind: String, id: String, entry: Option<usize> },
    /// Fetch the picture the DM is showing (the one numbered so).
    ShownPicture(u64),
    /// Fetch the picture of the map the party is on (by its name).
    MapPicture(String),
    Refresh,
    Shutdown,
}

#[derive(Debug)]
pub enum Evt {
    Connected(Info),
    /// Who the server says we are and which character we play. `fresh` is
    /// true right after a connect (as opposed to a background refresh).
    Seat { seat: Seat, fresh: bool },
    ClaimFailed(String),
    /// The DM has our photo now, or no longer has it (`mark` of it, or "").
    PortraitSent { id: String, mark: String },
    PortraitFailed(String),
    /// What characters can be built from on this server.
    Builder(Box<BuilderOptions>),
    /// The upload worked; this is our new seat.
    Created(Seat),
    CreateFailed(String),
    Disconnected(String),
    Characters(Vec<CharListed>),
    Character { character: Character, sheet: Sheet },
    Encounter(PlayerEncounter),
    /// The map as our character sees it.
    Map(Box<dnd_core::view::MapView>),
    /// We walked this many feet.
    Walked(u32),
    /// The server said no to a move or a door, and why.
    MapRefused(String),
    Patched(Character),
    /// How a roll, attack, spell or rest came out (or why it was refused).
    Action(Result<ActionResult, String>),
    /// The player rolls their own dice and this one is still to roll: nothing
    /// was done yet. Send `cmd` again with its number after `dice`.
    DieAsk { cmd: Cmd, dice: Vec<u32>, ask: dnd_core::rng::Ask },
    /// What happened at the table lately.
    Table(Vec<dnd_core::TableEntry>),
    /// Our character after its spells were chosen.
    SpellsChosen(Character),
    /// A tarot card's picture (empty when the server has none for us). A
    /// Thread of Fate's symbol comes as one too, its id after [`FATE_PREFIX`].
    TarotPicture { id: String, bytes: Vec<u8> },
    /// What the DM is showing the table, if anything.
    Shown(Option<ShownInfo>),
    /// What the DM sent us alone and we haven't answered.
    Letters(Vec<dnd_core::scenes::LetterView>),
    /// Rolls the DM asks of us.
    Asks(Vec<dnd_core::asks::AskView>),
    /// Opportunity attacks, cover, the reaction (an older DM app: none).
    Tactics(dnd_core::tactics::Tactics),
    /// What a spell or power calls (None: nothing).
    Calls { key: String, view: Option<dnd_core::calling::CallView> },
    /// The creatures our character called.
    Companions(Vec<dnd_core::companions::CompanionView>),
    /// Our conversation with the DM.
    Messages(dnd_core::messages::MessagesView),
    /// What the DM shared with our character, and the calendar.
    Journal { id: String, info: Box<dnd_core::journal::JournalInfo> },
    /// The answer to a letter didn't go through, and why.
    LetterFailed(String),
    /// The picture the DM is showing (empty when it can't be had).
    ShownPicture { seq: u64, bytes: Vec<u8> },
    /// The map's picture (empty when it can't be had).
    MapPicture { name: String, bytes: Vec<u8> },
    ScanResult(Vec<(String, String)>),
    Error(String),
    Busy(bool),
}

pub struct Client {
    pub tx: Sender<Cmd>,
    pub rx: Receiver<Evt>,
}

struct Worker {
    base: String,
    code: String,
    device_id: String,
    name: String,
    current: Option<String>,
    agent: ureq::Agent,
    evt: Sender<Evt>,
    ctx: egui::Context,
    ws_alive: Arc<Mutex<bool>>,
}

impl Worker {
    fn get<T: serde::de::DeserializeOwned>(&self, path: &str) -> anyhow::Result<T> {
        let url = format!("{}{}", self.base, path);
        let mut req = self.agent.get(&url);
        if !self.code.is_empty() {
            req = req.set("X-Join-Code", &self.code);
        }
        if !self.device_id.is_empty() {
            req = req.set("X-Device-Id", &self.device_id);
        }
        let resp = req.call().map_err(|e| anyhow::anyhow!("{}", short_err(e)))?;
        Ok(resp.into_json::<T>()?)
    }

    fn get_bytes(&self, path: &str) -> anyhow::Result<Vec<u8>> {
        let url = format!("{}{}", self.base, path);
        let mut req = self.agent.get(&url);
        if !self.code.is_empty() {
            req = req.set("X-Join-Code", &self.code);
        }
        if !self.device_id.is_empty() {
            req = req.set("X-Device-Id", &self.device_id);
        }
        let resp = req.call().map_err(|e| anyhow::anyhow!("{}", short_err(e)))?;
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut resp.into_reader(), &mut bytes)?;
        Ok(bytes)
    }

    fn patch<T: serde::de::DeserializeOwned>(&self, path: &str, body: &impl serde::Serialize) -> anyhow::Result<T> {
        let url = format!("{}{}", self.base, path);
        let mut req = self.agent.request("PATCH", &url).set("Content-Type", "application/json");
        if !self.code.is_empty() {
            req = req.set("X-Join-Code", &self.code);
        }
        if !self.device_id.is_empty() {
            req = req.set("X-Device-Id", &self.device_id);
        }
        let resp = req.send_string(&serde_json::to_string(body)?).map_err(|e| anyhow::anyhow!("{}", short_err(e)))?;
        Ok(resp.into_json::<T>()?)
    }

    fn post<T: serde::de::DeserializeOwned>(&self, path: &str, body: &impl serde::Serialize) -> anyhow::Result<T> {
        let url = format!("{}{}", self.base, path);
        let mut req = self.agent.post(&url).set("Content-Type", "application/json");
        if !self.code.is_empty() {
            req = req.set("X-Join-Code", &self.code);
        }
        let resp = req.send_string(&serde_json::to_string(body)?).map_err(|e| anyhow::anyhow!("{}", short_err(e)))?;
        Ok(resp.into_json::<T>()?)
    }

    /// Our character's photo to the DM (or, with `None`, gone from there).
    fn portrait(&self, id: &str, png: Option<&[u8]>) -> anyhow::Result<Seat> {
        let url = format!("{}/api/player/characters/{id}/picture", self.base);
        let mut req = self.agent.request(if png.is_some() { "PUT" } else { "DELETE" }, &url).set("X-Device-Id", &self.device_id);
        if !self.code.is_empty() {
            req = req.set("X-Join-Code", &self.code);
        }
        let resp = match png {
            Some(b) => req.set("Content-Type", "image/png").send_bytes(b),
            None => req.call(),
        };
        Ok(resp.map_err(|e| anyhow::anyhow!("{}", short_err(e)))?.into_json()?)
    }

    /// Tell the server who we are; the answer is our seat at the table.
    fn register(&self) -> anyhow::Result<Seat> {
        self.post("/api/player/register", &RegisterReq { device_id: self.device_id.clone(), name: self.name.clone() })
    }

    fn send(&self, e: Evt) {
        let _ = self.evt.send(e);
        self.ctx.request_repaint();
    }

    fn load_character(&mut self, id: &str) {
        self.current = Some(id.to_string());
        match (self.get::<Character>(&format!("/api/player/characters/{id}")), self.get::<Sheet>(&format!("/api/player/characters/{id}/sheet"))) {
            (Ok(character), Ok(sheet)) => self.send(Evt::Character { character, sheet }),
            (Err(e), _) | (_, Err(e)) => self.send(Evt::Error(format!("load character: {e}"))),
        }
        match self.get::<PlayerEncounter>("/api/player/encounter") {
            Ok(enc) => self.send(Evt::Encounter(enc)),
            Err(e) => self.send(Evt::Error(format!("encounter: {e}"))),
        }
        self.load_map();
        if let Ok(t) = self.get::<Vec<dnd_core::TableEntry>>("/api/player/table") {
            self.send(Evt::Table(t));
        }
        self.load_shown();
        self.load_companions();
        self.load_letters();
        // an older DM app has neither
        self.send(Evt::Asks(self.get("/api/player/asks").unwrap_or_default()));
        self.send(Evt::Tactics(self.get("/api/player/tactics").unwrap_or_default()));
        if let Ok(m) = self.get("/api/player/messages") {
            self.send(Evt::Messages(m));
        }
        if let Ok(j) = self.get::<dnd_core::journal::JournalInfo>("/api/player/journal") {
            self.send(Evt::Journal { id: id.to_string(), info: Box::new(j) });
        }
    }

    fn load_companions(&self) {
        self.send(Evt::Companions(self.get("/api/player/companions").unwrap_or_default()));
    }

    /// What the DM sent us alone (an older DM app has no such thing).
    fn load_letters(&self) {
        self.send(Evt::Letters(self.get("/api/player/letters").unwrap_or_default()));
    }

    /// What picture the DM is showing the table, if any.
    fn load_shown(&self) {
        if let Ok(s) = self.get::<Option<ShownInfo>>("/api/player/shown") {
            self.send(Evt::Shown(s));
        }
    }

    /// Something our character does; afterwards fetch what it changed.
    fn action(&mut self, path: &str, body: &impl serde::Serialize) {
        let r = self.post::<ActionResult>(path, body).map_err(|e| format!("{e}"));
        self.send(Evt::Action(r));
        // a miss for Stroke of Luck, a reaction spent
        self.send(Evt::Tactics(self.get("/api/player/tactics").unwrap_or_default()));
        if let Some(id) = self.current.clone() {
            self.load_character(&id);
        }
    }

    fn message(&mut self, req: dnd_core::messages::MessageReq) {
        match self.post("/api/player/messages", &req) {
            Ok(m) => self.send(Evt::Messages(m)),
            Err(e) => self.send(Evt::Action(Err(format!("{e}")))),
        }
    }

    /// A whisper, or taking one back: then the roll for it is asked, or gone.
    fn whisper(&mut self, req: dnd_core::messages::WhisperReq) {
        if let Err(e) = self.post::<u64>("/api/player/whisper", &req) {
            self.send(Evt::Action(Err(format!("{e}"))));
        }
        self.send(Evt::Asks(self.get("/api/player/asks").unwrap_or_default()));
    }

    /// [`Self::action`] with the player's own dice: a die still to roll
    /// comes back as a question, not as an error.
    fn own_action(&mut self, path: &str, body: &serde_json::Value, cmd: Cmd, dice: Vec<u32>) {
        let url = format!("{}{}", self.base, path);
        let mut req = self.agent.post(&url).set("Content-Type", "application/json");
        if !self.code.is_empty() {
            req = req.set("X-Join-Code", &self.code);
        }
        match req.send_string(&body.to_string()) {
            Err(ureq::Error::Status(428, resp)) => match resp.into_json::<dnd_core::api::DiceAsk>() {
                Ok(a) => self.send(Evt::DieAsk { cmd, dice, ask: a.ask }),
                Err(e) => self.send(Evt::Action(Err(format!("{e}")))),
            },
            Err(e) => self.send(Evt::Action(Err(short_err(e)))),
            Ok(resp) => {
                let r = resp.into_json::<ActionResult>().map_err(|e| format!("{e}"));
                self.send(Evt::Action(r));
                if let Some(id) = self.current.clone() {
                    self.load_character(&id);
                }
            }
        }
    }

    fn load_map(&self) {
        if let Ok(m) = self.get::<dnd_core::view::MapView>(&format!("/api/player/map?device={}", self.device_id)) {
            self.send(Evt::Map(Box::new(m)));
        }
    }

    fn map_action(&self, path: &str, body: &impl serde::Serialize) {
        match self.post::<MapMoved>(path, body) {
            Ok(m) => {
                self.send(Evt::Map(Box::new(m.map)));
                if m.feet > 0 {
                    self.send(Evt::Walked(m.feet));
                }
            }
            Err(e) => {
                self.send(Evt::MapRefused(format!("{e}")));
                self.load_map();
            }
        }
    }

    /// Stop listening to the server we were connected to.
    fn stop_ws(&self) {
        *self.ws_alive.lock().unwrap() = false;
    }

    fn start_ws(&mut self, cmd_tx: Sender<Cmd>) {
        self.stop_ws();
        let alive = Arc::new(Mutex::new(true));
        let ws_url = format!("{}/ws?device={}", self.base.replacen("http://", "ws://", 1), self.device_id);
        let evt = self.evt.clone();
        let ctx = self.ctx.clone();
        let flag = alive.clone();
        std::thread::Builder::new()
            .name("dnd-player-ws".into())
            .spawn(move || {
                let (mut socket, _) = match tungstenite::connect(&ws_url) {
                    Ok(s) => s,
                    Err(e) => {
                        let _ = evt.send(Evt::Error(format!("live updates unavailable ({e}); polling instead")));
                        ctx.request_repaint();
                        return;
                    }
                };
                if let tungstenite::stream::MaybeTlsStream::Plain(s) = socket.get_mut() {
                    let _ = s.set_read_timeout(Some(Duration::from_millis(1000)));
                }
                let mut last_rev: Option<u64> = None;
                loop {
                    if !*flag.lock().unwrap() {
                        let _ = socket.close(None);
                        break;
                    }
                    match socket.read() {
                        Ok(tungstenite::Message::Text(t)) => {
                            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) {
                                if let Some(rev) = v.get("revision").and_then(|r| r.as_u64()) {
                                    if last_rev != Some(rev) {
                                        last_rev = Some(rev);
                                        let _ = cmd_tx.send(Cmd::Refresh);
                                    }
                                }
                            }
                        }
                        Ok(tungstenite::Message::Close(_)) => break,
                        Ok(_) => {}
                        Err(tungstenite::Error::Io(e)) if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::TimedOut => {}
                        Err(_) => break,
                    }
                }
            })
            .ok();
        // a later connect stops this thread
        self.ws_alive = alive;
    }
}

fn short_err(e: ureq::Error) -> String {
    match e {
        ureq::Error::Status(code, resp) => {
            let body = resp.into_string().unwrap_or_default();
            let msg = serde_json::from_str::<ErrorBody>(&body).map(|b| b.error).unwrap_or(body);
            format!("HTTP {code}: {msg}")
        }
        ureq::Error::Transport(t) => t.message().map(|m| m.to_string()).unwrap_or_else(|| t.kind().to_string()),
    }
}

impl Client {
    pub fn spawn(ctx: egui::Context) -> Self {
        let (cmd_tx, cmd_rx) = channel::<Cmd>();
        let (evt_tx, evt_rx) = channel::<Evt>();
        let ws_cmd_tx = cmd_tx.clone();
        std::thread::Builder::new()
            .name("dnd-player-net".into())
            .spawn(move || {
                let mut w = Worker {
                    base: String::new(),
                    code: String::new(),
                    device_id: String::new(),
                    name: String::new(),
                    current: None,
                    agent: ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(4)).timeout(Duration::from_secs(12)).build(),
                    evt: evt_tx,
                    ctx,
                    ws_alive: Arc::new(Mutex::new(false)),
                };
                while let Ok(cmd) = cmd_rx.recv() {
                    match cmd {
                        Cmd::Shutdown => {
                            w.stop_ws();
                            break;
                        }
                        Cmd::Connect { url, code, device_id, name } => {
                            w.send(Evt::Busy(true));
                            let base = normalize_url(&url);
                            if base != w.base {
                                w.current = None;
                            }
                            w.base = base;
                            w.code = code;
                            w.device_id = device_id;
                            w.name = name;
                            w.stop_ws();
                            match w.get::<Info>("/api/info") {
                                Ok(info) => {
                                    w.send(Evt::Connected(info));
                                    match w.register() {
                                        Ok(seat) => w.send(Evt::Seat { seat, fresh: true }),
                                        Err(e) => w.send(Evt::Error(format!("register: {e}"))),
                                    }
                                    match w.get::<Vec<CharListed>>("/api/characters") {
                                        Ok(list) => w.send(Evt::Characters(list)),
                                        Err(e) => w.send(Evt::Error(format!("characters: {e}"))),
                                    }
                                    if let Ok(o) = w.get::<BuilderOptions>("/api/player/builder") {
                                        w.send(Evt::Builder(Box::new(o)));
                                    }
                                    w.start_ws(ws_cmd_tx.clone());
                                }
                                Err(e) => w.send(Evt::Disconnected(format!("{e}"))),
                            }
                            w.send(Evt::Busy(false));
                        }
                        Cmd::Scan => {
                            w.send(Evt::Busy(true));
                            let found = scan_lan();
                            w.send(Evt::ScanResult(found));
                            w.send(Evt::Busy(false));
                        }
                        Cmd::LoadList => match w.get::<Vec<CharListed>>("/api/characters") {
                            Ok(list) => w.send(Evt::Characters(list)),
                            Err(e) => w.send(Evt::Error(format!("characters: {e}"))),
                        },
                        Cmd::LoadCharacter(id) => {
                            w.send(Evt::Busy(true));
                            w.load_character(&id);
                            w.send(Evt::Busy(false));
                        }
                        Cmd::Patch { id, patch } => match w.patch::<Character>(&format!("/api/player/characters/{id}"), &patch) {
                            Ok(c) => w.send(Evt::Patched(c)),
                            Err(e) => w.send(Evt::Error(format!("save: {e}"))),
                        },
                        Cmd::Claim(id) => {
                            let req = ClaimReq { device_id: w.device_id.clone(), character: id };
                            match w.post::<Seat>("/api/player/claim", &req) {
                                Ok(seat) => w.send(Evt::Seat { seat, fresh: true }),
                                Err(e) => w.send(Evt::ClaimFailed(format!("{e}"))),
                            }
                        }
                        Cmd::Portrait { id, png } => match w.portrait(&id, png.as_deref()) {
                            Ok(seat) => {
                                w.send(Evt::PortraitSent { id, mark: png.map(|b| dnd_core::portraits::mark(&b)).unwrap_or_default() });
                                w.send(Evt::Seat { seat, fresh: false });
                            }
                            Err(e) => w.send(Evt::PortraitFailed(format!("{e}"))),
                        },
                        Cmd::RollAbilities => {
                            let req = RollAbilitiesReq { device_id: w.device_id.clone() };
                            match w.post::<Seat>("/api/player/abilities/roll", &req) {
                                Ok(seat) => w.send(Evt::Seat { seat, fresh: false }),
                                Err(e) => w.send(Evt::Error(format!("roll: {e}"))),
                            }
                        }
                        Cmd::Create { character, gear, weapons, add, replace } => {
                            w.send(Evt::Busy(true));
                            let req = CreateReq { device_id: w.device_id.clone(), character: *character, gear, weapons, add, replace };
                            match w.post::<Seat>("/api/player/characters", &req) {
                                Ok(seat) => w.send(Evt::Created(seat)),
                                Err(e) => w.send(Evt::CreateFailed(format!("{e}"))),
                            }
                            w.send(Evt::Busy(false));
                        }
                        Cmd::MapMove { x, y, token } => {
                            w.map_action("/api/player/map/move", &MapMoveReq { device_id: w.device_id.clone(), x, y, token });
                            w.load_companions();
                        }
                        Cmd::Calls { key, slot, targets } => {
                            // an older DM app knows nothing of it: cast as it is
                            let escaped: String = key.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect();
                            let view = w.get::<Option<dnd_core::calling::CallView>>(&format!("/api/player/calls?slot={slot}&key={escaped}&targets={}", targets.join(","))).ok().flatten();
                            w.send(Evt::Calls { key, view });
                        }
                        Cmd::Companion(mut r) => {
                            r.device_id = w.device_id.clone();
                            w.action("/api/player/companions", &r);
                        }
                        Cmd::MapDoor { x, y } => w.map_action("/api/player/map/door", &MapDoorReq { device_id: w.device_id.clone(), x, y }),
                        Cmd::Roll { formula, label, mode, key } => w.action("/api/player/roll", &TableRollReq { device_id: w.device_id.clone(), formula, key, label, mode, dice: None }),
                        Cmd::Attack { attack, target, mode, opts } => w.action("/api/player/attack", &AttackReq { device_id: w.device_id.clone(), attack, target, mode, dice: None, opts }),
                        Cmd::Cast { spell, slot, targets, mode, aim, item, opts } => w.action("/api/player/cast", &CastReq { device_id: w.device_id.clone(), spell, slot, targets, mode, aim, item, opts, dice: None }),
                        Cmd::Do { action, arg } => w.action("/api/player/do", &DoReq { device_id: w.device_id.clone(), action, arg, dice: None }),
                        Cmd::Asked(id, mode) => w.action("/api/player/asks", &dnd_core::asks::AskReq { device_id: w.device_id.clone(), id, dice: None, mode , ..Default::default() }),
                        Cmd::AskMore { id, mode, inspire, chance } => w.action("/api/player/asks", &dnd_core::asks::AskReq { device_id: w.device_id.clone(), id, dice: None, mode, inspire, chance }),
                        Cmd::Use { feature, target, amount, choice } => w.action("/api/player/use", &dnd_core::api::UseReq { device_id: w.device_id.clone(), feature, target, amount, choice, dice: None }),
                        Cmd::Message(text) => w.message(dnd_core::messages::MessageReq { device_id: w.device_id.clone(), text, read: false }),
                        Cmd::MessagesRead => w.message(dnd_core::messages::MessageReq { device_id: w.device_id.clone(), text: String::new(), read: true }),
                        Cmd::Whisper { to, text } => w.whisper(dnd_core::messages::WhisperReq { device_id: w.device_id.clone(), to, text, cancel: None }),
                        Cmd::TakeBack(ask) => w.whisper(dnd_core::messages::WhisperReq { device_id: w.device_id.clone(), cancel: Some(ask), ..Default::default() }),
                        Cmd::GivenPicture { id, seq } => {
                            let bytes = w.get_bytes(&format!("/api/player/given/{id}/picture")).unwrap_or_default();
                            // kept with the tarot pictures, as entries' are
                            w.send(Evt::TarotPicture { id: format!("given:{id}:{seq}"), bytes });
                        }
                        Cmd::Own { cmd, dice } => {
                            let (id, d) = (w.device_id.clone(), Some(dice.clone()));
                            fn to<T: serde::Serialize>(v: &T) -> serde_json::Value { serde_json::to_value(v).unwrap_or_default() }
                            let sent = match (*cmd).clone() {
                                Cmd::Roll { formula, label, mode, key } => Some(("/api/player/roll", to(&TableRollReq { device_id: id, formula, key, label, mode, dice: d }))),
                                Cmd::Attack { attack, target, mode, opts } => Some(("/api/player/attack", to(&AttackReq { device_id: id, attack, target, mode, dice: d, opts }))),
                                Cmd::Cast { spell, slot, targets, mode, aim, item, opts } => Some(("/api/player/cast", to(&CastReq { device_id: id, spell, slot, targets, mode, aim, item, opts, dice: d }))),
                                Cmd::Do { action, arg } => Some(("/api/player/do", to(&DoReq { device_id: id, action, arg, dice: d }))),
                                Cmd::Asked(ask, mode) => Some(("/api/player/asks", to(&dnd_core::asks::AskReq { device_id: id, id: ask, dice: d, mode , ..Default::default() }))),
                                Cmd::AskMore { id: ask, mode, inspire, chance } => Some(("/api/player/asks", to(&dnd_core::asks::AskReq { device_id: id, id: ask, dice: d, mode, inspire, chance }))),
                                Cmd::Use { feature, target, amount, choice } => Some(("/api/player/use", to(&dnd_core::api::UseReq { device_id: id, feature, target, amount, choice, dice: d }))),
                                Cmd::Companion(mut r) => {
                                    (r.device_id, r.dice) = (id, d);
                                    Some(("/api/player/companions", to(&*r)))
                                }
                                _ => None,
                            };
                            if let Some((path, body)) = sent {
                                w.own_action(path, &body, *cmd, dice);
                            }
                        }
                        Cmd::LevelUp(pick) => w.action("/api/player/level_up", &dnd_core::levelup::LevelUpReq { device_id: w.device_id.clone(), pick: *pick }),
                        Cmd::Letter { id, answer } => {
                            match w.post("/api/player/letters", &dnd_core::scenes::LetterReq { device_id: w.device_id.clone(), id, answer }) {
                                Ok(l) => w.send(Evt::Letters(l)),
                                Err(e) => w.send(Evt::LetterFailed(format!("{e}"))),
                            }
                            if let Some(id) = w.current.clone() {
                                w.load_character(&id);
                            }
                        }
                        Cmd::ChooseSpells(known) => match w.post::<Character>("/api/player/spells", &SpellsReq { device_id: w.device_id.clone(), known }) {
                            Ok(c) => {
                                w.send(Evt::SpellsChosen(c));
                                if let Some(id) = w.current.clone() {
                                    w.load_character(&id);
                                }
                            }
                            Err(e) => w.send(Evt::Action(Err(format!("{e}")))),
                        },
                        Cmd::ShownPicture(seq) => {
                            let bytes = w.get_bytes("/api/player/shown/picture").unwrap_or_default();
                            w.send(Evt::ShownPicture { seq, bytes });
                        }
                        Cmd::MapPicture(name) => {
                            let bytes = w.get_bytes("/api/player/map/picture").unwrap_or_default();
                            w.send(Evt::MapPicture { name, bytes });
                        }
                        Cmd::TarotPicture(id) => {
                            let bytes = w.get_bytes(&format!("/api/player/tarot/{id}")).unwrap_or_default();
                            w.send(Evt::TarotPicture { id, bytes });
                        }
                        Cmd::EntryPicture { kind, id, entry } => {
                            let q = entry.map(|n| format!("?entry={n}")).unwrap_or_default();
                            let bytes = w.get_bytes(&format!("/api/player/picture/{kind}/{id}{q}")).unwrap_or_default();
                            w.send(Evt::TarotPicture { id: picture_key(&kind, &id, entry), bytes });
                        }
                        Cmd::FateSymbol(id) => {
                            let bytes = w.get_bytes(&format!("/api/player/fate/{id}")).unwrap_or_default();
                            // kept with the tarot pictures, apart by name
                            w.send(Evt::TarotPicture { id: format!("{FATE_PREFIX}{id}"), bytes });
                        }
                        Cmd::TokenPicture(id) => {
                            let bytes = w.get_bytes(&format!("/api/player/token/{id}")).unwrap_or_default();
                            w.send(Evt::TarotPicture { id: format!("{TOKEN_PREFIX}{id}"), bytes });
                        }
                        Cmd::ModelPictures(key) => {
                            let bytes = w.get_bytes(&format!("/api/player/model/{key}")).unwrap_or_default();
                            w.send(Evt::TarotPicture { id: format!("{MODEL_PREFIX}{key}"), bytes });
                        }
                        Cmd::Leave => w.current = None,
                        Cmd::Refresh => {
                            if !w.base.is_empty() && !w.device_id.is_empty() {
                                // heartbeat + "did the DM give me a (different) character?"
                                if let Ok(seat) = w.register() {
                                    w.send(Evt::Seat { seat, fresh: false });
                                }
                            }
                            if let Some(id) = w.current.clone() {
                                w.load_character(&id);
                            } else if !w.base.is_empty() {
                                if let Ok(list) = w.get::<Vec<CharListed>>("/api/characters") {
                                    w.send(Evt::Characters(list));
                                }
                                w.load_shown();
                            }
                        }
                    }
                }
            })
            .expect("spawn network thread");
        Self { tx: cmd_tx, rx: evt_rx }
    }
}

pub fn normalize_url(s: &str) -> String {
    let mut u = s.trim().trim_end_matches('/').to_string();
    if !u.starts_with("http://") && !u.starts_with("https://") {
        u = format!("http://{u}");
    }
    // add the default port if none given
    let after_scheme = u.splitn(2, "://").nth(1).unwrap_or("");
    if !after_scheme.contains(':') {
        u.push_str(":8420");
    }
    u
}

/// Our own LAN IPv4 (no packet is sent; the OS just picks the route).
pub fn local_ipv4() -> Option<Ipv4Addr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("10.254.254.254:1").ok()?;
    match s.local_addr().ok()?.ip() {
        IpAddr::V4(v4) if !v4.is_loopback() => Some(v4),
        _ => None,
    }
}

/// Probe every host on our /24 for a dnd-dm server on port 8420.
/// Returns (url, campaign name).
pub fn scan_lan() -> Vec<(String, String)> {
    let Some(me) = local_ipv4() else { return Vec::new() };
    let o = me.octets();
    let hosts: Vec<Ipv4Addr> = (1..=254u8).map(|h| Ipv4Addr::new(o[0], o[1], o[2], h)).collect();
    let hosts = Arc::new(Mutex::new(hosts));
    let found = Arc::new(Mutex::new(Vec::new()));
    let mut handles = Vec::new();
    for _ in 0..48 {
        let hosts = hosts.clone();
        let found = found.clone();
        handles.push(std::thread::spawn(move || loop {
            let ip = match hosts.lock().unwrap().pop() {
                Some(ip) => ip,
                None => break,
            };
            let addr = SocketAddr::new(IpAddr::V4(ip), 8420);
            if TcpStream::connect_timeout(&addr, Duration::from_millis(350)).is_ok() {
                let url = format!("http://{ip}:8420");
                let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(2)).build();
                if let Ok(resp) = agent.get(&format!("{url}/api/info")).call() {
                    if let Ok(info) = resp.into_json::<Info>() {
                        if info.app == "dnd-dm" {
                            found.lock().unwrap().push((url, info.campaign));
                        }
                    }
                }
            }
        }));
    }
    for h in handles {
        let _ = h.join();
    }
    let mut v = found.lock().unwrap().clone();
    v.sort();
    v
}
