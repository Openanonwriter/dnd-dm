//! The Content screen's feature review: the homebrew features that do
//! nothing on the sheet or the map yet, each with what Suggest from text
//! reads in it (see [`crate::feature_effects::suggest`]), for the DM to
//! accept, edit or skip. Nothing is written without the DM's click.

use std::path::{Path, PathBuf};

use crate::feature_effects::{describe, suggest};
use crate::library::Library;
use crate::model::Kind;
use crate::model::{Entry, Feature, FeatureEffect};
use crate::passives::BUILT_INS;

/// The file in the homebrew folder that lists the features the DM skipped.
pub const SKIP_FILE: &str = "feature_review_skipped.toml";

/// A feature to look at.
#[derive(Debug, Clone)]
pub struct Candidate {
    pub kind: Kind,
    /// The entry it is in.
    pub id: String,
    pub entry_name: String,
    pub feature: String,
    pub level: u32,
    pub description: String,
    /// What Suggest from text reads in it.
    pub suggestion: FeatureEffect,
    /// A built-in feature its text names, to work like (a guess).
    pub like: String,
    /// The file it is in.
    pub source: PathBuf,
}

impl Candidate {
    /// The key it is kept under in the skip list.
    pub fn key(&self) -> String {
        key(self.kind, &self.id, &self.feature)
    }

    /// What the suggestion does, in a line.
    pub fn said(&self) -> String {
        describe(&self.suggestion)
    }
}

fn key(kind: Kind, id: &str, feature: &str) -> String {
    format!("{}/{id}/{feature}", kind.folder())
}

/// The features the DM skipped, from the homebrew folder.
#[derive(Debug, Default, Clone, serde::Serialize, serde::Deserialize)]
pub struct Skipped {
    #[serde(default)]
    pub skipped: Vec<String>,
}

impl Skipped {
    pub fn load(homebrew: &Path) -> Self {
        std::fs::read_to_string(homebrew.join(SKIP_FILE)).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, homebrew: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(homebrew)?;
        let text = format!("# Features the Content screen's review won't show again.\n{}", toml::to_string(self).unwrap_or_default());
        std::fs::write(homebrew.join(SKIP_FILE), text)
    }

    pub fn has(&self, key: &str) -> bool {
        self.skipped.iter().any(|k| k == key)
    }

    pub fn skip(&mut self, key: String) {
        if !self.has(&key) {
            self.skipped.push(key);
        }
    }
}

/// Whether a feature already does something the app puts into play: its
/// own numbers, spells or choices, works like one, or is one by name.
pub fn filled_in(f: &Feature) -> bool {
    f.effect.is_some()
        || !f.works_like.is_empty()
        || !f.modifiers.is_empty()
        || f.attack.is_some()
        || !f.spells.is_empty()
        || f.spell_choice.is_some()
        || !f.options.is_empty()
        || !f.choose.is_empty()
        || !f.expertise.is_empty()
        || !f.spellcasting_ability.is_empty()
        || !f.uses_from.is_empty()
        || BUILT_INS.iter().any(|b| b.eq_ignore_ascii_case(f.name.trim()))
}

/// Whether a suggestion is worth showing: it does something, not only
/// a range or a shape.
pub fn worth_it(e: &FeatureEffect) -> bool {
    !e.save.is_empty() || !e.damage.is_empty() || !e.heal.is_empty() || !e.temp_hp.is_empty() || !e.condition.is_empty() || !e.when.is_empty() || !e.attack.is_empty()
}

/// A built-in feature named in the text ("as with your Rage", "the
/// Evasion feature"), other than itself: what it may work like.
pub fn like_guess(f: &Feature) -> String {
    let text = f.description.to_lowercase();
    BUILT_INS
        .iter()
        .filter(|b| !b.eq_ignore_ascii_case(f.name.trim()))
        .filter(|b| {
            let b = b.to_lowercase();
            [format!("as with your {b}"), format!("like your {b}"), format!("the same as {b}"), format!("as if you had the {b}"), format!("works like {b}"), format!("same benefits as {b}")].iter().any(|p| text.contains(p.as_str()))
        })
        .map(|b| b.to_string())
        .next()
        .unwrap_or_default()
}

/// The features of an entry, with the kind they sit in.
pub fn features_of(entry: &Entry) -> Vec<&Feature> {
    match entry {
        Entry::Species(x) => x.traits.iter().collect(),
        Entry::Class(x) => x.features.iter().filter(|f| f.added_by.is_empty()).collect(),
        Entry::Subclass(x) => x.features.iter().collect(),
        Entry::Background(x) => x.feature.iter().collect(),
        Entry::Feat(x) => x.features.iter().collect(),
        _ => Vec::new(),
    }
}

/// The same, to change.
fn features_of_mut(entry: &mut Entry) -> Vec<&mut Feature> {
    match entry {
        Entry::Species(x) => x.traits.iter_mut().collect(),
        Entry::Class(x) => x.features.iter_mut().filter(|f| f.added_by.is_empty()).collect(),
        Entry::Subclass(x) => x.features.iter_mut().collect(),
        Entry::Background(x) => x.feature.iter_mut().collect(),
        Entry::Feat(x) => x.features.iter_mut().collect(),
        _ => Vec::new(),
    }
}

/// The kinds that have features.
pub const KINDS: [Kind; 5] = [Kind::Class, Kind::Subclass, Kind::Species, Kind::Feat, Kind::Background];

/// The features in files under `homebrew` that do nothing yet and whose
/// text Suggest can read, not skipped, by kind, entry and level.
pub fn candidates(lib: &Library, homebrew: &Path, skipped: &Skipped) -> Vec<Candidate> {
    let mut out = Vec::new();
    for kind in KINDS {
        for (id, name) in lib.list(kind) {
            let Some(source) = lib.source_of(kind, &id).filter(|p| p.starts_with(homebrew)) else { continue };
            let Some(entry) = lib.get(kind, &id) else { continue };
            for f in features_of(&entry) {
                if filled_in(f) || skipped.has(&key(kind, &id, &f.name)) {
                    continue;
                }
                let suggestion = suggest(&f.description);
                let like = like_guess(f);
                if !worth_it(&suggestion) && like.is_empty() {
                    continue;
                }
                out.push(Candidate { kind, id: id.clone(), entry_name: name.clone(), feature: f.name.clone(), level: f.level, description: f.description.clone(), suggestion, like, source: source.clone() });
            }
        }
    }
    out
}

/// How many homebrew features do nothing yet, and how many of those get a
/// suggestion (skipped ones left out of both).
pub fn counts(lib: &Library, homebrew: &Path, skipped: &Skipped) -> (usize, usize) {
    let mut bare = 0;
    for kind in KINDS {
        for (id, _) in lib.list(kind) {
            if !lib.source_of(kind, &id).is_some_and(|p| p.starts_with(homebrew)) {
                continue;
            }
            if let Some(entry) = lib.get(kind, &id) {
                bare += features_of(&entry).iter().filter(|f| !filled_in(f) && !skipped.has(&key(kind, &id, &f.name))).count();
            }
        }
    }
    (bare, candidates(lib, homebrew, skipped).len())
}

/// Put a suggestion into its feature in the entry: the effect, or what it
/// works like (when `like` is given). Whether the feature was found.
pub fn accept(entry: &mut Entry, feature: &str, effect: Option<FeatureEffect>, like: &str) -> bool {
    let Some(f) = features_of_mut(entry).into_iter().find(|f| f.name == feature) else { return false };
    if let Some(e) = effect {
        f.effect = Some(Box::new(e));
    }
    if !like.is_empty() {
        f.works_like = like.to_string();
    }
    true
}
