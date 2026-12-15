//! Players get the pictures of entries they may read, and of an extra's
//! entries, but never a hidden entry's, a creature's, or a file outside
//! the book.

use dnd_core::World;
use std::sync::{Arc, RwLock};

#[test]
fn players_get_only_the_pictures_they_may_see() {
    let dir = std::env::temp_dir().join(format!("dnd_entry_pictures_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let book = dir.join("moth_book");
    for k in ["spells", "extras", "creatures"] {
        std::fs::create_dir_all(book.join(k)).unwrap();
    }
    std::fs::write(dir.join("secret.png"), b"secret").unwrap();
    std::fs::write(book.join("spells").join("moonbeam.png"), b"moonbeam").unwrap();
    std::fs::write(book.join("spells").join("moonbeam.toml"), "id = \"moonbeam\"\nname = \"Moonbeam\"\npicture = \"moonbeam.png\"\n").unwrap();
    std::fs::write(book.join("spells").join("sneaky.toml"), "id = \"sneaky\"\nname = \"Sneaky\"\npicture = \"../../secret.png\"\n").unwrap();
    std::fs::write(book.join("spells").join("veiled.toml"), "id = \"veiled\"\nname = \"Veiled\"\nhidden = true\npicture = \"moonbeam.png\"\n").unwrap();
    std::fs::write(book.join("extras").join("whisper.png"), b"whisper").unwrap();
    std::fs::write(book.join("extras").join("omens.toml"), "id = \"omens\"\nname = \"Omens\"\nmode = \"deck\"\n[[rows]]\nname = \"Plain\"\n[[rows]]\nname = \"Whisper\"\npicture = \"whisper.png\"\n").unwrap();
    std::fs::write(book.join("creatures").join("wolf.png"), b"wolf").unwrap();
    std::fs::write(book.join("creatures").join("wolf.toml"), "id = \"wolf\"\nname = \"Wolf\"\npicture = \"wolf.png\"\n").unwrap();
    let mut w = World::default();
    w.library = dnd_core::Library::load_packs(&[book.clone()]);
    assert!(w.library.warnings.is_empty(), "{:?}", w.library.warnings);
    let server = dnd_server::start_local(Arc::new(RwLock::new(w)), 0).unwrap();
    let url = format!("http://127.0.0.1:{}/api/player/picture", server.addr.port());
    let get = |path: &str| -> Result<Vec<u8>, u16> {
        match ureq::get(&format!("{url}/{path}")).call() {
            Ok(r) => {
                let mut b = Vec::new();
                std::io::Read::read_to_end(&mut r.into_reader(), &mut b).unwrap();
                Ok(b)
            }
            Err(e) => Err(e.into_response().map(|r| r.status()).unwrap_or(0)),
        }
    };
    assert_eq!(get("spells/moonbeam"), Ok(b"moonbeam".to_vec()));
    assert_eq!(get("extras/omens?entry=1"), Ok(b"whisper".to_vec()));
    assert_eq!(get("extras/omens?entry=0"), Err(404), "that entry has no picture");
    assert_eq!(get("spells/veiled"), Err(404), "hidden from players");
    assert_eq!(get("creatures/wolf"), Err(404), "creatures stay with the DM");
    assert_eq!(get("spells/sneaky"), Err(404), "nothing outside the book");
    let _ = std::fs::remove_dir_all(dir);
}
