//! Fateweaving: personal story arcs a book can weave into its adventure
//! (The Crooked Moon's Threads of Fate). A content pack (a book) keeps them
//! in a `fateweaving/` folder: `.toml` files holding the stages every arc
//! goes through (`[[stages]]`, with their rewards) and the threads
//! (`[[threads]]`), each with its symbol picture beside the file.
//!
//! A character follows one thread (`Character.fate`). The player sees the
//! thread's goal, its question and its call to adventure, which stages they
//! have completed and what those gave; the touchpoints (where and how each
//! stage happens) are the DM's. The DM marks a stage done, and its reward is
//! given: see [`Reward`].

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The folder of a pack that holds its Threads of Fate.
pub const FATE_FOLDER: &str = "fateweaving";

/// What completing a stage gives, when the app can give it.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Reward {
    /// Only what the story gives.
    #[default]
    None,
    /// Inspiration.
    Inspiration,
    /// The Bless spell's effect, until the DM clears it.
    Bless,
    /// One Twist of Fate, kept until spent.
    Twist,
    /// +2 to one ability score of the character's choice, which may go up to 24.
    AbilityIncrease,
    /// A feat of the character's choice.
    Feat,
}

/// The highest score the ability increase can reach.
pub const FATE_ABILITY_MAX: i32 = 24;

/// One stage of every arc (Incitement, Connection...), in order.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Stage {
    /// "incitement"
    pub id: String,
    pub name: String,
    /// What happens at this stage, for any thread.
    #[serde(default)]
    pub description: String,
    /// Where in the adventure it happens (DM only).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub placement: String,
    /// The reward, in the book's words.
    #[serde(default)]
    pub reward_text: String,
    #[serde(default)]
    pub reward: Reward,
}

/// Where and how one stage happens for one thread (DM only).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Touchpoint {
    /// The stage's id.
    pub stage: String,
    /// "page 177"
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub page: String,
    pub text: String,
}

/// One Thread of Fate.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Thread {
    #[serde(default)]
    pub id: String,
    pub name: String,
    /// What the thread is about.
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub goal: String,
    /// The questions the player answers to make it theirs.
    #[serde(default)]
    pub personalization: String,
    #[serde(default)]
    pub call_to_adventure: String,
    /// The background it goes with (an id), though anyone may follow it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub background: String,
    /// Its symbol, a picture beside the file.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub symbol: String,
    /// The six touchpoints (DM only).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub touchpoints: Vec<Touchpoint>,
    /// Where the symbol is on disk (filled when loaded).
    #[serde(skip)]
    pub symbol_path: Option<PathBuf>,
    /// The file it came from (filled when loaded).
    #[serde(skip)]
    pub source: PathBuf,
}

impl Thread {
    pub fn touchpoint(&self, stage: &str) -> Option<&Touchpoint> {
        self.touchpoints.iter().find(|t| t.stage == stage)
    }
    /// What a player may see: no touchpoints.
    pub fn for_players(&self) -> Thread {
        Thread { touchpoints: Vec::new(), ..self.clone() }
    }
}

/// A file in a `fateweaving/` folder.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FateFile {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub stages: Vec<Stage>,
    #[serde(default)]
    pub threads: Vec<Thread>,
}

/// Every stage and thread the packs bring.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Fateweaving {
    #[serde(default)]
    pub name: String,
    /// How it works, for the DM.
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub stages: Vec<Stage>,
    #[serde(default)]
    pub threads: Vec<Thread>,
    /// The book (pack) it came from.
    #[serde(default)]
    pub book: String,
}

impl Fateweaving {
    pub fn is_empty(&self) -> bool {
        self.threads.is_empty()
    }
    pub fn thread(&self, id: &str) -> Option<&Thread> {
        self.threads.iter().find(|t| t.id == id)
    }
    pub fn stage(&self, id: &str) -> Option<&Stage> {
        self.stages.iter().find(|s| s.id == id)
    }
    /// The first stage not yet done, in order.
    pub fn next_stage(&self, done: &[String]) -> Option<&Stage> {
        self.stages.iter().find(|s| !done.contains(&s.id))
    }

