//! A setting's entries point at each other (the DM app's Web Graph) and
//! timeline events name the entries they involve.

use dnd_core::save;
use dnd_core::setting::{Entity, EntityLink, GameDate, Setting, TimelineEvent, Visibility};

fn entity(id: &str, kind: &str, links: &[(&str, &str)]) -> Entity {
    Entity { id: id.into(), kind: kind.into(), name: id.into(), links: links.iter().map(|(to, label)| EntityLink { to: (*to).into(), label: (*label).into() }).collect(), ..Default::default() }
}

fn event(id: &str, year: i64, entities: &[&str]) -> TimelineEvent {
    TimelineEvent { id: id.into(), title: id.into(), date: GameDate { year, month: "january".into(), day: 1 }, kind: "history".into(), visibility: Visibility::Lore, campaign: String::new(), session: None, entities: entities.iter().map(|s| (*s).into()).collect(), description: String::new(), audio: Vec::new() }
}

#[test]
fn connections_and_events_follow_their_entries() {
    let mut s = Setting::new("Web");
    s.entities.push(entity("varra", "npc", &[("holt", "member of"), ("gone", "")]));
    s.entities.push(entity("holt", "faction", &[("cinderholm", "rules")]));
    s.entities.push(entity("cinderholm", "location", &[]));
    s.timeline.push(event("crowned", 900, &["varra", "holt"]));
    s.timeline.push(event("founded", 12, &["holt", "cinderholm"]));

    // a link to an entry that doesn't exist is not drawn
    assert_eq!(s.connections(), [("varra".into(), "holt".into(), "member of".into()), ("holt".into(), "cinderholm".into(), "rules".into())]);
    let ids: Vec<&str> = s.events_of("holt").iter().map(|e| e.id.as_str()).collect();
    assert_eq!(ids, ["founded", "crowned"], "in date order");

    // saved and read back, links included
    let dir = std::env::temp_dir().join(format!("dnd-setting-web-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    save::save_setting(&s, &dir).unwrap();
    let mut back = save::load_setting(&dir).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(back.entities, s.entities);

    // deleting an entry takes it out of every link and event
    back.remove_entity("holt");
    assert!(back.connections().is_empty());
    let of = |id: &str| back.timeline.iter().find(|e| e.id == id).unwrap().entities.clone();
    assert_eq!(of("crowned"), ["varra"]);
    assert_eq!(of("founded"), ["cinderholm"]);
}

mod wiki {
    use super::*;
    use dnd_core::setting::Era;
    use dnd_core::wikilinks::{plain, wikilinks, Piece, Source, Target};

    fn named(id: &str, name: &str, description: &str) -> Entity {
        Entity { id: id.into(), kind: "npc".into(), name: name.into(), description: description.into(), ..Default::default() }
    }

    fn world() -> Setting {
        let mut s = Setting::new("Wiki");
        s.calendar.eras.push(Era { id: "ae".into(), name: "After Embers".into(), abbr: "AE".into(), starts_year: Some(1), ends_year: None, counts_backward: false });
        s.entities.push(named("varra", "Captain Varra Holt", "Sworn to [[House Holt|the Holts]] since [[3 March 1038]]. Hunts the [[pale abbot]]."));
        s.entities.push(named("holt", "House Holt", "Rulers of Cinderholm."));
        s.entities.push(named("abbot", "The Pale Abbot", "Hides from Captain Varra Holt. Fears [[Nobody Yet]]."));
        s.entities.push(named("cinder", "Cinderholm", ""));
        let mut ev = event("arrival", 1042, &[]);
        ev.description = "The party reached [[Cinderholm]].".into();
        s.timeline.push(ev);
        s
    }

    #[test]
    fn links_are_read_from_text() {
        let l = wikilinks("See [[House Holt#History|the Holts]], [[ ]], [[open and [[Cinderholm]]");
        assert_eq!(l.len(), 2);
        assert_eq!((l[0].target.as_str(), l[0].part.as_str(), l[0].shown()), ("House Holt", "History", "the Holts"));
        assert_eq!(l[1].target, "Cinderholm");
        assert_eq!(plain("Sworn to [[House Holt|the Holts]]."), "Sworn to the Holts.");
    }

    #[test]
    fn a_link_names_an_entry_or_a_date() {
        let s = world();
        assert_eq!(s.link_target("pale abbot"), Target::Missing, "a part of a name isn't the name");
        assert_eq!(s.link_target("the pale abbot"), Target::Entity("abbot".into()), "names ignore case");
        assert_eq!(s.link_target("Nobody Yet"), Target::Missing);
        let d = |y, m: &str, day| Target::Date(GameDate { year: y, month: m.into(), day });
        assert_eq!(s.link_target("3 March 1038"), d(1038, "march", 3));
        assert_eq!(s.link_target("March 3rd, 1038"), d(1038, "march", 3));
        assert_eq!(s.link_target("Wednesday, 3 March 1038 AE"), d(1038, "march", 3), "as dates are shown");
        assert_eq!(s.link_target("1038-03-03"), d(1038, "march", 3));
        assert_eq!(s.link_target("31 February 1038"), Target::Missing, "no such day");
        assert_eq!(s.calendar.parse_date(&s.calendar.link_text(&GameDate { year: 7, month: "may".into(), day: 9 })), Some(GameDate { year: 7, month: "may".into(), day: 9 }));
        let pieces = s.pieces("Ask [[House Holt|the Holts]].");
        assert_eq!(pieces[1], Piece::Link { shown: "the Holts".into(), target: Target::Entity("holt".into()), raw: "[[House Holt|the Holts]]".into() });
    }

    #[test]
    fn links_backlinks_and_mentions() {
        let mut s = world();
        assert_eq!(s.text_links("varra"), ["holt"]);
        assert_eq!(s.text_connections(), [("varra".to_string(), "holt".to_string())]);
        let back = s.backlinks("cinder");
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].from, Source::Event("arrival".into()));
        assert_eq!(back[0].snippet, "The party reached Cinderholm.");
        // "Cinderholm" said in House Holt's text, and Varra's name in the Abbot's
        let un = s.unlinked_mentions("cinder");
        assert_eq!(un.len(), 1);
        assert_eq!(un[0].from, Source::Entity("holt".into()));
        assert!(s.link_mention(&Source::Entity("holt".into()), "cinder"));
        assert_eq!(s.entity("holt").unwrap().description, "Rulers of [[Cinderholm]].");
        assert!(s.unlinked_mentions("cinder").is_empty());
        assert_eq!(s.unlinked_mentions("varra").len(), 1);

        // a date link shows on the timeline
        let dates = s.dates_of("varra");
        assert_eq!(dates.len(), 1);
        assert_eq!(dates[0].date, GameDate { year: 1038, month: "march".into(), day: 3 });

        // renaming rewrites the links, keeping the words shown
        s.rename_links("House Holt", "House Holt-Ashby");
        assert!(s.entity("varra").unwrap().description.contains("[[House Holt-Ashby|the Holts]]"));
        s.rename_links("Cinderholm", "Cinder Hold");
        assert_eq!(s.timeline[0].description, "The party reached [[Cinder Hold]].");
    }
}

