//! Filtering and sorting a list of creatures by type, challenge rating and
//! size, as [`crate::spell_list`] does for spells.

use crate::item_magic::KINDS;
use crate::model::{parse_cr, Creature};

/// What creatures are sorted by, when not by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreatureSort {
    Cr,
    Type,
    Size,
}

impl CreatureSort {
    pub const ALL: [CreatureSort; 3] = [CreatureSort::Cr, CreatureSort::Type, CreatureSort::Size];

    pub fn label(self) -> &'static str {
        match self {
            CreatureSort::Cr => "CR",
            CreatureSort::Type => "Type",
            CreatureSort::Size => "Size",
        }
    }

    /// The heading a creature goes under.
    fn group(self, c: &Creature) -> String {
        match self {
            CreatureSort::Cr if c.cr.trim().is_empty() => "No challenge rating".into(),
            CreatureSort::Cr => format!("Challenge rating {}", c.cr.trim()),
            CreatureSort::Type => types(c).remove(0),
            CreatureSort::Size if c.size.trim().is_empty() => "Not given".into(),
            CreatureSort::Size => capital(c.size.trim()),
        }
    }

    fn order(self, c: &Creature) -> f64 {
        const SIZES: [&str; 6] = ["tiny", "small", "medium", "large", "huge", "gargantuan"];
        match self {
            CreatureSort::Cr => rating(c).unwrap_or(f64::MAX),
            CreatureSort::Type => 0.0,
            CreatureSort::Size => SIZES.iter().position(|s| c.size.trim().eq_ignore_ascii_case(s)).unwrap_or(SIZES.len()) as f64,
        }
    }
}

/// "LAWFUL evil" as "Lawful evil".
pub fn capital(t: &str) -> String {
    let mut c = t.chars();
    c.next().map(|f| f.to_uppercase().chain(c.flat_map(char::to_lowercase)).collect()).unwrap_or_default()
}

fn rating(c: &Creature) -> Option<f64> {
    (!c.cr.trim().is_empty()).then(|| parse_cr(&c.cr))
}

/// The types a creature is listed under, its own first: "fiend (demon)" is a
/// Fiend, and "swarm of Tiny beasts" a Beast and a Swarm. A type of
/// homebrew's own is kept as it is. Never empty.
pub fn types(c: &Creature) -> Vec<String> {
    let kind = c.kind.to_lowercase();
    let main = kind.split('(').next().unwrap_or("").trim();
    let known = main.split_whitespace().find_map(|w| KINDS.iter().find(|k| w == **k || w.strip_suffix('s') == Some(**k)));
    let mut v = vec![match known {
        Some(k) => capital(k),
        None if main.is_empty() => "Not given".into(),
        None => capital(main),
    }];
    if kind.contains("swarm") && v[0] != "Swarm" {
        v.push("Swarm".into());
    }
    v
}

/// A choice of creatures: one type, and challenge ratings from one to another.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CreatureFilter {
    pub kind: Option<String>,
    cr_from: Option<String>,
    cr_to: Option<String>,
    pub sort: Option<CreatureSort>,
}

impl CreatureFilter {
    pub fn cr_from(&self) -> Option<&str> {
        self.cr_from.as_deref()
    }

    pub fn cr_to(&self) -> Option<&str> {
        self.cr_to.as_deref()
    }

    /// The lowest rating shown; the highest moves up with it if it was lower.
    pub fn set_cr_from(&mut self, cr: Option<String>) {
        if let (Some(a), Some(b)) = (&cr, &self.cr_to) {
            if parse_cr(a) > parse_cr(b) {
                self.cr_to = cr.clone();
            }
        }
        self.cr_from = cr;
    }

    /// The highest rating shown; the lowest moves down with it if it was higher.
    pub fn set_cr_to(&mut self, cr: Option<String>) {
        if let (Some(a), Some(b)) = (&self.cr_from, &cr) {
            if parse_cr(a) > parse_cr(b) {
                self.cr_from = cr.clone();
            }
        }
        self.cr_to = cr;
    }

    pub fn is_on(&self) -> bool {
        self.kind.is_some() || self.cr_from.is_some() || self.cr_to.is_some()
    }

    /// Show every creature again, sorted as before.
    pub fn clear(&mut self) {
        *self = CreatureFilter { sort: self.sort, ..Default::default() };
    }

    pub fn keeps(&self, c: &Creature) -> bool {
        let low = self.cr_from.as_deref().map(parse_cr);
        let high = self.cr_to.as_deref().map(parse_cr);
        let rated = match rating(c) {
            Some(r) => low.is_none_or(|l| r >= l) && high.is_none_or(|h| r <= h),
            None => low.is_none() && high.is_none(),
        };
        rated && self.kind.as_ref().is_none_or(|k| types(c).contains(k))
    }