    /// Add a file's stages and threads; a later one with the same id replaces
    /// an earlier one in its place.
    pub fn add(&mut self, file: FateFile, book: &str, source: &Path) {
        if !file.name.is_empty() {
            self.name = file.name;
        }
        if !file.description.is_empty() {
            self.description = file.description;
        }
        if !book.is_empty() {
            self.book = book.to_string();
        }
        for s in file.stages {
            match self.stages.iter_mut().find(|x| x.id == s.id) {
                Some(x) => *x = s,
                None => self.stages.push(s),
            }
        }
        let dir = source.parent().unwrap_or(Path::new(""));
        for mut t in file.threads {
            if t.id.is_empty() {
                t.id = crate::tokens::token_id(&t.name);
            }
            t.symbol_path = (!t.symbol.is_empty()).then(|| dir.join(&t.symbol));
            t.source = source.to_path_buf();
            match self.threads.iter_mut().find(|x| x.id == t.id) {
                Some(x) => *x = t,
                None => self.threads.push(t),
            }
        }
    }

    /// Read every `.toml` file in a pack's `fateweaving/` folder; returns warnings.
    pub fn load_folder(&mut self, dir: &Path, book: &str) -> Vec<String> {
        let mut warnings = Vec::new();
        let Ok(rd) = std::fs::read_dir(dir) else { return warnings };
        let mut files: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().map(|x| x == "toml").unwrap_or(false)).collect();
        files.sort();
        for f in files {
            match std::fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|t| toml::from_str::<FateFile>(&t).map_err(|e| e.to_string())) {
                Ok(file) => self.add(file, book, &f),
                Err(e) => warnings.push(format!("{}: {e}", f.display())),
            }
        }
        for t in &self.threads {
            if let Some(p) = t.symbol_path.as_ref().filter(|p| !p.is_file()) {
                warnings.push(format!("thread '{}': no symbol at {}", t.id, p.display()));
            }
        }
        warnings
    }

    /// What players may see: the stages without where they happen, the
    /// threads without their touchpoints.
    pub fn for_players(&self) -> Fateweaving {
        Fateweaving {
            description: String::new(),
            stages: self.stages.iter().map(|s| Stage { placement: String::new(), ..s.clone() }).collect(),
            threads: self.threads.iter().map(Thread::for_players).collect(),
            ..self.clone()
        }
    }
}

/// A character's Thread of Fate and how far along it they are.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Fate {
    /// The thread's id.
    pub thread: String,
    /// The player's answer to the thread's questions.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub personalization: String,
    /// The stages completed (their ids).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub done: Vec<String>,
    /// Twists of Fate not yet spent.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub twists: u32,
    /// The Connection's Bless is on.
    #[serde(default, skip_serializing_if = "is_false")]
    pub bless: bool,
    /// The ability the Confrontation raised ("str"), or "".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ability: String,
    /// The feat the Climax gave, or "".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub feat: String,
}

fn is_zero(v: &u32) -> bool {
    *v == 0
}
fn is_false(v: &bool) -> bool {
    !*v
}

/// What the DM chose when a stage's reward needs a choice.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RewardPick {
    /// For an ability increase: "str", "dex"...
    pub ability: String,
    /// For a feat: its id.
    pub feat: String,
}

/// Mark `stage` done for a character and give its reward. Returns what was
/// given, for the DM's status line, or an error when a choice is missing.
pub fn complete_stage(ch: &mut crate::model::Character, stage: &Stage, pick: &RewardPick) -> Result<String, String> {
    let fate = ch.fate.as_mut().ok_or("this character follows no Thread of Fate")?;
    if fate.done.contains(&stage.id) {
        return Err(format!("{} is already done", stage.name));
    }
    let given = match stage.reward {
        Reward::None => String::new(),
        Reward::Inspiration => {
            ch.inspiration = true;
            "inspiration".into()
        }
        Reward::Bless => {
            fate.bless = true;
            "Bless".into()
        }
        Reward::Twist => {
            fate.twists += 1;
            "a Twist of Fate".into()
        }
        Reward::AbilityIncrease => {
            let k = pick.ability.trim().to_lowercase();
            if !crate::model::ABILITY_KEYS.contains(&k.as_str()) {
                return Err("pick the ability to raise".into());
            }
            fate.ability = k.clone();
            format!("+2 {}", k.to_uppercase())
        }
        Reward::Feat => {
            if pick.feat.trim().is_empty() {
                return Err("pick the feat".into());
            }
            fate.feat = pick.feat.trim().to_string();
            format!("the feat {}", fate.feat)
        }
    };
    let fate = ch.fate.as_mut().unwrap();
    fate.done.push(stage.id.clone());
    Ok(given)
}