#[test]
fn audio_links_name_a_track() {
    use dnd_core::wikilinks::{audio_link, Piece, Target};
    assert_eq!(audio_link("audio:Storm at the Mill"), Some("Storm at the Mill"));
    assert_eq!(audio_link("AUDIO: rain "), Some("rain"));
    assert_eq!(audio_link("audio:"), None, "no name");
    assert_eq!(audio_link("Audiomancer"), None);
    let s = dnd_core::setting::Setting::default();
    let pieces = s.pieces("Then [[audio:Storm]] plays.");
    assert!(matches!(&pieces[1], Piece::Link { target: Target::Audio(n), .. } if n == "Storm"));
}

#[test]
fn audio_tracks_round_trip_on_entries() {
    use dnd_core::audio::Track;
    let mut e = dnd_core::setting::Entity { id: "mill".into(), name: "The Mill".into(), ..Default::default() };
    e.audio.push(Track { looped: true, volume: 60, ..Track::new("audio/mill.ogg") });
    let text = toml::to_string(&e).unwrap();
    assert!(text.contains("loop = true") && text.contains("volume = 60"), "{text}");
    let back: dnd_core::setting::Entity = toml::from_str(&text).unwrap();
    assert_eq!(back.audio, e.audio);
    let plain = toml::to_string(&dnd_core::setting::Entity::default()).unwrap();
    assert!(!plain.contains("audio"), "no tracks, no audio key");
}