    /// The creatures kept, in order, each with the heading it goes under (""
    /// when sorted by name).
    pub fn apply<'a>(&self, creatures: impl IntoIterator<Item = &'a Creature>) -> Vec<(String, &'a Creature)> {
        let mut v: Vec<(f64, String, String, &Creature)> = creatures
            .into_iter()
            .filter(|c| self.keeps(c))
            .map(|c| (self.sort.map_or(0.0, |s| s.order(c)), self.sort.map(|s| s.group(c)).unwrap_or_default(), c.name.to_lowercase(), c))
            .collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)).then_with(|| a.2.cmp(&b.2)));
        v.into_iter().map(|(_, g, _, c)| (g, c)).collect()
    }
}

/// Every type among these creatures, by name.
pub fn type_options<'a>(creatures: impl IntoIterator<Item = &'a Creature>) -> Vec<String> {
    let all: std::collections::BTreeSet<String> = creatures.into_iter().flat_map(types).collect();
    all.into_iter().collect()
}

/// Every challenge rating among these creatures, low to high.
pub fn cr_options<'a>(creatures: impl IntoIterator<Item = &'a Creature>) -> Vec<String> {
    let mut v: Vec<&str> = creatures.into_iter().map(|c| c.cr.trim()).filter(|c| !c.is_empty()).collect();
    v.sort_by(|a, b| parse_cr(a).total_cmp(&parse_cr(b)));
    v.dedup_by(|a, b| parse_cr(a) == parse_cr(b));
    v.into_iter().map(str::to_string).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn creature(name: &str, kind: &str, cr: &str, size: &str) -> Creature {
        Creature { name: name.into(), kind: kind.into(), cr: cr.into(), size: size.into(), ..Default::default() }
    }

    #[test]
    fn types_are_read_without_their_notes() {
        let t = |k: &str| types(&creature("X", k, "1", "Large")).join("|");
        assert_eq!(t("Fiend (demon)"), "Fiend");
        assert_eq!(t("humanoid (half-dragon)"), "Humanoid");
        assert_eq!(t("beast (swarm)"), "Beast|Swarm");
        assert_eq!(t("swarm of Tiny beasts"), "Beast|Swarm");
        assert_eq!(t("swarm of tiny undead"), "Undead|Swarm");
        assert_eq!(t("siege weapon"), "Siege weapon");
        assert_eq!(t(""), "Not given");
    }

    #[test]
    fn filters_by_type_and_rating_and_sorts_under_headings() {
        let all = [
            creature("Mudlark", "beast", "1/4", "Small"),
            creature("Ash Hound", "fiend (devil)", "3", "Medium"),
            creature("Gnat Cloud", "swarm of Tiny beasts", "1/2", "Medium"),
            creature("Old Bramble", "plant", "10", "Huge"),
            creature("Catapult", "siege weapon", "", "Large"),
        ];
        assert_eq!(cr_options(&all), ["1/4", "1/2", "3", "10"]);
        assert_eq!(type_options(&all), ["Beast", "Fiend", "Plant", "Siege weapon", "Swarm"]);
        let names = |f: &CreatureFilter| f.apply(&all).iter().map(|(g, c)| format!("{g}:{}", c.name)).collect::<Vec<_>>();
        let mut f = CreatureFilter::default();
        assert_eq!(names(&f), [":Ash Hound", ":Catapult", ":Gnat Cloud", ":Mudlark", ":Old Bramble"]);
        f.sort = Some(CreatureSort::Cr);
        f.set_cr_from(Some("1/2".into()));
        assert_eq!(names(&f), ["Challenge rating 1/2:Gnat Cloud", "Challenge rating 3:Ash Hound", "Challenge rating 10:Old Bramble"]);
        f.set_cr_to(Some("3".into()));
        assert_eq!(names(&f).len(), 2);
        f.kind = Some("Beast".into());
        assert_eq!(names(&f), ["Challenge rating 1/2:Gnat Cloud"]);
        f.clear();
        assert!(!f.is_on() && f.sort == Some(CreatureSort::Cr) && names(&f).len() == 5);
        assert_eq!(names(&f)[4], "No challenge rating:Catapult");
        f.sort = Some(CreatureSort::Size);
        assert_eq!(names(&f)[0], "Small:Mudlark");
        assert_eq!(names(&f)[4], "Huge:Old Bramble");
    }

    #[test]
    fn the_lowest_rating_never_passes_the_highest() {
        let mut f = CreatureFilter::default();
        f.set_cr_to(Some("1/2".into()));
        f.set_cr_from(Some("5".into()));
        assert_eq!((f.cr_from(), f.cr_to()), (Some("5"), Some("5")));
        f.set_cr_to(Some("1/8".into()));
        assert_eq!((f.cr_from(), f.cr_to()), (Some("1/8"), Some("1/8")));
    }
}