/// Take a stage back off a character, with its reward (inspiration stays,
/// as it may have been given for something else).
pub fn undo_stage(ch: &mut crate::model::Character, stage: &Stage) {
    let Some(fate) = ch.fate.as_mut() else { return };
    if !fate.done.contains(&stage.id) {
        return;
    }
    fate.done.retain(|s| *s != stage.id);
    match stage.reward {
        Reward::Bless => fate.bless = false,
        Reward::Twist => fate.twists = fate.twists.saturating_sub(1),
        Reward::AbilityIncrease => fate.ability.clear(),
        Reward::Feat => fate.feat.clear(),
        Reward::None | Reward::Inspiration => {}
    }
}

/// What a player may change of their character's fate.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct FatePatch {
    /// Follow this thread (only while following none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub personalization: Option<String>,
    /// Spend one Twist of Fate.
    #[serde(default, skip_serializing_if = "is_false")]
    pub spend_twist: bool,
}

impl FatePatch {
    /// Apply what a player sent. `taken` says whether another character
    /// already follows a thread.
    pub fn apply(self, fate: &mut Option<Fate>, taken: impl Fn(&str) -> bool) {
        if let Some(t) = self.thread.map(|t| t.trim().to_string()).filter(|t| !t.is_empty()) {
            if fate.as_ref().map(|f| f.thread.is_empty()).unwrap_or(true) && !taken(&t) {
                fate.get_or_insert_with(Fate::default).thread = t;
            }
        }
        let Some(f) = fate.as_mut() else { return };
        if let Some(p) = self.personalization {
            f.personalization = p;
        }
        if self.spend_twist {
            f.twists = f.twists.saturating_sub(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Character;

    fn stage(id: &str, reward: Reward) -> Stage {
        Stage { id: id.into(), name: id.into(), reward, ..Default::default() }
    }

    #[test]
    fn stages_give_their_rewards_once() {
        let mut ch = Character::new("ann", "Ann");
        assert!(complete_stage(&mut ch, &stage("incitement", Reward::Inspiration), &RewardPick::default()).is_err());
        ch.fate = Some(Fate { thread: "apocalypse".into(), ..Default::default() });
        complete_stage(&mut ch, &stage("incitement", Reward::Inspiration), &RewardPick::default()).unwrap();
        assert!(ch.inspiration);
        assert!(complete_stage(&mut ch, &stage("incitement", Reward::Inspiration), &RewardPick::default()).is_err());
        complete_stage(&mut ch, &stage("discovery", Reward::Twist), &RewardPick::default()).unwrap();
        let raise = stage("confrontation", Reward::AbilityIncrease);
        assert!(complete_stage(&mut ch, &raise, &RewardPick::default()).is_err());
        complete_stage(&mut ch, &raise, &RewardPick { ability: "STR".into(), ..Default::default() }).unwrap();
        let f = ch.fate.as_ref().unwrap();
        assert_eq!((f.twists, f.ability.as_str(), f.done.len()), (1, "str", 3));
        undo_stage(&mut ch, &raise);
        assert_eq!(ch.fate.as_ref().unwrap().ability, "");
    }

    #[test]
    fn players_pick_a_free_thread_once_and_only_spend_twists() {
        let mut fate: Option<Fate> = None;
        FatePatch { thread: Some("rapture".into()), ..Default::default() }.apply(&mut fate, |t| t == "rapture");
        assert!(fate.is_none(), "taken by another character");
        FatePatch { thread: Some("kindred".into()), personalization: Some("my sister".into()), ..Default::default() }.apply(&mut fate, |_| false);
        FatePatch { thread: Some("slaughter".into()), spend_twist: true, ..Default::default() }.apply(&mut fate, |_| false);
        let f = fate.unwrap();
        assert_eq!((f.thread.as_str(), f.personalization.as_str(), f.twists), ("kindred", "my sister", 0));
    }
}
