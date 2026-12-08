//! What the server refuses from the network: other web sites, public domain
//! names pointed at the LAN (DNS rebinding), huge dice rolls, markup in names
//! and character ids that would name a file outside the save folder.

use dnd_core::{Character, World};
use std::io::{Read, Write};
use std::sync::{Arc, RwLock};

fn status(r: Result<ureq::Response, ureq::Error>) -> u16 {
    match r {
        Ok(r) => r.status(),
        Err(ureq::Error::Status(c, _)) => c,
        Err(e) => panic!("{e}"),
    }
}

fn serve(world: World) -> (dnd_server::ServerHandle, String, Arc<RwLock<World>>) {
    let world = Arc::new(RwLock::new(world));
    let server = dnd_server::start_local(world.clone(), 0).unwrap();
    let base = format!("http://127.0.0.1:{}", server.addr.port());
    (server, base, world)
}

/// A GET with a Host header of our choosing; returns the status code.
fn get_with_host(port: u16, host: &str) -> u16 {
    let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(s, "GET /api/info HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n").unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    out.split_whitespace().nth(1).unwrap().parse().unwrap()
}

#[test]
fn other_web_sites_are_refused() {
    let (server, base, _) = serve(World::new(Vec::new()));
    let port = server.addr.port();
    // the apps send no Origin
    assert_eq!(status(ureq::get(&format!("{base}/api/info")).call()), 200);
    // a page this server served may call it back
    assert_eq!(status(ureq::get(&format!("{base}/api/info")).set("Origin", &format!("http://127.0.0.1:{port}")).call()), 200);
    // any other origin may not, not even for reads
    for origin in ["https://evil.example", "http://127.0.0.1:1", "null", &format!("https://127.0.0.1:{port}")] {
        assert_eq!(status(ureq::get(&format!("{base}/api/info")).set("Origin", origin).call()), 403, "{origin}");
    }
    let r = ureq::get(&format!("{base}/api/info")).call().unwrap();
    assert!(r.header("access-control-allow-origin").is_none(), "no CORS headers");
}

#[test]
fn public_domain_names_are_refused() {
    let (server, _, _) = serve(World::new(Vec::new()));
    let port = server.addr.port();
    for ok in ["127.0.0.1", "192.168.1.23:8420", "localhost:8420", "dm-laptop:8420", "dm-laptop.local", "dm.lan:8420", "[::1]:8420"] {
        assert_eq!(get_with_host(port, ok), 200, "{ok}");
    }
    for bad in ["evil.example.com", "evil.example.com:8420", "192.168.1.23.nip.io:8420", "[evil]:8420"] {
        assert_eq!(get_with_host(port, bad), 403, "{bad}");
    }
}

#[test]
fn huge_rolls_are_refused() {
    let (_server, base, _) = serve(World::new(Vec::new()));
    let roll = |f: &str| status(ureq::post(&format!("{base}/api/roll")).send_json(serde_json::json!({ "formula": f })));
    assert_eq!(roll("4294967295d6"), 400);
    assert_eq!(roll("1001d6"), 400);
    assert_eq!(roll(&"1+".repeat(200)), 400, "too long");
    assert_eq!(roll("4d6kh3"), 200);
}

#[test]
fn names_on_the_front_page_are_text() {
    let mut world = World::new(Vec::new());
    world.campaign.name = "<b>Camp</b>".into();
    world.campaign.characters.push(Character::new("x", "<script>alert(1)</script>"));
    let (_server, base, _) = serve(world);
    let page = ureq::get(&format!("{base}/")).call().unwrap().into_string().unwrap();
    assert!(!page.contains("<script>alert") && page.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    assert!(!page.contains("<b>Camp") && page.contains("&lt;b&gt;Camp"));
}

#[test]
fn a_dm_sent_id_is_made_file_safe() {
    let mut world = World::new(Vec::new());
    world.campaign.settings.dm_code = "dm-secret".into();
    let (_server, base, world) = serve(world);
    let mut ch = Character::new("../../../escaped", "Escaped");
    ch.id = "../../../escaped".into();
    let r = ureq::post(&format!("{base}/api/characters")).set("X-DM-Code", "dm-secret").send_json(serde_json::to_value(&ch).unwrap()).unwrap();
    assert_eq!(r.status(), 201);
    let ids: Vec<String> = world.read().unwrap().campaign.characters.iter().map(|c| c.id.clone()).collect();
    assert_eq!(ids, vec!["escaped".to_string()]);
}
