//! A tarot deck a book brings. A content pack (a book) keeps it in a
//! `tarot/` folder: `.toml` files with the cards (and their suits), and the
//! card pictures they name. A later pack's card with the same id replaces
//! an earlier one; the deck keeps the order the cards were first loaded in.
//!
//! The Major Arcana may also carry a Fated Tarot Reading: what the reader
//! says when the card is drawn for a character and the reward the card
//! leads to. The DM gives a fated card to a character
//! (`Character.fated_tarot`); the player sees the card and its reading, not
//! the reward.

use crate::rng::Rng;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The folder of a pack that holds its tarot deck.
pub const TAROT_FOLDER: &str = "tarot";

/// The arcana a card belongs to.
pub const MAJOR: &str = "major";
pub const MINOR: &str = "minor";

/// One suit of the Minor Arcana.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Suit {
    pub name: String,
    #[serde(default)]
    pub description: String,
}

/// One card of the deck.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct TarotCard {
    #[serde(default)]
    pub id: String,
    pub name: String,
    /// "major" or "minor".
    #[serde(default)]
    pub arcana: String,
    /// The suit of a Minor Arcana card ("Wands"), or "".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub suit: String,
    /// 0-21 for the Major Arcana; 1-14 (Ace to King) in a suit.
    #[serde(default)]
    pub number: u32,
    /// Who the card shows ("The Wanderer").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub figure: String,
    /// The picture, relative to the file that lists the card.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub image: String,
    /// Where the picture is on disk (filled when loaded).
    #[serde(skip)]
    pub image_path: Option<PathBuf>,
    /// What the card means.
    #[serde(default)]
    pub meaning: String,
    /// What it means drawn upright.
    #[serde(default)]
    pub upright: String,
    /// What it means drawn reversed.
    #[serde(default)]
    pub reversed: String,
    /// Fated Tarot Reading: what the reader says when it is drawn for a character.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub fated_reading: String,
    /// Fated Tarot Reading: what the card leads to (DM only).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub fated_reward: String,
    /// Fated Tarot Reading: the item the reward is, if it is one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub fated_item: String,
    /// Fated Tarot Reading: the number on its table (0: not on it).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub fated_roll: u32,
    /// A quick reading: the number on its table (0: not on it).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub short_roll: u32,
    /// A quick reading: what the card says.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub short_meaning: String,
    /// Hidden from players until drawn for them.
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
}

fn is_zero(v: &u32) -> bool {
    *v == 0
}
fn is_false(v: &bool) -> bool {
    !*v
}

impl TarotCard {
    pub fn is_major(&self) -> bool {
        self.arcana.eq_ignore_ascii_case(MAJOR)
    }
    /// "Major Arcana" or "Cups".
    pub fn group(&self) -> String {
        if self.is_major() {
            "Major Arcana".into()
        } else if self.suit.is_empty() {
            "Minor Arcana".into()
        } else {
            self.suit.clone()
        }
    }
    /// The meaning for how it was drawn.
    pub fn reading(&self, reversed: bool) -> &str {
        if reversed {
            &self.reversed
        } else {
            &self.upright
        }
    }
}

/// A file in a `tarot/` folder.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DeckFile {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub suits: Vec<Suit>,
    #[serde(default)]
    pub cards: Vec<TarotCard>,
}

/// Every card the packs bring, as one deck.
#[derive(Debug, Clone, Default)]
pub struct Deck {
    pub name: String,
    pub description: String,
    pub suits: Vec<Suit>,
    pub cards: Vec<TarotCard>,
    /// The book (pack) the deck came from.
    pub book: String,
}

impl Deck {
    pub fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }
    pub fn card(&self, id: &str) -> Option<&TarotCard> {
        self.cards.iter().find(|c| c.id == id)
    }
    pub fn suit(&self, name: &str) -> Option<&Suit> {
        self.suits.iter().find(|s| s.name.eq_ignore_ascii_case(name))
    }
    pub fn majors(&self) -> impl Iterator<Item = &TarotCard> {
        self.cards.iter().filter(|c| c.is_major())
    }
    /// The card on the Fated Tarot table at `roll`.
    pub fn fated_roll(&self, roll: u32) -> Option<&TarotCard> {
        self.cards.iter().find(|c| c.fated_roll == roll && roll > 0)
    }
    /// The highest number on the Fated Tarot table (its die), or 0.
    pub fn fated_die(&self) -> u32 {
        self.cards.iter().map(|c| c.fated_roll).max().unwrap_or(0)
    }
    /// The highest number on the quick-reading table (its die), or 0.
    pub fn short_die(&self) -> u32 {
        self.cards.iter().map(|c| c.short_roll).max().unwrap_or(0)
    }
    /// Add a file's cards: a card with an id already here replaces it.
    pub fn add(&mut self, file: DeckFile, dir: &Path, book: &str) {
        if self.name.is_empty() {
            self.name = file.name;
        }
        if self.description.is_empty() {
            self.description = file.description;
        }
        if self.book.is_empty() {
            self.book = book.to_string();
        }
        for s in file.suits {
            match self.suits.iter_mut().find(|x| x.name.eq_ignore_ascii_case(&s.name)) {
                Some(x) => *x = s,
                None => self.suits.push(s),
            }
        }
        for mut c in file.cards {
            if c.id.is_empty() {
                c.id = crate::tokens::token_id(&c.name);
            }
            if !c.image.is_empty() {
                c.image_path = Some(dir.join(&c.image));
            }
            match self.cards.iter_mut().find(|x| x.id == c.id) {
                Some(x) => *x = c,
                None => self.cards.push(c),
            }
        }
    }
    /// Load every `.toml` in a pack's `tarot/` folder.
    pub fn load_folder(&mut self, dir: &Path, book: &str) -> Vec<String> {
        let mut warnings = Vec::new();
        let Ok(rd) = std::fs::read_dir(dir) else { return warnings };
        let mut paths: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).collect();
        paths.sort();
        for p in paths {
            let file = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            if file.starts_with('.') || file.starts_with('_') || p.extension().map(|e| e != "toml").unwrap_or(true) {
                continue;
            }
            match load_file(&p) {
                Ok(f) => self.add(f, dir, book),
                Err(e) => warnings.push(format!("{}: {e:#}", p.display())),
            }
        }
        warnings
    }
}

