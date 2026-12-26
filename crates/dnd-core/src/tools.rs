//! What each tool is good for: a book's `tool_uses.toml` (Xanathar's Guide has
//! one), shown to the DM on the DM Tools page and over a tool proficiency on
//! a character's sheet. Each tool has what is in the kit, the skills it helps
//! and how, what else a proficient character can do with it, and sample DCs.
//! Files add to each other; a tool with the same id replaces the earlier one.
//! The DM's alone: the homebrew zip leaves the file out.

use serde::{Deserialize, Serialize};

pub const FILE: &str = "tool_uses.toml";

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Tools {
    /// How tools and skills work together, in short (shown above the list).
    pub about: String,
    pub page: String,
    pub tools: Vec<Tool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Tool {
    /// The item id of the tool ("thieves_tools"), so the sheet can find it.
    pub id: String,
    pub name: String,
    /// Other names the sheet may show for it ("Lute" for a musical instrument).
    pub also: Vec<String>,
    /// What is in the kit.
    pub components: String,
    pub skills: Vec<SkillUse>,
    /// What else a proficient character can do with it.
    pub uses: Vec<Use>,
    pub dcs: Vec<Dc>,
    pub page: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SkillUse {
    pub skill: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Use {
    pub name: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Dc {
    pub activity: String,
    /// 0 when it varies.
    pub dc: i32,
}

impl Dc {
    /// The DC, or "varies" for 0 (a lock's DC depends on the lock).
    pub fn dc_text(&self) -> String {
        if self.dc > 0 { self.dc.to_string() } else { "varies".into() }
    }
}

fn squash(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

impl Tools {
    pub fn parse(text: &str) -> anyhow::Result<Self> {
        let t: Tools = toml::from_str(text)?;
        if let Some(bad) = t.tools.iter().find(|t| t.id.trim().is_empty() || t.name.trim().is_empty()) {
            anyhow::bail!("a tool needs an id and a name ({:?})", bad.name);
        }
        Ok(t)
    }

    /// Add another file's: a tool with the same id replaces the earlier one.
    pub fn add(&mut self, other: Tools) {
        if !other.about.is_empty() {
            self.about = other.about;
            self.page = other.page;
        }
        for t in other.tools {
            match self.tools.iter_mut().find(|x| x.id == t.id) {
                Some(x) => *x = t,
                None => self.tools.push(t),
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.tools.is_empty()
    }

    /// The tool a proficiency names: by id, name or another name, ignoring
    /// case, spaces and punctuation ("Thieves' tools", "thieves_tools").
    pub fn find(&self, name: &str) -> Option<&Tool> {
        let n = squash(name);
        if n.is_empty() {
            return None;
        }
        self.tools.iter().find(|t| squash(&t.id) == n || squash(&t.name) == n || t.also.iter().any(|a| squash(a) == n))
    }
}

impl Tool {
    /// All of it as plain text, for a hover or a card.
    pub fn text(&self) -> String {
        let mut out = vec![self.name.clone()];
        if !self.components.is_empty() {
            out.push(format!("Components: {}", self.components));
        }
        for s in &self.skills {
            out.push(format!("{}: {}", s.skill, s.text));
        }
        for u in &self.uses {
            out.push(if u.name.is_empty() { u.text.clone() } else { format!("{}: {}", u.name, u.text) });
        }
        if !self.dcs.is_empty() {
            out.push(format!("Sample DCs: {}", self.dcs.iter().map(|d| format!("{} {}", d.activity, d.dc_text())).collect::<Vec<_>>().join("; ")));
        }
        if !self.page.is_empty() {
            out.push(self.page.clone());
        }
        out.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // made-up numbers, not a book's
    const T: &str = r#"
about = "A tool and a skill together help each other."
[[tools]]
id = "kite_kit"
name = "Kite-maker's kit"
also = ["Kite kit"]
components = "Paper, string, glue"
skills = [{ skill = "Nature", text = "Reading the wind." }]
uses = [{ name = "Fly a message", text = "Sends a note on the wind." }]
dcs = [{ activity = "Mend a kite", dc = 7 }]
page = "Made up, p. 1."
"#;

    #[test]
    fn a_tool_is_found_by_any_of_its_names() {
        let t = Tools::parse(T).unwrap();
        assert!(t.find("Kite-maker's kit").is_some());
        assert!(t.find("kite_kit").is_some());
        assert!(t.find("KITE KIT").is_some());
        assert!(t.find("lute").is_none());
        let text = t.find("kite_kit").unwrap().text();
        assert!(text.contains("Sample DCs: Mend a kite 7"), "{text}");
        let mut more = t.clone();
        more.add(Tools::parse("[[tools]]\nid = \"kite_kit\"\nname = \"Kite kit, again\"\n").unwrap());
        assert_eq!((more.tools.len(), more.tools[0].name.as_str(), more.about.is_empty()), (1, "Kite kit, again", false));
        assert!(Tools::parse("[[tools]]\nname = \"No id\"\n").is_err());
    }
}
