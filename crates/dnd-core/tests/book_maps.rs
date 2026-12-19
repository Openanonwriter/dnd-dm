//! A book's battle maps load with the packs, and a map copied from one finds
//! its picture again.

use dnd_core::{Library, World};

#[test]
fn a_books_maps_load_and_find_their_pictures() {
    let dir = std::env::temp_dir().join(format!("dnd_book_maps_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let book = dir.join("Optional").join("moth_book");
    std::fs::create_dir_all(book.join("maps")).unwrap();
    std::fs::write(book.join("pack.toml"), "name = \"Moth Book\"\n").unwrap();
    std::fs::write(book.join("maps").join("moth_car.toml"), "name = \"Moth Car\"\nchapter = \"2. The Train\"\nwidth = 24\nheight = 7\nimage = \"moth_car.jpg\"\n").unwrap();
    std::fs::write(book.join("maps").join("moth_car.jpg"), b"a picture").unwrap();
    std::fs::write(book.join("maps").join("lost.toml"), "name = \"Lost\"\nimage = \"nowhere.jpg\"\n").unwrap();
    std::fs::write(book.join("maps").join("broken.toml"), "width = \"wide\"").unwrap();
    let lib = Library::load_packs(&[dir.clone()]);

    // the maps are maps, not content of a kind
    assert_eq!(lib.maps.len(), 2, "{:?}", lib.maps);
    let m = lib.maps.iter().find(|m| m.map.id == "moth_car").unwrap().clone();
    assert_eq!((m.map.name.as_str(), m.map.chapter.as_str(), m.map.width, m.map.height), ("Moth Car", "2. The Train", 24, 7));
    assert_eq!(m.book, "Moth Book");
    assert_eq!(m.image_path.as_deref(), Some(book.join("maps").join("moth_car.jpg").as_path()));
    assert!(lib.warnings.iter().any(|w| w.contains("broken.toml")), "{:?}", lib.warnings);
    assert!(lib.warnings.iter().any(|w| w.contains("nowhere.jpg")), "{:?}", lib.warnings);
    assert!(lib.creatures.is_empty() && lib.items.is_empty());

    // on a campaign's shelf, then in play: the picture is found, and the
    // players' view of the map names it
    let mut w = World { library: lib, ..Default::default() };
    let id = w.campaign.add_map(m.map.clone());
    w.campaign.switch_map(&id, |_| 1);
    assert_eq!(w.map_picture(&w.campaign.map), Some(book.join("maps").join("moth_car.jpg")));
    assert_eq!(w.map_view(&dnd_core::view::Viewer::Party).picture, "moth_car.jpg");
    // a map without a picture, or with one that isn't there, has none
    w.campaign.map.image = "gone.jpg".into();
    assert_eq!(w.map_picture(&w.campaign.map), None);

    // a picture dropped on the Map screen sits in the campaign's maps folder
    let save = dir.join("saves").join("moths");
    std::fs::create_dir_all(save.join("maps").join("pictures")).unwrap();
    std::fs::write(save.join("maps").join("pictures").join("cellar.jpg"), b"jpg").unwrap();
    w.campaign.map.image = "pictures/cellar.jpg".into();
    assert_eq!(w.map_picture(&w.campaign.map), None, "not found until the app says where the save is");
    w.save_dir = Some(save.clone());
    assert_eq!(w.map_picture(&w.campaign.map), Some(save.join("maps").join("pictures").join("cellar.jpg")));
    w.campaign.map.image = "../moths/maps/pictures/cellar.jpg".into();
    assert_eq!(w.map_picture(&w.campaign.map), None, "nothing outside the save's maps folder by a relative path");
    let _ = std::fs::remove_dir_all(dir);
}
