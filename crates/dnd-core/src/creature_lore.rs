//! What is known of creatures: their history, ways and lairs. A creature has
//! its own (`Creature::lore`, written in the DM app), and a book's comes from
//! a `creature_lore.toml` file in its pack, where one piece can be about
//! several creatures (all the angels). Only the DM app shows it.
//!
//! The text is plain, with three marks at the start of a line: `## ` for a
//! heading, `**Name.**` for a paragraph that opens with its name, and `> `
//! for a quote.

use serde::{Deserialize, Serialize};

pub const FILE: &str = "creature_lore.toml";

/// A piece of a book's lore.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Lore {
    pub title: String,
    /// The ids of the creatures it is about.
    pub creatures: Vec<String>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub page: u32,
    pub text: String,
    /// The book it is from, by its pack's name.
    #[serde(skip)]
    pub book: String,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

pub fn parse(text: &str) -> anyhow::Result<Vec<Lore>> {
    #[derive(Deserialize)]
    struct File {
        #[serde(default)]
        lore: Vec<Lore>,
    }
    Ok(toml::from_str::<File>(text)?.lore)
}

/// A paragraph of lore, to draw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Para<'a> {
    Heading(&'a str),
    Quote(&'a str),
    /// The name it opens with ("" for none), and the rest.
    Text(&'a str, &'a str),
}

pub fn paragraphs(text: &str) -> Vec<Para<'_>> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| {
            if let Some(h) = l.strip_prefix("## ") {
                Para::Heading(h.trim())
            } else if let Some(q) = l.strip_prefix("> ") {
                Para::Quote(q.trim())
            } else if let Some((name, rest)) = l.strip_prefix("**").and_then(|l| l.split_once("**")) {
                Para::Text(name.trim(), rest.trim())
            } else {
                Para::Text("", l)
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_books_lore_is_read_and_split() {
        let l = parse("[[lore]]\ntitle = \"Mudfolk\"\ncreatures = [\"mudling\", \"mud_king\"]\npage = 7\ntext = '''\nThey rose from the marsh.\n\n## Lairs\n**Deep Mud.** They sleep in it.\n> Mind your boots.\n'''\n").unwrap();
        assert_eq!((l[0].title.as_str(), l[0].page, l[0].creatures.len()), ("Mudfolk", 7, 2));
        assert_eq!(
            paragraphs(&l[0].text),
            [Para::Text("", "They rose from the marsh."), Para::Heading("Lairs"), Para::Text("Deep Mud.", "They sleep in it."), Para::Quote("Mind your boots.")]
        );
        assert!(parse("[[lore]]\ntitle = 1").is_err());
        // an unfinished mark is only text
        assert_eq!(paragraphs("**Odd"), [Para::Text("", "**Odd")]);
    }
}