fn load_file(p: &Path) -> Result<DeckFile> {
    let text = std::fs::read_to_string(p).with_context(|| format!("reading {}", p.display()))?;
    toml::from_str(&text).context("not a tarot deck file")
}

/// One card drawn.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Drawn {
    pub card: String,
    #[serde(default)]
    pub reversed: bool,
}

/// Which cards to draw from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pile {
    All,
    Major,
    Minor,
}

/// Draw `n` different cards from the pile, leaving out `skip` (cards already
/// drawn). With `reversals`, each card lands upright or reversed at even odds.
pub fn draw(deck: &Deck, pile: Pile, n: usize, reversals: bool, skip: &[String], rng: &mut Rng) -> Vec<Drawn> {
    let mut left: Vec<&TarotCard> = deck
        .cards
        .iter()
        .filter(|c| match pile {
            Pile::All => true,
            Pile::Major => c.is_major(),
            Pile::Minor => !c.is_major(),
        })
        .filter(|c| !skip.contains(&c.id))
        .collect();
    let mut out = Vec::new();
    while out.len() < n && !left.is_empty() {
        let i = (rng.roll_die(left.len() as u32) - 1) as usize;
        let c = left.remove(i);
        let reversed = reversals && rng.roll_die(2) == 2;
        out.push(Drawn { card: c.id.clone(), reversed });
    }
    out
}

/// The id of the setting feature a drawn card's curse would be (the
/// Crooked Moon's chaotic curses: `curse_<card>_upright` / `_reverse`).
pub fn curse_id(d: &Drawn) -> String {
    format!("curse_{}_{}", d.card, if d.reversed { "reverse" } else { "upright" })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deck() -> Deck {
        let mut d = Deck::default();
        let file: DeckFile = toml::from_str(
            r#"
name = "Test"
[[suits]]
name = "Cups"
description = "Feelings."
[[cards]]
id = "the_fool"
name = "The Fool"
arcana = "major"
image = "cards/fool.png"
upright = "Go."
reversed = "Careful."
fated_roll = 1
[[cards]]
name = "Ace of Cups"
arcana = "minor"
suit = "Cups"
number = 1
"#,
        )
        .unwrap();
        d.add(file, Path::new("book/tarot"), "Book");
        d
    }

    #[test]
    fn a_deck_loads_and_draws() {
        let mut d = deck();
        assert_eq!(d.cards.len(), 2);
        assert_eq!(d.cards[1].id, "ace_of_cups", "an id from the name");
        assert_eq!(d.card("the_fool").unwrap().image_path.as_deref(), Some(Path::new("book/tarot/cards/fool.png")));
        assert_eq!(d.card("the_fool").unwrap().reading(true), "Careful.");
        assert_eq!(d.fated_roll(1).unwrap().name, "The Fool");
        assert_eq!(d.card("ace_of_cups").unwrap().group(), "Cups");
        assert_eq!(d.suit("cups").unwrap().description, "Feelings.");
        // a later file replaces a card, keeping its place
        d.add(toml::from_str("[[cards]]\nid = \"the_fool\"\nname = \"The Wanderer\"\narcana = \"major\"").unwrap(), Path::new("x"), "Other");
        assert_eq!((d.cards.len(), d.cards[0].name.as_str(), d.book.as_str()), (2, "The Wanderer", "Book"));

        let mut rng = Rng::seeded(7);
        let all = draw(&d, Pile::All, 5, true, &[], &mut rng);
        assert_eq!(all.len(), 2, "no card twice");
        assert_ne!(all[0].card, all[1].card);
        assert_eq!(draw(&d, Pile::Major, 3, false, &[], &mut rng), vec![Drawn { card: "the_fool".into(), reversed: false }]);
        assert!(draw(&d, Pile::Major, 1, false, &["the_fool".into()], &mut rng).is_empty(), "a drawn card stays out");
        assert_eq!(curse_id(&Drawn { card: "the_fool".into(), reversed: true }), "curse_the_fool_reverse");
    }
}
