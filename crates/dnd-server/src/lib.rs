//! LAN server for player apps (Android / Windows character sheets).
//!
//! Plain JSON over HTTP plus one WebSocket that announces "something changed,
//! revision N" so clients re-fetch. Reads are open on the LAN; writes need the
//! campaign's join code (header `X-Join-Code` or `?code=`), if one is set.
//! See `docs/API.md` for the route list.
//!
//! Only the apps and this server's own pages may call it: there are no CORS
//! headers, a request whose `Origin` is another site is refused, and so is
//! one addressed to a public domain name (DNS rebinding).

use axum::{
    body::Body,
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, Query, State,
    },
    http::{HeaderMap, Request, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use dnd_core::api::*;
use dnd_core::view::Viewer;
use dnd_core::{model::*, World};
use serde::Deserialize;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, RwLock};
use tokio::sync::oneshot;

pub type SharedWorld = Arc<RwLock<World>>;

#[derive(Clone)]
struct AppState {
    world: SharedWorld,
}

/// A running server. Dropping it (or calling `stop`) shuts it down.
pub struct ServerHandle {
    pub addr: SocketAddr,
    shutdown: Option<oneshot::Sender<()>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl ServerHandle {
    pub fn stop(mut self) {
        self.shutdown_inner();
    }
    fn shutdown_inner(&mut self) {
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for ServerHandle {
    fn drop(&mut self) {
        self.shutdown_inner();
    }
}

/// Start the server on `0.0.0.0:port` (reachable from the LAN) in a background thread.
pub fn start(world: SharedWorld, port: u16) -> anyhow::Result<ServerHandle> {
    start_on(world, "0.0.0.0", port)
}

/// Start the server on this machine only (`127.0.0.1`). Used by the tests,
/// so running them never raises a Windows Firewall prompt.
pub fn start_local(world: SharedWorld, port: u16) -> anyhow::Result<ServerHandle> {
    start_on(world, "127.0.0.1", port)
}

fn start_on(world: SharedWorld, host: &'static str, port: u16) -> anyhow::Result<ServerHandle> {
    let (tx, rx) = oneshot::channel::<()>();
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<anyhow::Result<SocketAddr>>();
    let thread = std::thread::Builder::new().name("dnd-server".into()).spawn(move || {
        let rt = match tokio::runtime::Runtime::new() {
            Ok(rt) => rt,
            Err(e) => {
                let _ = ready_tx.send(Err(e.into()));
                return;
            }
        };
        rt.block_on(async move {
            let listener = match tokio::net::TcpListener::bind((host, port)).await {
                Ok(l) => l,
                Err(e) => {
                    let _ = ready_tx.send(Err(anyhow::anyhow!("bind port {port}: {e}")));
                    return;
                }
            };
            let addr = listener.local_addr().unwrap();
            let _ = ready_tx.send(Ok(addr));
            let app = router(world);
            let _ = axum::serve(listener, app)
                .with_graceful_shutdown(async move {
                    let _ = rx.await;
                })
                .await;
        });
    })?;
    let addr = ready_rx.recv()??;
    Ok(ServerHandle { addr, shutdown: Some(tx), thread: Some(thread) })
}

/// IPv4 addresses of this machine, for showing "connect to 192.168.x.x".
pub fn local_ips() -> Vec<String> {
    let mut v = Vec::new();
    if let Ok(list) = local_ip_address::list_afinet_netifas() {
        for (name, ip) in list {
            if let std::net::IpAddr::V4(ip4) = ip {
                if ip4.is_loopback() || ip4.is_link_local() {
                    continue;
                }
                v.push(format!("{ip4} ({name})"));
            }
        }
    }
    if v.is_empty() {
        if let Ok(ip) = local_ip_address::local_ip() {
            v.push(ip.to_string());
        }
    }
    v
}

fn router(world: SharedWorld) -> Router {
    let state = AppState { world };
    Router::new()
        .route("/", get(index))
        .route("/api/info", get(info))
        .route("/api/rules", get(rules))
        .route("/api/content", get(content_counts))
        .route("/api/content/{kind}", get(content_list))
        .route("/api/content/{kind}/{id}", get(content_get))
        .route("/api/characters", get(characters).post(character_create))
        .route("/api/characters/{id}", get(character_get).put(character_put))
        .route("/api/characters/{id}/sheet", get(sheet_get))
        .route("/api/characters/{id}/sheet.html", get(sheet_html))
        .route("/api/encounter", get(encounter))
        .route("/api/roll", post(roll))
        // player-safe views: hidden content, hidden items and DM notes removed
        .route("/api/player/content/{kind}", get(player_content_list))
        .route("/api/player/content/{kind}/{id}", get(player_content_get))
        .route("/api/player/characters/{id}", get(player_character_get).patch(player_character_patch))
        .route("/api/player/characters/{id}/sheet", get(player_sheet_get))
        .route(
            "/api/player/characters/{id}/picture",
            axum::routing::put(player_portrait_put).delete(player_portrait_delete).layer(axum::extract::DefaultBodyLimit::max(dnd_core::portraits::MAX_BYTES)),
        )
        .route("/api/player/tarot/{id}", get(player_tarot_picture))
        .route("/api/player/fate/{id}", get(player_fate_symbol))
        .route("/api/player/picture/{kind}/{id}", get(player_entry_picture))
        .route("/api/player/shown", get(player_shown))
        .route("/api/player/shown/picture", get(player_shown_picture))
        .route("/api/player/map/picture", get(player_map_picture))
        .route("/api/player/token/{id}", get(player_token_picture))
        .route("/api/player/model/{key}", get(player_model_pictures))
        .route("/api/player/encounter", get(encounter))
        // who is at the table: apps register by name, the DM assigns characters
        .route("/api/player/register", post(player_register))
        .route("/api/player/claim", post(player_claim))
        .route("/api/player/builder", get(player_builder))
        .route("/api/player/map", get(player_map))
        .route("/api/player/map/move", post(player_map_move))
        .route("/api/player/map/door", post(player_map_door))
        .route("/api/player/abilities/roll", post(player_roll_abilities))
        .route("/api/player/table", get(player_table))
        .route("/api/player/spells", get(player_spell_list).post(player_spells_choose))
        .route("/api/player/roll", post(player_table_roll))
        .route("/api/player/attack", post(player_attack))
        .route("/api/player/cast", post(player_cast))
        .route("/api/player/do", post(player_do))
        .route("/api/player/level_up", post(player_level_up))
        .route("/api/player/letters", get(player_letters).post(player_letter_answer))
        .route("/api/player/asks", get(player_asks).post(player_ask_roll))
        .route("/api/player/tactics", get(player_tactics))
        .route("/api/player/calls", get(player_calls))
        .route("/api/player/companions", get(player_companions).post(player_companion_do))
        .route("/api/player/use", post(player_use))
        .route("/api/player/messages", get(player_messages).post(player_message))
        .route("/api/player/whisper", post(player_whisper))
        .route("/api/player/journal", get(player_journal))
        .route("/api/player/given/{id}/picture", get(player_given_picture))
        .route("/api/player/characters", post(player_character_create))
        .route("/api/dm/devices", get(dm_devices))
        .route("/api/dm/devices/{id}", axum::routing::put(dm_device_assign).delete(dm_device_forget))
        // DM remote control (needs dm_code)
        .route("/api/dm/characters/{id}/inventory", post(dm_inventory_add))
        .route("/api/dm/characters/{id}/inventory/{index}", axum::routing::delete(dm_inventory_remove).patch(dm_inventory_patch))
        .route("/ws", get(ws_upgrade))
        .layer(middleware::from_fn(local_only))
        .with_state(state)
}

/// Keep web pages out. The player apps are not browsers: they send no
/// `Origin` and address the server by its LAN address. A web page somewhere
/// else that tries to reach the server either sends its own `Origin`, or (DNS
/// rebinding) points a public domain name at the LAN address so it looks
/// same-origin; both are refused here.
async fn local_only(req: Request<Body>, next: Next) -> Response {
    let host = req.headers().get(axum::http::header::HOST).and_then(|v| v.to_str().ok()).map(str::to_string);
    if let Some(h) = &host {
        if !local_host(h) {
            return err(StatusCode::FORBIDDEN, "address the server by its LAN address or this machine's name");
        }
    }
    if let Some(origin) = req.headers().get(axum::http::header::ORIGIN) {
        // a page this server served may call it back; nothing else may
        let same = origin.to_str().ok().and_then(|o| o.strip_prefix("http://")).map(|o| Some(o.to_ascii_lowercase()) == host.as_ref().map(|h| h.to_ascii_lowercase())).unwrap_or(false);
        if !same {
            return err(StatusCode::FORBIDDEN, "requests from other web sites are not accepted");
        }
    }
    next.run(req).await
}

/// A `Host` header that names this machine on the LAN: an IP address,
/// `localhost`, a bare machine name, or a name under a local-only suffix.
fn local_host(host: &str) -> bool {
    let name = if let Some(rest) = host.strip_prefix('[') {
        // [v6]:port
        return rest.split(']').next().map(|ip| ip.parse::<std::net::Ipv6Addr>().is_ok()).unwrap_or(false);
    } else {
        host.rsplit_once(':').map(|(n, port)| if port.chars().all(|c| c.is_ascii_digit()) { n } else { host }).unwrap_or(host)
    };
    let name = name.trim_end_matches('.').to_ascii_lowercase();
    if name.parse::<std::net::Ipv4Addr>().is_ok() || name == "localhost" {
        return true;
    }
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.') {
        return false;
    }
    !name.contains('.') || [".local", ".lan", ".home.arpa", ".internal", ".localhost"].iter().any(|s| name.ends_with(s))
}

/// Text for HTML: names come from players and must not become markup.
fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

// ------------------------------------------------------------------ helpers

fn err(status: StatusCode, msg: impl Into<String>) -> Response {
    (status, Json(ErrorBody { error: msg.into() })).into_response()
}

fn authorized(world: &World, headers: &HeaderMap, q: &HashMap<String, String>) -> bool {
    let code = &world.campaign.settings.join_code;
    if code.is_empty() {
        return true;
    }
    let given = headers
        .get("x-join-code")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
        .or_else(|| q.get("code").cloned())
        .unwrap_or_default();
    given.trim() == code.trim()
}

fn dm_authorized(world: &World, headers: &HeaderMap, q: &HashMap<String, String>) -> bool {
    let code = world.campaign.settings.dm_code.trim();
    if code.is_empty() {
        return false;
    }
    let given = headers
        .get("x-dm-code")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
        .or_else(|| q.get("dm_code").cloned())
        .unwrap_or_default();
    given.trim() == code
}

fn parse_kind(s: &str) -> Option<Kind> {
    Kind::from_folder(s)
}

// ------------------------------------------------------------------ handlers

async fn index(State(st): State<AppState>) -> Html<String> {
    let w = st.world.read().unwrap();
    let chars: Vec<String> = w
        .campaign
        .characters
        .iter()
        .map(|c| format!("<li><a href=\"/api/characters/{0}/sheet.html\">{1}</a> (<a href=\"/api/characters/{0}/sheet\">json</a>)</li>", esc(&c.id), esc(&c.name)))
        .collect();
    Html(format!(
        "<!doctype html><html><head><meta charset=utf-8><meta name=viewport content=\"width=device-width,initial-scale=1\"><title>dnd-dm</title>\
         <style>body{{font-family:sans-serif;margin:24px;max-width:720px;background:#111;color:#eee}}a{{color:#ff8a00}}code{{background:#222;padding:2px 4px}}</style></head><body>\
         <h1 style=\"color:#ff8a00\">dnd-dm server</h1><p>Campaign: <b>{}</b> &middot; revision {} &middot; join code {}</p>\
         <h2>Characters</h2><ul>{}</ul>\
         <h2>API</h2><ul><li><a href=/api/info>/api/info</a></li><li><a href=/api/content>/api/content</a></li><li><a href=/api/characters>/api/characters</a></li><li><a href=/api/encounter>/api/encounter</a></li><li><a href=/api/rules>/api/rules</a></li></ul>\
         <p>WebSocket at <code>/ws</code> pushes <code>{{\"type\":\"revision\",\"revision\":N}}</code> whenever the DM changes something.</p>\
         </body></html>",
        esc(&w.campaign.name),
        w.revision,
        if w.campaign.settings.join_code.is_empty() { "not required".to_string() } else { "required".to_string() },
        chars.join("")
    ))
}

async fn info(State(st): State<AppState>) -> Json<Info> {
    let w = st.world.read().unwrap();
    Json(Info {
        app: "dnd-dm".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        campaign: w.campaign.name.clone(),
        revision: w.revision,
        join_code_required: !w.campaign.settings.join_code.is_empty(),
        characters: w.campaign.characters.len(),
        encounter_active: w.campaign.encounter.active,
        packs: w.library.packs.iter().filter(|p| !p.nested).map(|p| p.name.clone()).collect(),
        game_live: w.campaign.settings.game_live,
    })
}

async fn rules(State(st): State<AppState>) -> Json<Rules> {
    Json(st.world.read().unwrap().library.rules.clone())
}

async fn content_counts(State(st): State<AppState>) -> Json<HashMap<String, usize>> {
    let w = st.world.read().unwrap();
    Json(Kind::ALL.iter().map(|k| (k.folder().to_string(), w.library.count(*k))).collect())
}

async fn content_list(State(st): State<AppState>, Path(kind): Path<String>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>) -> Response {
    let Some(k) = parse_kind(&kind) else { return err(StatusCode::NOT_FOUND, "unknown kind") };
    let w = st.world.read().unwrap();
    let dm = dm_authorized(&w, &headers, &q);
    let list: Vec<Listed> = w
        .library
        .list(k)
        .into_iter()
        .filter(|(id, _)| dm || (w.library.get(k, id).map(|e| !e.hidden()).unwrap_or(false) && !w.library.kept_from_players(k, id, &w.campaign.settings) && !w.library.dm_only(k, id)))
        .map(|(id, name)| Listed { id, name })
        .collect();
    Json(list).into_response()
}

/// An entry as a player may read it: a creature without the DM's lore.
fn for_players(mut e: dnd_core::Entry) -> dnd_core::Entry {
    if let dnd_core::Entry::Creature(c) = &mut e {
        c.lore.clear();
        c.made_from.clear();
        c.templates.clear();
        c.lair = None;
        c.traits.retain(|f| f.added_by.is_empty());
        c.actions.retain(|f| f.added_by.is_empty());
    }
    e
}

async fn content_get(State(st): State<AppState>, Path((kind, id)): Path<(String, String)>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>) -> Response {
    let Some(k) = parse_kind(&kind) else { return err(StatusCode::NOT_FOUND, "unknown kind") };
    let w = st.world.read().unwrap();
    let dm = dm_authorized(&w, &headers, &q);
    match w.library.get(k, &id) {
        Some(e) if dm => Json(e).into_response(),
        Some(e) if !e.hidden() && !w.library.kept_from_players(k, &id, &w.campaign.settings) && !w.library.dm_only(k, &id) => Json(for_players(e)).into_response(),
        _ => err(StatusCode::NOT_FOUND, "no such entry"),
    }
}

async fn characters(State(st): State<AppState>) -> Json<Vec<CharListed>> {
    let w = st.world.read().unwrap();
    Json(
        w.campaign
            .characters
            .iter()
            .map(|c| {
                listed(c, &w.library)
            })
            .collect(),
    )
}

fn listed(c: &Character, lib: &dnd_core::Library) -> CharListed {
    let s = dnd_core::derive(c, lib);
    CharListed { id: c.id.clone(), name: c.name.clone(), player: c.player.clone(), level: s.level, class_line: s.class_line, locked: c.locked }
}

async fn character_get(State(st): State<AppState>, Path(id): Path<String>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>) -> Response {
    let w = st.world.read().unwrap();
    let dm = dm_authorized(&w, &headers, &q);
    match w.campaign.character(&id) {
        Some(c) => Json(if dm { c.clone() } else { seen_by(&w, &headers, c) }).into_response(),
        None => err(StatusCode::NOT_FOUND, "no such character"),
    }
}

async fn character_put(
    State(st): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
    Json(mut ch): Json<Character>,
) -> Response {
    let mut w = st.world.write().unwrap();
    if !dm_authorized(&w, &headers, &q) {
        return err(StatusCode::UNAUTHORIZED, "dm code required; players edit through /api/player/characters");
    }
    ch.id = id.clone();
    match w.campaign.character_mut(&id) {
        Some(slot) => *slot = ch,
        None => return err(StatusCode::NOT_FOUND, "no such character"),
    }
    w.campaign.log(format!("character '{id}' replaced via API"));
    w.touch();
    StatusCode::NO_CONTENT.into_response()
}

async fn character_create(
    State(st): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
    Json(mut ch): Json<Character>,
) -> Response {
    let mut w = st.world.write().unwrap();
    if !dm_authorized(&w, &headers, &q) {
        return err(StatusCode::UNAUTHORIZED, "dm code required; players upload through /api/player/characters");
    }
    // the id names the character's save file: never take it as sent
    ch.id = Character::slug(if ch.id.is_empty() { &ch.name } else { &ch.id });
    if ch.id.is_empty() {
        return err(StatusCode::BAD_REQUEST, "name required");
    }
    if w.character_anywhere(&ch.id).is_some() {
        return err(StatusCode::CONFLICT, "character id already exists");
    }
    let id = ch.id.clone();
    let name = ch.name.clone();
    if ch.hp.current <= 0 {
        // a fresh character starts at full health
        ch.hp.current = dnd_core::derive(&ch, &w.library).hp_max;
    }
    w.campaign.characters.push(ch);
    w.campaign.log(format!("character '{id}' created via the DM API"));
    w.touch();
    (StatusCode::CREATED, Json(Listed { id, name })).into_response()
}

async fn sheet_get(State(st): State<AppState>, Path(id): Path<String>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>) -> Response {
    let w = st.world.read().unwrap();
    let dm = dm_authorized(&w, &headers, &q);
    match if dm { w.sheet(&id) } else { w.player_sheet(&id) } {
        Some(s) => Json(s).into_response(),
        None => err(StatusCode::NOT_FOUND, "no such character"),
    }
}

async fn sheet_html(State(st): State<AppState>, Path(id): Path<String>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>) -> Response {
    let w = st.world.read().unwrap();
    let dm = dm_authorized(&w, &headers, &q);
    match if dm { w.sheet(&id) } else { w.player_sheet(&id) } {
        // the 5E sheet; personality and story only for the DM
        Some(s) => Html(if dm { dnd_core::classic_sheet::classic_sheet_html(&s, w.campaign.character(&id), None, &w.library) } else { dnd_core::classic_sheet::classic_sheet_html(&s, None, None, &w.library) }).into_response(),
        None => err(StatusCode::NOT_FOUND, "no such character"),
    }
}

async fn encounter(State(st): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>) -> Json<PlayerEncounter> {
    let w = st.world.read().unwrap();
    let dev = q.get("device").map(|s| s.as_str()).or_else(|| headers.get("x-device-id").and_then(|v| v.to_str().ok()));
    // what this player's character can't see (unticked, invisible, hidden) is left out
    let viewer = viewer_of(&w, dev);
    let e = &w.campaign.encounter;
    let show_hp = w.campaign.settings.show_monster_hp_to_players;
    // where things are comes from /api/player/map, which knows what each player can see
    let in_view: Vec<String> = w.map_view(&Viewer::Party).tokens.into_iter().map(|t| t.id).collect();
    let m = &w.campaign.map;
    let map = MapState { id: m.id.clone(), name: m.name.clone(), width: m.width, height: m.height, feet_per_square: m.feet_per_square, ..Default::default() };
    let combatants = e
        .combatants
        .iter()
        .enumerate()
        .filter(|(_, c)| !w.unseen_by(c, &viewer))
        // on a map, a creature out of the party's sight isn't listed
        .filter(|(_, c)| matches!(c.kind, CombatantKind::Pc { .. }) || c.with_party() || c.pos.is_none() || in_view.contains(&c.id))
        .map(|(i, c)| {
            let is_pc = matches!(c.kind, CombatantKind::Pc { .. });
            PlayerCombatant {
                id: c.id.clone(),
                name: c.name.clone(),
                is_pc,
                initiative: c.initiative,
                // what one of the party called is one of theirs
                hp: if c.with_party() || show_hp { Some(c.hp) } else { None },
                hp_max: if c.with_party() || show_hp { Some(c.hp_max) } else { None },
                ac: if is_pc { Some(c.ac) } else { None },
                size: c.size.clone(),
                pos: c.pos.filter(|_| in_view.contains(&c.id)),
                conditions: w.player_conditions(&c.conditions),
                is_current: e.active && i == e.turn,
            }
        })
        .collect();
    Json(PlayerEncounter { name: e.name.clone(), active: e.active, round: e.round, map, combatants })
}

async fn roll(State(st): State<AppState>, Json(req): Json<RollReq>) -> Response {
    if req.formula.len() > 200 {
        return err(StatusCode::BAD_REQUEST, "that roll is too long");
    }
    let mut w = st.world.write().unwrap();
    match w.roll(&req.formula) {
        Ok(r) => Json(RollResp { formula: req.formula, total: r.int(), rolls: r.rolls.iter().map(|d| d.to_string()).collect() }).into_response(),
        Err(e) => err(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

// ------------------------------------------------------------------ player views

async fn player_content_list(State(st): State<AppState>, Path(kind): Path<String>) -> Response {
    let Some(k) = parse_kind(&kind) else { return err(StatusCode::NOT_FOUND, "unknown kind") };
    let w = st.world.read().unwrap();
    let list: Vec<Listed> = w
        .library
        .list(k)
        .into_iter()
        .filter(|(id, _)| w.library.get(k, id).map(|e| !e.hidden()).unwrap_or(false) && !w.library.kept_from_players(k, id, &w.campaign.settings) && !w.library.dm_only(k, id))
        .map(|(id, name)| Listed { id, name })
        .collect();
    Json(list).into_response()
}

async fn player_content_get(State(st): State<AppState>, Path((kind, id)): Path<(String, String)>) -> Response {
    let Some(k) = parse_kind(&kind) else { return err(StatusCode::NOT_FOUND, "unknown kind") };
    let w = st.world.read().unwrap();
    match w.library.get(k, &id) {
        Some(e) if !e.hidden() && !w.library.kept_from_players(k, &id, &w.campaign.settings) && !w.library.dm_only(k, &id) => Json(for_players(e)).into_response(),
        _ => err(StatusCode::NOT_FOUND, "no such entry"),
    }
}

/// A character as this device may see it: what its player writes is for them
/// and the DM, not for the other players.
fn seen_by(w: &World, headers: &HeaderMap, c: &Character) -> Character {
    let mut view = w.player_character(c);
    let dev = headers.get("x-device-id").and_then(|v| v.to_str().ok()).unwrap_or_default();
    if !w.campaign.device_characters(dev).iter().any(|x| x.id == c.id) && !w.campaign.device_made(dev, &c.id) {
        view.notes.clear();
        view.journal = Default::default();
    }
    view
}

async fn player_character_get(State(st): State<AppState>, Path(id): Path<String>, headers: HeaderMap) -> Response {
    let w = st.world.read().unwrap();
    match w.campaign.character(&id) {
        Some(c) => Json(seen_by(&w, &headers, c)).into_response(),
        None => err(StatusCode::NOT_FOUND, "no such character"),
    }
}

async fn player_character_patch(
    State(st): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
    Json(patch): Json<PlayerPatch>,
) -> Response {
    let mut w = st.world.write().unwrap();
    if !authorized(&w, &headers, &q) {
        return err(StatusCode::UNAUTHORIZED, "join code required");
    }
    // a registered device may only edit its own character, unless the DM lets players pick
    let dev = headers.get("x-device-id").and_then(|v| v.to_str().ok()).map(|s| s.to_string());
    if let Some(d) = &dev {
        w.seen(d);
    }
    let own = dev.as_deref().and_then(|d| w.campaign.device_character(d)).map(|c| c.id == id).unwrap_or(false) || dev.as_deref().is_some_and(|d| w.campaign.device_made(d, &id));
    if !own && !w.campaign.settings.players_choose_character {
        return err(StatusCode::FORBIDDEN, "the DM has not assigned this character to your device");
    }
    let mut patch = patch;
    // a Thread of Fate another character follows can't be picked
    let taken: Vec<String> = w.campaign.characters.iter().filter(|c| c.id != id).filter_map(|c| c.fate.as_ref().map(|f| f.thread.clone())).collect();
    let fate = patch.fate.take();
    let Some(ch) = w.campaign.character_mut(&id) else { return err(StatusCode::NOT_FOUND, "no such character") };
    if let Some(f) = fate {
        f.apply(&mut ch.fate, |t| taken.iter().any(|x| x == t));
    }
    match w.player_patch(&id, patch) {
        Ok(view) => Json(view).into_response(),
        Err(e) => err(StatusCode::NOT_FOUND, e),
    }
}

/// May this device set the photo of character `id`? Only its own: the one it
/// plays, or one its player built.
fn own_portrait(w: &mut World, headers: &HeaderMap, q: &HashMap<String, String>, id: &str) -> Result<String, Response> {
    if !authorized(w, headers, q) {
        return Err(err(StatusCode::UNAUTHORIZED, "join code required"));
    }
    let dev = headers.get("x-device-id").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
    if w.campaign.character(id).is_none() {
        return Err(err(StatusCode::NOT_FOUND, "no such character"));
    }
    let own = w.campaign.device_character(&dev).is_some_and(|c| c.id == id) || w.campaign.device_made(&dev, id);
    if !own {
        return Err(err(StatusCode::FORBIDDEN, "that is not your character"));
    }
    w.seen(&dev);
    Ok(dev)
}

/// A player's photo of their character (the body is the PNG), for the DM.
async fn player_portrait_put(State(st): State<AppState>, Path(id): Path<String>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>, body: axum::body::Bytes) -> Response {
    let mut w = st.world.write().unwrap();
    let dev = match own_portrait(&mut w, &headers, &q, &id) {
        Ok(d) => d,
        Err(r) => return r,
    };
    match w.set_portrait(&id, &body) {
        Ok(()) => Json(seat_of(&w, &dev)).into_response(),
        Err(e) => err(StatusCode::BAD_REQUEST, e),
    }
}

/// A player took their character's photo away.
async fn player_portrait_delete(State(st): State<AppState>, Path(id): Path<String>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>) -> Response {
    let mut w = st.world.write().unwrap();
    let dev = match own_portrait(&mut w, &headers, &q, &id) {
        Ok(d) => d,
        Err(r) => return r,
    };
    w.clear_portrait(&id);
    Json(seat_of(&w, &dev)).into_response()
}

/// The picture the DM is showing the table, if any.
async fn player_shown(State(st): State<AppState>) -> Json<Option<ShownInfo>> {
    let w = st.world.read().unwrap();
    Json(w.shown.as_ref().map(|s| ShownInfo { seq: s.seq, title: s.title.clone() }))
}

async fn player_shown_picture(State(st): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>) -> Response {
    let path = {
        let w = st.world.read().unwrap();
        if !authorized(&w, &headers, &q) {
            return err(StatusCode::UNAUTHORIZED, "join code required");
        }
        match &w.shown {
            Some(s) => s.path.clone(),
            None => return err(StatusCode::NOT_FOUND, "the DM isn't showing a picture"),
        }
    };
    picture_response(&path)
}

/// The picture of the map the party is on.
async fn player_map_picture(State(st): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>) -> Response {
    let path = {
        let w = st.world.read().unwrap();
        if !authorized(&w, &headers, &q) {
            return err(StatusCode::UNAUTHORIZED, "join code required");
        }
        match w.map_picture(&w.campaign.map) {
            Some(p) => p,
            None => return err(StatusCode::NOT_FOUND, "this map has no picture"),
        }
    };
    picture_response(&path)
}

/// A token's picture: only one on a token the player can see on the map
/// right now, so a hidden creature, or one out of sight, gives nothing away.
async fn player_token_picture(State(st): State<AppState>, Path(id): Path<String>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>) -> Response {
    let path = {
        let w = st.world.read().unwrap();
        if !authorized(&w, &headers, &q) {
            return err(StatusCode::UNAUTHORIZED, "join code required");
        }
        let device = q.get("device").map(|s| s.as_str()).or_else(|| headers.get("x-device-id").and_then(|v| v.to_str().ok()));
        let view = w.map_view(&viewer_of(&w, device));
        if !view.tokens.iter().any(|t| t.picture == id) {
            return err(StatusCode::NOT_FOUND, "no such token on the map");
        }
        match w.library.tokens.get(&id) {
            Some(t) => t.path.clone(),
            None => return err(StatusCode::NOT_FOUND, "no such token"),
        }
    };
    picture_response(&path)
}

/// A painted model's facing pictures, for a token this player can see on the
/// map. Never the model itself.
async fn player_model_pictures(State(st): State<AppState>, Path(key): Path<String>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>) -> Response {
    let path = {
        let w = st.world.read().unwrap();
        if !authorized(&w, &headers, &q) {
            return err(StatusCode::UNAUTHORIZED, "join code required");
        }
        let device = q.get("device").map(|s| s.as_str()).or_else(|| headers.get("x-device-id").and_then(|v| v.to_str().ok()));
        let view = w.map_view(&viewer_of(&w, device));
        let Some(t) = view.tokens.iter().find(|t| !key.is_empty() && t.model == key) else { return err(StatusCode::NOT_FOUND, "no such model on the map") };
        match w.facings_of_token(&t.id) {
            Some(p) => p,
            None => return err(StatusCode::NOT_FOUND, "no pictures of that model"),
        }
    };
    picture_response(&path)
}

/// A picture file as a response, with its type.
fn picture_response(path: &std::path::Path) -> Response {
    let kind = match path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        _ => "image/jpeg",
    };
    match std::fs::read(path) {
        Ok(bytes) => ([(axum::http::header::CONTENT_TYPE, kind)], bytes).into_response(),
        Err(_) => err(StatusCode::NOT_FOUND, "that picture is missing"),
    }
}

/// The picture of a tarot card: only one drawn for a character in a Fated
/// Tarot Reading, so the deck itself stays the DM's.
async fn player_tarot_picture(State(st): State<AppState>, Path(id): Path<String>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>) -> Response {
    let path = {
        let w = st.world.read().unwrap();
        if !authorized(&w, &headers, &q) {
            return err(StatusCode::UNAUTHORIZED, "join code required");
        }
        if !w.campaign.characters.iter().any(|c| c.fated_tarot.contains(&id)) {
            return err(StatusCode::NOT_FOUND, "no such card");
        }
        match w.library.tarot.card(&id).and_then(|c| c.image_path.clone()) {
            Some(p) => p,
            None => return err(StatusCode::NOT_FOUND, "that card has no picture"),
        }
    };
    picture_response(&path)
}

/// The picture of a content entry players may read (`?entry=N`: an extra's
/// Nth entry's). Never a hidden entry's, nor a creature's; the player app
/// asks only for those of books the player turned on.
async fn player_entry_picture(State(st): State<AppState>, Path((kind, id)): Path<(String, String)>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>) -> Response {
    let path = {
        let w = st.world.read().unwrap();
        if !authorized(&w, &headers, &q) {
            return err(StatusCode::UNAUTHORIZED, "join code required");
        }
        let lib = &w.library;
        let found = dnd_core::Kind::from_folder(&kind).filter(|k| *k != dnd_core::Kind::Creature).and_then(|k| Some((lib.get(k, &id)?, lib.source_of(k, &id)?.clone())));
        let Some((entry, source)) = found.filter(|(e, _)| !e.hidden()) else { return err(StatusCode::NOT_FOUND, "no such entry") };
        let file = match (q.get("entry").and_then(|n| n.parse::<usize>().ok()), &entry) {
            (Some(n), dnd_core::Entry::Extra(x)) => x.entries.get(n).map(|e| e.picture.clone()).unwrap_or_default(),
            (Some(_), _) => String::new(),
            (None, e) => e.picture().to_string(),
        };
        // a file beside the entry's own, never one elsewhere
        if file.is_empty() || std::path::Path::new(&file).components().any(|c| !matches!(c, std::path::Component::Normal(_))) {
            return err(StatusCode::NOT_FOUND, "no picture");
        }
        match source.parent() {
            Some(dir) => dir.join(file),
            None => return err(StatusCode::NOT_FOUND, "no picture"),
        }
    };
    picture_response(&path)
}

/// A Thread of Fate's symbol. Any thread may be picked, so any symbol may be
/// seen; the player app only asks for those of books the player turned on.
async fn player_fate_symbol(State(st): State<AppState>, Path(id): Path<String>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>) -> Response {
    let path = {
        let w = st.world.read().unwrap();
        if !authorized(&w, &headers, &q) {
            return err(StatusCode::UNAUTHORIZED, "join code required");
        }
        match w.library.fateweaving.thread(&id).and_then(|t| t.symbol_path.clone()) {
            Some(p) => p,
            None => return err(StatusCode::NOT_FOUND, "no such symbol"),
        }
    };
    picture_response(&path)
}

async fn player_sheet_get(State(st): State<AppState>, Path(id): Path<String>) -> Response {
    let w = st.world.read().unwrap();
    match w.player_sheet(&id) {
        Some(s) => Json(s).into_response(),
        None => err(StatusCode::NOT_FOUND, "no such character"),
    }
}

// ------------------------------------------------------------------ DM remote

#[derive(Deserialize)]
struct InventoryAdd {
    item: String,
    #[serde(default)]
    name: String,
    #[serde(default = "one")]
    qty: u32,
    #[serde(default)]
    hidden: bool,
    #[serde(default)]
    custom: bool,
    #[serde(default)]
    notes: String,
    #[serde(default)]
    dm_notes: String,
}

fn one() -> u32 {
    1
}

async fn dm_inventory_add(
    State(st): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
    Json(body): Json<InventoryAdd>,
) -> Response {
    let mut w = st.world.write().unwrap();
    if !dm_authorized(&w, &headers, &q) {
        return err(StatusCode::UNAUTHORIZED, "dm code required");
    }
    if !body.custom && !w.library.items.contains_key(&body.item) {
        return err(StatusCode::BAD_REQUEST, "unknown item id (set custom=true for free text)");
    }
    let item_name = body.item.clone();
    let Some(ch) = w.campaign.character_mut(&id) else { return err(StatusCode::NOT_FOUND, "no such character") };
    ch.inventory.push(InventoryItem {
        item: body.item,
        name: body.name,
        qty: body.qty.max(1),
        hidden: body.hidden,
        custom: body.custom,
        notes: body.notes,
        dm_notes: body.dm_notes,
        ..Default::default()
    });
    let index = ch.inventory.len() - 1;
    w.campaign.log(format!("DM gave {item_name} to '{id}'"));
    w.touch();
    (StatusCode::CREATED, Json(serde_json::json!({ "index": index }))).into_response()
}

async fn dm_inventory_remove(
    State(st): State<AppState>,
    Path((id, index)): Path<(String, usize)>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let mut w = st.world.write().unwrap();
    if !dm_authorized(&w, &headers, &q) {
        return err(StatusCode::UNAUTHORIZED, "dm code required");
    }
    let Some(ch) = w.campaign.character_mut(&id) else { return err(StatusCode::NOT_FOUND, "no such character") };
    if index >= ch.inventory.len() {
        return err(StatusCode::NOT_FOUND, "no such inventory slot");
    }
    let removed = ch.inventory.remove(index);
    w.campaign.log(format!("DM removed {} from '{id}'", removed.item));
    w.touch();
    StatusCode::NO_CONTENT.into_response()
}

#[derive(Deserialize)]
struct InventoryPatch {
    hidden: Option<bool>,
    qty: Option<u32>,
    equipped: Option<bool>,
    attuned: Option<bool>,
    notes: Option<String>,
    dm_notes: Option<String>,
    cursed: Option<bool>,
    curse_known: Option<bool>,
}

async fn dm_inventory_patch(
    State(st): State<AppState>,
    Path((id, index)): Path<(String, usize)>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
    Json(p): Json<InventoryPatch>,
) -> Response {
    let mut w = st.world.write().unwrap();
    if !dm_authorized(&w, &headers, &q) {
        return err(StatusCode::UNAUTHORIZED, "dm code required");
    }
    let Some(ch) = w.campaign.character_mut(&id) else { return err(StatusCode::NOT_FOUND, "no such character") };
    let Some(slot) = ch.inventory.get_mut(index) else { return err(StatusCode::NOT_FOUND, "no such inventory slot") };
    if let Some(v) = p.hidden {
        slot.hidden = v;
    }
    if let Some(v) = p.qty {
        slot.qty = v;
    }
    if let Some(v) = p.equipped {
        slot.equipped = v;
    }
    if let Some(v) = p.attuned {
        slot.attuned = v;
    }
    if let Some(v) = p.notes {
        slot.notes = v;
    }
    if let Some(v) = p.dm_notes {
        slot.dm_notes = v;
    }
    if let Some(v) = p.cursed {
        slot.cursed = v;
    }
    if let Some(v) = p.curse_known {
        slot.curse_known = v;
    }
    let item = slot.clone();
    w.touch();
    Json(item).into_response()
}

// ------------------------------------------------------------------ devices

fn seat_of(w: &World, device_id: &str) -> Seat {
    let name = w.campaign.device(device_id).map(|d| d.name.clone()).unwrap_or_default();
    let ch = w.campaign.device_character(device_id);
    let dev = w.campaign.device(device_id);
    let made = ch.map(|c| w.campaign.device_made(device_id, &c.id)).unwrap_or(false);
    let mine: Vec<CharListed> = w.campaign.device_characters(device_id).into_iter().map(|c| listed(c, &w.library)).collect();
    let made_ids: Vec<String> = mine.iter().filter(|c| w.campaign.device_made(device_id, &c.id)).map(|c| c.id.clone()).collect();
    Seat {
        device_id: device_id.to_string(),
        name,
        character: ch.map(|c| c.id.clone()),
        character_name: ch.map(|c| c.name.clone()).unwrap_or_default(),
        can_choose: w.campaign.settings.players_choose_character,
        can_create: !w.campaign.settings.game_live && (ch.is_none() || made),
        game_live: w.campaign.settings.game_live,
        made_character: made,
        rolled: dev.map(|d| d.rolled.clone()).unwrap_or_default(),
        start_level: w.campaign.settings.player_start_level.clamp(1, 20),
        allow_rule_breaks: w.campaign.settings.allow_rule_breaks || ch.map(|c| c.allow_rule_breaks).unwrap_or(false),
        hide_death_saves: w.campaign.settings.hide_death_saves,
        own_dice: w.campaign.settings.players_roll_own_dice,
        mine,
        made: made_ids,
        picture: w.portraits_dir.as_ref().map(|_| ch.map(|c| w.portrait_mark(c)).unwrap_or_default()),
    }
}

fn valid_device_id(id: &str) -> bool {
    (8..=64).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// A player app says "I am <name>". Called on connect and again on every
/// refresh, so it doubles as the heartbeat; the answer says which character
/// the DM has given this device.
async fn player_register(
    State(st): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
    Json(req): Json<RegisterReq>,
) -> Response {
    let mut w = st.world.write().unwrap();
    if !authorized(&w, &headers, &q) {
        return err(StatusCode::UNAUTHORIZED, "join code required");
    }
    let name: String = req.name.trim().chars().filter(|c| !c.is_control()).take(40).collect();
    if name.is_empty() {
        return err(StatusCode::BAD_REQUEST, "enter your name first");
    }
    if !valid_device_id(&req.device_id) {
        return err(StatusCode::BAD_REQUEST, "bad device id");
    }
    if w.campaign.device(&req.device_id).is_none() && w.campaign.devices.len() >= 64 {
        return err(StatusCode::CONFLICT, "too many devices registered; the DM can forget old ones");
    }
    let changed = w.campaign.register_device(&req.device_id, &name);
    let was_online = w.device_online(&req.device_id);
    w.seen(&req.device_id);
    if changed || !was_online {
        w.touch();
    }
    Json(seat_of(&w, &req.device_id)).into_response()
}

/// A player picks their own character; only when the DM allows it.
async fn player_claim(
    State(st): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
    Json(req): Json<ClaimReq>,
) -> Response {
    let mut w = st.world.write().unwrap();
    if !authorized(&w, &headers, &q) {
        return err(StatusCode::UNAUTHORIZED, "join code required");
    }
    if w.campaign.device(&req.device_id).is_none() {
        return err(StatusCode::NOT_FOUND, "register first");
    }
    if w.campaign.character(&req.character).is_none() {
        return err(StatusCode::NOT_FOUND, "no such character");
    }
    // between sessions a player may switch between their own characters
    let own = w.campaign.device_characters(&req.device_id).iter().any(|c| c.id == req.character);
    if !w.campaign.settings.players_choose_character && !(own && !w.campaign.settings.game_live) {
        return err(StatusCode::FORBIDDEN, if own { "the game has started; ask the DM to switch your character" } else { "the DM assigns characters in this campaign" });
    }
    if w.campaign.devices.iter().any(|d| d.id != req.device_id && d.character == req.character) {
        return err(StatusCode::CONFLICT, "someone else is already playing that character");
    }
    w.campaign.assign_device(&req.device_id, Some(&req.character));
    w.seen(&req.device_id);
    w.touch();
    Json(seat_of(&w, &req.device_id)).into_response()
}

// ------------------------------------------------------------------ the map

/// Who is looking: the device's character, or the whole party for a device
/// without one (and for anyone who does not say).
fn viewer_of(w: &World, device_id: Option<&str>) -> Viewer {
    match device_id.and_then(|d| w.campaign.device_character(d)) {
        Some(c) => Viewer::Character(c.id.clone()),
        None => Viewer::Party,
    }
}

/// The map as this player may see it: only explored squares, and tokens only
/// where their character can see them right now.
async fn player_map(State(st): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>) -> Response {
    let w = st.world.read().unwrap();
    let dev = q.get("device").map(|s| s.as_str()).or_else(|| headers.get("x-device-id").and_then(|v| v.to_str().ok()));
    Json(w.map_view(&viewer_of(&w, dev))).into_response()
}

/// The token of the character this device plays, if it is on the map.
fn own_token(w: &World, device_id: &str) -> Result<(String, String), Response> {
    let Some(ch) = w.campaign.device_character(device_id) else {
        return Err(err(StatusCode::FORBIDDEN, "the DM has not given you a character yet"));
    };
    let token = w.campaign.encounter.combatants.iter().find(|c| matches!(&c.kind, CombatantKind::Pc { id } if id == &ch.id) && c.pos.is_some());
    match token {
        Some(t) => Ok((t.id.clone(), ch.id.clone())),
        None => Err(err(StatusCode::CONFLICT, "the DM has not put you on the map yet")),
    }
}

/// A player walks their own token. The way must be clear and within reach;
/// in a fight it must be their turn.
async fn player_map_move(State(st): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>, Json(req): Json<MapMoveReq>) -> Response {
    let mut w = st.world.write().unwrap();
    if !authorized(&w, &headers, &q) {
        return err(StatusCode::UNAUTHORIZED, "join code required");
    }
    let (token, ch) = match own_token(&w, &req.device_id) {
        Ok(t) => t,
        Err(r) => return r,
    };
    w.seen(&req.device_id);
    let to = dnd_core::grid::Pos::new(req.x, req.y);
    match if req.token.is_empty() || req.token == token { w.player_walk(&token, to) } else { w.companion_walk(&ch, &req.token, to) } {
        Ok(feet) => Json(MapMoved { feet, map: w.map_view(&Viewer::Character(ch)) }).into_response(),
        Err(e) => err(StatusCode::CONFLICT, e),
    }
}

/// A player opens or closes a door their character is standing next to.
async fn player_map_door(State(st): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>, Json(req): Json<MapDoorReq>) -> Response {
    let mut w = st.world.write().unwrap();
    if !authorized(&w, &headers, &q) {
        return err(StatusCode::UNAUTHORIZED, "join code required");
    }
    let (token, ch) = match own_token(&w, &req.device_id) {
        Ok(t) => t,
        Err(r) => return r,
    };
    w.seen(&req.device_id);
    match w.player_door(&token, req.x, req.y) {
        Ok(_) => Json(MapMoved { feet: 0, map: w.map_view(&Viewer::Character(ch)) }).into_response(),
        Err(e) if e == dnd_core::table_map::NO_DOOR => err(StatusCode::NOT_FOUND, e),
        Err(e) if e == dnd_core::table_map::DM_OPENS => err(StatusCode::FORBIDDEN, e),
        Err(e) => err(StatusCode::CONFLICT, e),
    }
}

/// Species, classes, backgrounds and rules tables for the app's character builder.
// ------------------------------------------------------------------ playing

/// The id of the character this device plays, after the usual checks.
fn seated(w: &mut World, headers: &HeaderMap, q: &HashMap<String, String>, device_id: &str) -> Result<String, Response> {
    if !authorized(w, headers, q) {
        return Err(err(StatusCode::UNAUTHORIZED, "join code required"));
    }
    w.seen(device_id);
    match w.campaign.device_character(device_id) {
        Some(c) => Ok(c.id.clone()),
        None => Err(err(StatusCode::FORBIDDEN, "the DM has not given you a character yet")),
    }
}

/// A player's roll: made here, or with the dice the player rolled themself
/// (`dice`), when the DM lets them. A die still to roll is asked for (428).
fn rolled(w: &mut World, id: &str, dice: &Option<Vec<u32>>, act: impl FnOnce(&mut World) -> Result<dnd_core::play::ActionResult, String>) -> Response {
    let Some(given) = dice else { return played(act(w)) };
    if !w.campaign.settings.players_roll_own_dice {
        return err(StatusCode::FORBIDDEN, "your DM rolls the dice at this table");
    }
    if given.len() > 64 {
        return err(StatusCode::BAD_REQUEST, "too many dice");
    }
    match w.with_player_dice(id, given, act) {
        Ok(r) => played(r),
        Err(ask) => (StatusCode::PRECONDITION_REQUIRED, Json(dnd_core::api::DiceAsk { error: "roll it yourself".into(), ask })).into_response(),
    }
}

fn played(r: Result<dnd_core::play::ActionResult, String>) -> Response {
    match r {
        Ok(r) => Json(r).into_response(),
        Err(e) => err(StatusCode::CONFLICT, e),
    }
}

/// What has happened at the table lately (rolls, attacks, turns).
async fn player_table(State(st): State<AppState>) -> Json<Vec<TableEntry>> {
    let w = st.world.read().unwrap();
    // lines without text for the table are the DM's; one the party can't see isn't named
    Json(w.table_for_players(60))
}

/// What the DM sent this device's character alone: scenes, and offers of a
/// second chance.
async fn player_letters(State(st): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>) -> Response {
    let w = st.world.read().unwrap();
    if !authorized(&w, &headers, &q) {
        return err(StatusCode::UNAUTHORIZED, "join code required");
    }
    let dev = headers.get("x-device-id").and_then(|v| v.to_str().ok()).unwrap_or_default();
    Json(w.campaign.device_character(dev).map(|c| w.letters_for(&c.id)).unwrap_or_default()).into_response()
}

/// The character of the device asking, for what is meant for its player alone.
fn mine(w: &World, headers: &HeaderMap) -> Option<String> {
    let dev = headers.get("x-device-id").and_then(|v| v.to_str().ok()).unwrap_or_default();
    w.campaign.device_character(dev).map(|c| c.id.clone())
}

/// A limited feature of theirs used: Second Wind, Ki, Lay on Hands...
async fn player_use(State(st): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>, Json(req): Json<dnd_core::api::UseReq>) -> Response {
    let mut w = st.world.write().unwrap();
    let id = match seated(&mut w, &headers, &q, &req.device_id) {
        Ok(id) => id,
        Err(r) => return r,
    };
    rolled(&mut w, &id, &req.dice, |w| w.use_feature(&id, &req.feature, &req.target, req.amount, &req.choice))
}

/// Opportunity attacks they may take, their targets' cover, their reaction.
async fn player_tactics(State(st): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>) -> Response {
    let w = st.world.read().unwrap();
    if !authorized(&w, &headers, &q) {
        return err(StatusCode::UNAUTHORIZED, "join code required");
    }
    Json(mine(&w, &headers).map(|c| w.tactics_for(&c)).unwrap_or_default()).into_response()
}

/// What a spell (`key`, `slot`) or an item's power would call, to pick from.
async fn player_calls(State(st): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>) -> Response {
    let w = st.world.read().unwrap();
    if !authorized(&w, &headers, &q) {
        return err(StatusCode::UNAUTHORIZED, "join code required");
    }
    let slot = q.get("slot").and_then(|s| s.parse().ok()).unwrap_or(0);
    let view = mine(&w, &headers).zip(q.get("key")).and_then(|(c, key)| {
        let on: Vec<String> = q.get("targets").map(|t| t.split(',').filter(|x| !x.is_empty()).map(str::to_string).collect()).unwrap_or_default();
        w.shape_view(&c, key, &on).or_else(|| w.call_view(&c, key, slot))
    });
    Json(view).into_response()
}

/// The creatures this device's character called.
async fn player_companions(State(st): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>) -> Response {
    let w = st.world.read().unwrap();
    if !authorized(&w, &headers, &q) {
        return err(StatusCode::UNAUTHORIZED, "join code required");
    }
    Json(mine(&w, &headers).map(|c| w.companions_of(&c)).unwrap_or_default()).into_response()
}

async fn player_companion_do(State(st): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>, Json(req): Json<dnd_core::companions::CompanionReq>) -> Response {
    let mut w = st.world.write().unwrap();
    let id = match seated(&mut w, &headers, &q, &req.device_id) {
        Ok(id) => id,
        Err(r) => return r,
    };
    rolled(&mut w, &id, &req.dice, |w| w.companion_do(&id, &req))
}

/// The rolls the DM asked this device's player for.
async fn player_asks(State(st): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>) -> Response {
    let w = st.world.read().unwrap();
    if !authorized(&w, &headers, &q) {
        return err(StatusCode::UNAUTHORIZED, "join code required");
    }
    Json(mine(&w, &headers).map(|c| w.asks_for(&c)).unwrap_or_default()).into_response()
}

async fn player_ask_roll(State(st): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>, Json(req): Json<dnd_core::asks::AskReq>) -> Response {
    let mut w = st.world.write().unwrap();
    let id = match seated(&mut w, &headers, &q, &req.device_id) {
        Ok(id) => id,
        Err(r) => return r,
    };
    match &req.chance {
        // after a failed roll: Indomitable rolls again, Stroke of Luck makes it a 20
        Some(f) => rolled(&mut w, &id, &req.dice, |w| w.second_chance(&id, req.id, f)),
        None => rolled(&mut w, &id, &req.dice, |w| w.answer_ask_with(&id, req.id, req.mode, req.inspire)),
    }
}

/// This device's character's conversation with the DM.
async fn player_messages(State(st): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>) -> Response {
    let w = st.world.read().unwrap();
    if !authorized(&w, &headers, &q) {
        return err(StatusCode::UNAUTHORIZED, "join code required");
    }
    Json(mine(&w, &headers).map(|c| w.messages_for(&c)).unwrap_or_default()).into_response()
}

/// A player writes the DM, or has read what came.
async fn player_message(State(st): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>, Json(req): Json<dnd_core::messages::MessageReq>) -> Response {
    let mut w = st.world.write().unwrap();
    let id = match seated(&mut w, &headers, &q, &req.device_id) {
        Ok(id) => id,
        Err(r) => return r,
    };
    if !req.text.trim().is_empty() {
        if let Err(e) = w.send_message(&id, false, &req.text) {
            return err(StatusCode::BAD_REQUEST, e);
        }
    }
    if req.read {
        w.read_messages(&id, false);
    }
    Json(w.messages_for(&id)).into_response()
}

/// A player whispers (then rolls for it, as for a roll the DM asks), or
/// takes back one not rolled for.
async fn player_whisper(State(st): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>, Json(req): Json<dnd_core::messages::WhisperReq>) -> Response {
    let mut w = st.world.write().unwrap();
    let id = match seated(&mut w, &headers, &q, &req.device_id) {
        Ok(id) => id,
        Err(r) => return r,
    };
    let done = match req.cancel {
        Some(ask) => w.take_back_whisper(&id, ask).map(|_| ask),
        None => w.whisper(&id, req.to, &req.text),
    };
    match done {
        Ok(ask) => Json(ask).into_response(),
        Err(e) => err(StatusCode::CONFLICT, e),
    }
}

/// What the DM shared with this device's character, and the calendar.
async fn player_journal(State(st): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>) -> Response {
    let w = st.world.read().unwrap();
    if !authorized(&w, &headers, &q) {
        return err(StatusCode::UNAUTHORIZED, "join code required");
    }
    match mine(&w, &headers) {
        Some(c) => Json(w.journal_info(&c)).into_response(),
        None => err(StatusCode::FORBIDDEN, "the DM has not given you a character yet"),
    }
}

/// The picture of something the DM shared with this device's character.
async fn player_given_picture(State(st): State<AppState>, Path(id): Path<String>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>) -> Response {
    let path = {
        let w = st.world.read().unwrap();
        if !authorized(&w, &headers, &q) {
            return err(StatusCode::UNAUTHORIZED, "join code required");
        }
        match mine(&w, &headers).and_then(|c| w.given_picture(&c, &id)) {
            Some(p) => p,
            None => return err(StatusCode::NOT_FOUND, "no picture"),
        }
    };
    picture_response(&path)
}

/// Read, accepted or refused. Returns the letters left.
async fn player_letter_answer(State(st): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>, Json(req): Json<dnd_core::scenes::LetterReq>) -> Response {
    let mut w = st.world.write().unwrap();
    let id = match seated(&mut w, &headers, &q, &req.device_id) {
        Ok(id) => id,
        Err(r) => return r,
    };
    match w.answer_letter(&id, req.id, &req.answer) {
        Ok(()) => Json(w.letters_for(&id)).into_response(),
        Err(e) => err(StatusCode::CONFLICT, e),
    }
}

/// Every spell players may read.
async fn player_spell_list(State(st): State<AppState>) -> Json<Vec<Spell>> {
    let w = st.world.read().unwrap();
    Json(w.library.spells.values().filter(|s| !s.hidden).cloned().collect())
}

/// A player picks the spells their character knows.
async fn player_spells_choose(State(st): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>, Json(req): Json<SpellsReq>) -> Response {
    let mut w = st.world.write().unwrap();
    let id = match seated(&mut w, &headers, &q, &req.device_id) {
        Ok(id) => id,
        Err(r) => return r,
    };
    let w = &mut *w;
    let live = w.campaign.settings.game_live;
    let global_free = w.campaign.settings.allow_rule_breaks;
    let Some(ch) = w.campaign.characters.iter_mut().find(|c| c.id == id) else { return err(StatusCode::NOT_FOUND, "no such character") };
    let before = ch.spells.known.len();
    // only spells the character qualifies for, unless the DM allows rule breaks
    let free = global_free || ch.allow_rule_breaks;
    let add_only = live || ch.locked;
    if let Err(e) = dnd_core::play::choose_spells(&w.library, ch, &req.known, add_only, free) {
        return err(StatusCode::CONFLICT, e);
    }
    let (name, now) = (ch.name.clone(), ch.spells.known.len());
    if now != before {
        w.campaign.log(format!("{name} now knows {now} spells (was {before})"));
    }
    w.touch();
    Json(w.campaign.character(&id).map(|c| w.player_character(c))).into_response()
}

async fn player_table_roll(State(st): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>, Json(req): Json<TableRollReq>) -> Response {
    let mut w = st.world.write().unwrap();
    let id = match seated(&mut w, &headers, &q, &req.device_id) {
        Ok(id) => id,
        Err(r) => return r,
    };
    if req.formula.len() > 80 || req.label.len() > 60 {
        return err(StatusCode::BAD_REQUEST, "that roll is too long");
    }
    let name = w.campaign.character(&id).map(|c| c.name.clone()).unwrap_or_default();
    let known = ["skill:", "save:", "check:"].iter().any(|k| req.key.starts_with(k)) || req.key == "initiative";
    if known {
        return rolled(&mut w, &id, &req.dice, |w| w.sheet_roll(&id, &req.key, &req.label, req.mode));
    }
    rolled(&mut w, &id, &req.dice, |w| w.table_roll(&name, &req.formula, &req.label, req.mode))
}

async fn player_attack(State(st): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>, Json(req): Json<AttackReq>) -> Response {
    let mut w = st.world.write().unwrap();
    let id = match seated(&mut w, &headers, &q, &req.device_id) {
        Ok(id) => id,
        Err(r) => return r,
    };
    rolled(&mut w, &id, &req.dice, |w| w.pc_attack_with(&id, req.attack, &req.target, req.mode, req.opts))
}

async fn player_cast(State(st): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>, Json(req): Json<CastReq>) -> Response {
    let mut w = st.world.write().unwrap();
    let id = match seated(&mut w, &headers, &q, &req.device_id) {
        Ok(id) => id,
        Err(r) => return r,
    };
    if !req.item.is_empty() {
        return rolled(&mut w, &id, &req.dice, |w| w.pc_item_cast_with(&id, &req.item, &req.spell, req.slot, &req.targets, req.aim.as_ref(), req.mode, req.opts.call.as_ref()));
    }
    rolled(&mut w, &id, &req.dice, |w| w.pc_cast_with(&id, &req.spell, req.slot, &req.targets, req.aim.as_ref(), req.mode, &req.opts))
}

/// End of turn, rests, hit dice, death saves.
async fn player_do(State(st): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>, Json(req): Json<DoReq>) -> Response {
    let mut w = st.world.write().unwrap();
    let id = match seated(&mut w, &headers, &q, &req.device_id) {
        Ok(id) => id,
        Err(r) => return r,
    };
    let down = w.hides_death_saves(&id) && w.campaign.character(&id).is_some_and(|c| c.hp.current <= 0);
    // the ones that roll may use the player's own dice
    match req.action.as_str() {
        "hit_die" if !down => return rolled(&mut w, &id, &req.dice, |w| w.spend_hit_die(&id, &req.arg)),
        "death_save" => return rolled(&mut w, &id, &req.dice, |w| w.death_save(&id)),
        "luck" => return rolled(&mut w, &id, &req.dice, |w| w.stroke_of_luck(&id)),
        "lucky" => return rolled(&mut w, &id, &req.dice, |w| w.lucky_attack(&id)),
        "deflect" => return rolled(&mut w, &id, &req.dice, |w| w.react_to_hit(&id, "Deflect Missiles")),
        "uncanny" => return played(w.react_to_hit(&id, "Uncanny Dodge")),
        "cutting_words" => return rolled(&mut w, &id, &req.dice, |w| w.react_to_hit(&id, "Cutting Words")),
        "resilience" => return played(w.pc_fiendish_resilience(&id, req.arg.trim())),
        // Grapple and Shove on `arg` (a combatant id), and escaping: the checks are theirs
        "grapple" => return rolled(&mut w, &id, &req.dice, |w| w.pc_grapple(&id, req.arg.trim(), "grapple")),
        "shove_prone" => return rolled(&mut w, &id, &req.dice, |w| w.pc_grapple(&id, req.arg.trim(), "prone")),
        "shove_push" => return rolled(&mut w, &id, &req.dice, |w| w.pc_grapple(&id, req.arg.trim(), "push")),
        "escape" => return rolled(&mut w, &id, &req.dice, |w| w.pc_escape(&id)),
        "break_free" => return rolled(&mut w, &id, &req.dice, |w| w.pc_break_free(&id, req.arg.trim().parse().map_err(|_| "which one?")?)),
        "hide" => return rolled(&mut w, &id, &req.dice, |w| w.pc_hide(&id)),
        // Counterspell at the spell that is waiting, with a slot of level `arg`
        "counterspell" => return rolled(&mut w, &id, &req.dice, |w| w.pc_counterspell(&id, req.arg.trim().parse().unwrap_or(3))),
        "search" => return rolled(&mut w, &id, &req.dice, |w| w.pc_search(&id)),
        // Use an Object: the action, with nothing rolled
        "use_object" => return played(w.pc_use_object(&id)),
        // Dispel Magic at a spell's area on the map: `<area id>,<slot level>`
        "dispel_area" => {
            let (area, slot) = req.arg.split_once(',').unwrap_or((req.arg.as_str(), "3"));
            let (area, slot) = (area.trim().parse().unwrap_or(0), slot.trim().parse().unwrap_or(3));
            return rolled(&mut w, &id, &req.dice, |w| w.pc_dispel_area(&id, area, slot));
        }
        "douse" => return rolled(&mut w, &id, &req.dice, |w| w.pc_douse(&id)),
        // an item used up, on themselves or `<item>,<target>`; its dice are theirs
        "use_item" => {
            let (item, target) = req.arg.split_once(',').unwrap_or((req.arg.as_str(), ""));
            return rolled(&mut w, &id, &req.dice, |w| w.pc_use_item(&id, item.trim(), target.trim()));
        }
        // a blade's flames, a torch: on or off
        "item_switch" => return played(w.pc_item_switch(&id, req.arg.trim())),
        "recharge" => return rolled(&mut w, &id, &req.dice, |w| w.pc_recharge(&id, req.arg.trim())),
        "explode" => return rolled(&mut w, &id, &req.dice, |w| w.pc_explode(&id, req.arg.trim())),
        _ => {}
    }
    let done = |text: &str| Ok(dnd_core::play::ActionResult { text: text.to_string(), ..Default::default() });
    let r = match req.action.as_str() {
        // the same answer dying, stable or dead
        "short_rest" | "long_rest" | "hit_die" if down => Err("you are at 0 hit points: ask your DM".into()),
        "end_turn" => w.end_turn(&id).and_then(|_| done("turn ended")),
        "short_rest" => w.rest(&id, false).and_then(|_| done("short rest")),
        "long_rest" => w.rest(&id, true).and_then(|_| done("long rest")),
        "hit_die" => w.spend_hit_die(&id, &req.arg),
        "death_save" => w.death_save(&id),
        // given back by hand on the sheet: hit points, a slot, a use
        "heal" | "temp_hp" | "slot_back" | "use_back" => w.pc_mark(&id, &req.action, &req.arg),
        "face" => w.pc_face(&id, &req.arg).and_then(|t| done(&t)),
        "dash" => w.dash(&id).and_then(|_| done("dash")),
        "dodge" => w.pc_dodge(&id).and_then(|t| done(&t)),
        "ready" => w.pc_ready(&id).and_then(|t| done(&t)),
        "disengage" => w.pc_disengage(&id).and_then(|t| done(&t)),
        "stand_up" => w.pc_stand_up(&id).and_then(|t| done(&t)),
        "release" => w.pc_release(&id).and_then(|t| done(&t)),
        "let_spell" => {
            w.pc_pass_cast(&id);
            done("let it go")
        }
        // walk, climb, swim, squeeze or fly
        "move_mode" => w.pc_move_mode(&id, &req.arg).and_then(|t| done(&t)),
        "avert" => w.pc_avert(&id, req.arg.trim() == "on").and_then(|t| done(&t)),
        // onto `arg` (a combatant id), or off with none
        "mount" => w.pc_mount(&id, &req.arg).and_then(|t| done(&t)),
        "mount_dash" | "mount_disengage" | "mount_dodge" => w.pc_mount_acts(&id, req.action.trim_start_matches("mount_")).and_then(|t| done(&t)),
        "hold_breath" => w.pc_breath(&id, true).and_then(|t| done(&t)),
        "breathe" => w.pc_breath(&id, false).and_then(|t| done(&t)),
        "let_go" => {
            if let Some(o) = req.arg.parse::<u64>().ok().filter(|o| w.opportunities_for(&id).iter().any(|x| x.id == *o)) {
                w.let_opportunity_go(o);
            }
            done("let it go")
        }
        // a weapon with the reload property, by its attack's number on the sheet
        "reload" => req.arg.trim().parse().map_err(|_| "which weapon?".to_string()).and_then(|n| w.pc_reload(&id, n)),
        "recover_ammo" => w.pc_recover_ammo(&id),
        "burst_fire" => req.arg.trim().parse().map_err(|_| "which weapon?".to_string()).and_then(|n| w.pc_burst(&id, n)),
        // allowed at any time, whosever turn it is
        "drop_concentration" => w.pc_end_concentration(&id).and_then(|t| done(&t)),
        // a spell of theirs that stays on the map: `<its id>`, `<its id>,<x>,<y>`
        "end_spell" | "move_spell" => {
            let arg: Vec<f64> = req.arg.split(',').filter_map(|n| n.trim().parse().ok()).filter(|n: &f64| n.is_finite()).collect();
            match (w.pc_combatant(&id), arg.first(), arg.get(1).zip(arg.get(2))) {
                (Some(me), Some(spell), None) if req.action == "end_spell" => w.end_spell(*spell as u64, Some(&me)).and_then(|t| done(&t)),
                (Some(me), Some(spell), Some((x, y))) if req.action == "move_spell" => w.move_spell(*spell as u64, (*x as f32, *y as f32), Some(&me)).and_then(|t| done(&t)),
                _ => Err("which spell?".into()),
            }
        }
        _ => Err(format!("unknown action '{}'", req.action)),
    };
    played(r)
}

/// A player takes a level the DM gave their character.
async fn player_level_up(State(st): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>, Json(req): Json<dnd_core::levelup::LevelUpReq>) -> Response {
    let mut w = st.world.write().unwrap();
    let id = match seated(&mut w, &headers, &q, &req.device_id) {
        Ok(id) => id,
        Err(r) => return r,
    };
    played(w.pc_level_up(&id, &req.pick))
}

async fn player_builder(State(st): State<AppState>) -> Json<BuilderOptions> {
    let w = st.world.read().unwrap();
    let mut o = dnd_core::builder::builder_options(&w.library, w.campaign.settings.player_start_level);
    o.fateweaving_taken = w.campaign.characters.iter().filter_map(|c| c.fate.as_ref().map(|f| f.thread.clone())).filter(|t| !t.is_empty()).collect();
    o.start_treasure = w.library.higher_start.for_magic(&w.campaign.settings.magic);
    // a book off until the campaign turns it on stays out
    o.campaign_books_on = w.library.packs.iter().filter(|p| p.campaign_off && w.campaign.settings.included_packs.contains(&p.id)).map(|p| p.name.trim().to_string()).collect();
    let waiting = w.library.waiting_packs(&w.campaign.settings);
    if !waiting.is_empty() {
        o = o.keeping(|k, id| w.library.excluded_pack(k, id, &waiting).is_none());
    }
    Json(o)
}

/// A player uploads the character they built. Allowed between sessions only;
/// the new character goes straight to the device that made it.
async fn player_character_create(
    State(st): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
    Json(req): Json<CreateReq>,
) -> Response {
    let mut w = st.world.write().unwrap();
    if !authorized(&w, &headers, &q) {
        return err(StatusCode::UNAUTHORIZED, "join code required");
    }
    let Some(player) = w.campaign.device(&req.device_id).map(|d| d.name.clone()) else {
        return err(StatusCode::NOT_FOUND, "register first");
    };
    let dev = w.campaign.device(&req.device_id).cloned().unwrap_or_default();
    let playing = w.campaign.device_character(&req.device_id).map(|c| c.id.clone());
    // a build the DM unlocked: its player may change it at any time, whoever made it
    let unlocked = match (&req.replace, req.add) {
        (Some(id), true) if playing.as_ref() == Some(id) || w.campaign.device_made(&req.device_id, id) => Some(id.clone()),
        (None, false) => playing.clone(),
        _ => None,
    }
    .filter(|id| w.campaign.character(id).is_some_and(|c| c.played && !c.locked));
    if w.campaign.settings.game_live && unlocked.is_none() {
        return err(StatusCode::FORBIDDEN, "the game has started; the DM will give you a character");
    }
    // a player may rebuild the character they made, but not swap out one the DM gave them
    if let Some(id) = playing.as_ref().filter(|_| unlocked.is_none()) {
        if !w.campaign.device_made(&req.device_id, id) {
            return err(StatusCode::CONFLICT, "the DM gave you this character; ask the DM if you want to make your own");
        }
    }
    let replacing = if unlocked.is_some() {
        unlocked.clone()
    } else if req.add {
        // newer apps keep every character: replace only the one named, if it is the player's own
        match req.replace.as_deref() {
            Some(id) if w.campaign.device_made(&req.device_id, id) && w.campaign.character(id).is_some() => Some(id.to_string()),
            Some(_) => return err(StatusCode::CONFLICT, "you can only update a character you made"),
            None => None,
        }
    } else {
        playing.filter(|id| *id == dev.made)
    };
    if replacing.as_deref().and_then(|id| w.campaign.character(id)).is_some_and(|c| c.locked) {
        return err(StatusCode::FORBIDDEN, "this character's build is locked; ask your DM to unlock it");
    }
    if replacing.is_none() && w.campaign.characters.len() >= 200 {
        return err(StatusCode::CONFLICT, "this campaign is full of characters; ask the DM");
    }
    // scores rolled once stay good, also after the rolls themselves are gone
    let rolled = match unlocked.as_deref().and_then(|id| w.campaign.character(id)) {
        Some(c) if c.ability_method == "rolled" => c.base_abilities.iter().map(|(_, v)| v).collect(),
        _ => dev.rolled.clone(),
    };
    let cx = dnd_core::builder::UploadContext {
        start_level: w.campaign.settings.player_start_level,
        rolled: &rolled,
        gear: &req.gear,
        weapons: &req.weapons,
        replacing: replacing.as_deref(),
    };
    let mut ch = match dnd_core::builder::prepare_player_character(&w.library, &w.campaign, &player, &req.character, &cx) {
        Ok(ch) => ch,
        Err(e) => return err(StatusCode::BAD_REQUEST, e),
    };
    // a Thread of Fate is followed through the sheet, where the DM gives its rewards
    ch.fate = None;
    // the DM gives models
    ch.model = Default::default();
    // a new character takes no id of one in the DM's roster (its file would be overwritten)
    if replacing.is_none() && w.roster.iter().any(|c| c.id == ch.id) {
        ch.id = w.unique_character_id(&ch.name);
    }
    // a rebuild keeps what the DM put on the old character
    if let Some(old) = replacing.as_deref().and_then(|id| w.campaign.character(id)) {
        ch.dm_notes = old.dm_notes.clone();
        ch.death_scenes = old.death_scenes.clone();
        ch.consequences = old.consequences.clone();
        ch.portrait = old.portrait.clone();
        ch.model = old.model.clone();
        ch.modifiers = old.modifiers.clone();
        // and the setting features the DM gave, with the picks made for them
        ch.setting_features = old.setting_features.clone();
        ch.fated_tarot = old.fated_tarot.clone();
        ch.fate = old.fate.clone();
        for sf in old.setting_features.iter().filter_map(|id| w.library.setting_features.get(id)) {
            for f in &sf.features {
                if let Some(p) = old.choices.get(&f.name) {
                    ch.choices.entry(f.name.clone()).or_insert_with(|| p.clone());
                }
            }
        }
        if old.played {
            if let Err(e) = dnd_core::levelup::keep_history(&w.library, &mut ch, old) {
                return err(StatusCode::CONFLICT, e);
            }
        } else {
            ch.inventory.extend(old.inventory.iter().filter(|i| i.hidden || !i.dm_notes.is_empty()).cloned());
        }
    }
    // starting above 1st level: the gold rolled here, the magic items picked
    let old = replacing.as_deref().and_then(|id| w.campaign.character(id)).cloned();
    if !old.as_ref().is_some_and(|o| o.played) {
        let picks = dnd_core::higher_start::picks(&req.character);
        let mut rng = dnd_core::Rng::from_time();
        match dnd_core::higher_start::give(&w.library, &w.campaign.settings.magic, &mut ch, &picks, old.as_ref(), &mut rng) {
            Ok(lines) => {
                for l in lines {
                    w.campaign.log(l);
                }
            }
            Err(e) => return err(StatusCode::BAD_REQUEST, e),
        }
    }
    let (id, name) = (ch.id.clone(), ch.name.clone());
    // built ahead of the campaign, perhaps: a level above where it starts is the DM's to allow
    let start = w.campaign.settings.player_start_level.clamp(1, 20);
    let above = (ch.total_level() > start && !old.as_ref().is_some_and(|o| o.played)).then(|| format!("⚠ {name} ('{player}') is level {}: this campaign starts at level {start}", ch.total_level()));
    if let Some(old) = &replacing {
        w.campaign.characters.retain(|c| c.id != *old);
        // the app sends each pause in the builder: one log line for a run of updates
        let text = format!("'{player}' updated their character {name}");
        if w.campaign.log.last().map(|l| l.text == text).unwrap_or(false) {
            w.campaign.log.pop();
        }
        w.campaign.log(text);
    } else {
        w.campaign.log(format!("'{player}' made the character {name}"));
    }
    if let Some(text) = above {
        if !w.campaign.log.iter().rev().take(20).any(|l| l.text == text) {
            w.campaign.log(text);
        }
    }
    w.campaign.characters.push(ch);
    // an update under the same name: the device plays it already (and the log says so)
    if replacing.as_deref() != Some(id.as_str()) {
        w.campaign.assign_device(&req.device_id, Some(&id));
    }
    // (one the DM made and unlocked stays the DM's)
    let theirs = unlocked.is_none() || w.campaign.device_made(&req.device_id, &id);
    if let Some(d) = w.campaign.devices.iter_mut().find(|d| d.id == req.device_id && theirs) {
        if d.made_all.is_empty() && !d.made.is_empty() && d.made != id {
            // made before the list existed
            d.made_all.push(d.made.clone());
        }
        if let Some(old) = &replacing {
            d.made_all.retain(|m| m != old);
        }
        if !d.made_all.contains(&id) {
            d.made_all.push(id.clone());
        }
        d.made = id.clone();
    }
    w.sync_combatant_from_pc(&id);
    w.seen(&req.device_id);
    w.touch();
    (StatusCode::CREATED, Json(seat_of(&w, &req.device_id))).into_response()
}

/// The server rolls a player's ability scores (4d6, drop the lowest, six
/// times) so the DM can see them; one set per device until the DM clears it.
async fn player_roll_abilities(
    State(st): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
    Json(req): Json<RollAbilitiesReq>,
) -> Response {
    let mut w = st.world.write().unwrap();
    if !authorized(&w, &headers, &q) {
        return err(StatusCode::UNAUTHORIZED, "join code required");
    }
    let Some(dev) = w.campaign.device(&req.device_id).cloned() else {
        return err(StatusCode::NOT_FOUND, "register first");
    };
    if w.campaign.settings.game_live {
        return err(StatusCode::FORBIDDEN, "the game has started; the DM will give you a character");
    }
    if dev.rolled.is_empty() {
        let mut rolls = Vec::new();
        for _ in 0..6 {
            match w.roll("4d6kh3") {
                Ok(r) => rolls.push(r.int() as i32),
                Err(e) => return err(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
            }
        }
        w.campaign.log(format!("'{}' rolled ability scores: {rolls:?}", dev.name));
        if let Some(d) = w.campaign.devices.iter_mut().find(|d| d.id == req.device_id) {
            d.rolled = rolls;
        }
        w.touch();
    }
    w.seen(&req.device_id);
    Json(seat_of(&w, &req.device_id)).into_response()
}

async fn dm_devices(State(st): State<AppState>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>) -> Response {
    let w = st.world.read().unwrap();
    if !dm_authorized(&w, &headers, &q) {
        return err(StatusCode::UNAUTHORIZED, "dm code required");
    }
    let list: Vec<DeviceListed> = w
        .campaign
        .devices
        .iter()
        .map(|d| DeviceListed {
            id: d.id.clone(),
            name: d.name.clone(),
            character: w.campaign.device_character(&d.id).map(|c| c.id.clone()),
            online: w.device_online(&d.id),
            last_seen: d.last_seen.clone(),
        })
        .collect();
    Json(list).into_response()
}

#[derive(Deserialize)]
struct DeviceAssign {
    #[serde(default)]
    character: Option<String>,
}

async fn dm_device_assign(
    State(st): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
    Json(body): Json<DeviceAssign>,
) -> Response {
    let mut w = st.world.write().unwrap();
    if !dm_authorized(&w, &headers, &q) {
        return err(StatusCode::UNAUTHORIZED, "dm code required");
    }
    let character = body.character.as_deref().filter(|c| !c.is_empty());
    if !w.campaign.assign_device(&id, character) {
        return err(StatusCode::NOT_FOUND, "no such device or character");
    }
    w.touch();
    Json(seat_of(&w, &id)).into_response()
}

async fn dm_device_forget(State(st): State<AppState>, Path(id): Path<String>, headers: HeaderMap, Query(q): Query<HashMap<String, String>>) -> Response {
    let mut w = st.world.write().unwrap();
    if !dm_authorized(&w, &headers, &q) {
        return err(StatusCode::UNAUTHORIZED, "dm code required");
    }
    if !w.campaign.forget_device(&id) {
        return err(StatusCode::NOT_FOUND, "no such device");
    }
    w.presence.remove(&id);
    w.touch();
    StatusCode::NO_CONTENT.into_response()
}

// ------------------------------------------------------------------ websocket

async fn ws_upgrade(ws: WebSocketUpgrade, State(st): State<AppState>, Query(q): Query<HashMap<String, String>>) -> Response {
    let device = q.get("device").cloned().filter(|d| !d.is_empty());
    ws.on_upgrade(move |socket| ws_loop(socket, st, device))
}

async fn ws_loop(mut socket: WebSocket, st: AppState, device: Option<String>) {
    let mut last = 0u64;
    let mut ticks = 0u32;
    let mut tick = tokio::time::interval(std::time::Duration::from_millis(400));
    loop {
        tokio::select! {
            _ = tick.tick() => {
                // an open socket is the heartbeat for a registered device
                if let Some(d) = &device {
                    if ticks % 12 == 0 {
                        let mut w = st.world.write().unwrap();
                        if w.campaign.device(d).is_some() {
                            w.seen(d);
                        }
                    }
                    ticks = ticks.wrapping_add(1);
                }
                let rev = st.world.read().unwrap().revision;
                if rev != last {
                    last = rev;
                    let msg = format!("{{\"type\":\"revision\",\"revision\":{rev}}}");
                    if socket.send(Message::Text(msg.into())).await.is_err() {
                        break;
                    }
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Text(t))) => {
                        if t.as_str() == "ping" {
                            let _ = socket.send(Message::Text("pong".into())).await;
                        }
                    }
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    _ => {}
                }
            }
        }
    }
}
