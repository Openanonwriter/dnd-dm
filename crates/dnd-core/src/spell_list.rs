//! Filtering and sorting a list of spells by the facts in their headers:
//! school, casting time, range, duration, components, concentration, ritual.
//!
//! The texts vary ("1 reaction, which you take when…", "Self (15-foot
//! cone)", "Concentration, up to 1 minute"), so each is read as one or more
//! short groups ("1 reaction", "Self", "1 minute") that order by size.

use crate::model::Spell;

/// What spells are filtered and sorted by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpellFact {
    School,
    CastingTime,
    Range,
    Duration,
    Components,
    Concentration,
    Ritual,
}

impl SpellFact {
    pub const ALL: [SpellFact; 7] = [SpellFact::School, SpellFact::CastingTime, SpellFact::Range, SpellFact::Duration, SpellFact::Components, SpellFact::Concentration, SpellFact::Ritual];

    pub fn label(self) -> &'static str {
        match self {
            SpellFact::School => "School",
            SpellFact::CastingTime => "Casting time",
            SpellFact::Range => "Range",
            SpellFact::Duration => "Duration",
            SpellFact::Components => "Components",
            SpellFact::Concentration => "Concentration",
            SpellFact::Ritual => "Ritual",
        }
    }

    /// The groups a spell is in, the first being the one it sorts under.
    /// "1 action or 8 hours" is in both. Never empty.
    pub fn groups(self, s: &Spell) -> Vec<String> {
        let mut v = match self {
            SpellFact::School => vec![capital(s.school.trim())],
            // "1 reaction, which you take when…"
            SpellFact::CastingTime => either(s.casting_time.split(',').next().unwrap_or("")),
            SpellFact::Range => vec![plain(&s.range)],
            SpellFact::Duration => {
                let t = plain(&s.duration);
                let t = strip_word(&t, "concentration,");
                either(strip_word(t, "up to"))
            }
            // the letters, without what the material is
            SpellFact::Components => vec![plain(&s.components)],
            SpellFact::Concentration => vec![if s.concentration { "Concentration" } else { "No concentration" }.into()],
            SpellFact::Ritual => vec![if s.ritual { "Ritual" } else { "Not a ritual" }.into()],
        };
        v.retain(|g| !g.is_empty());
        if v.is_empty() {
            v.push("Not given".into());
        }
        v
    }

    /// Where a group goes among the others: short before long, near before far.
    fn order(self, group: &str) -> u64 {
        let g = group.to_lowercase();
        let n: u64 = g.split_whitespace().next().unwrap_or("").replace(',', "").parse().unwrap_or(0);
        let unit = g.split_whitespace().nth(1).unwrap_or("").trim_end_matches('s');
        match self {
            SpellFact::School => 0,
            SpellFact::Components => g.len() as u64,
            SpellFact::Concentration => u64::from(g != "concentration"),
            SpellFact::Ritual => u64::from(g != "ritual"),
            SpellFact::Range => match g.as_str() {
                "self" => 0,
                "touch" => 1,
                "sight" => u64::MAX - 3,
                "unlimited" => u64::MAX - 2,
                "special" => u64::MAX - 1,
                _ => match unit {
                    "foot" | "feet" | "ft." | "ft" => 10 + n,
                    "mile" => 10 + n * 5280,
                    _ => u64::MAX,
                },
            },
            SpellFact::CastingTime | SpellFact::Duration => match unit {
                "action" => 0,
                "bonus" => 1,
                "reaction" => 2,
                "round" => 10 + n * 6,
                "minute" => 10 + n * 60,
                "hour" => 10 + n * 3_600,
                "day" => 10 + n * 86_400,
                _ if g == "instantaneous" => 0,
                _ if g.starts_with("until dispelled") => u64::MAX - 2,
                _ if g == "special" => u64::MAX - 1,
                _ => u64::MAX,
            },
        }
    }
}

/// The text without a "(…)" at its end: "Self (60-foot cone)" is "Self".
fn plain(t: &str) -> String {
    capital(t.split('(').next().unwrap_or("").trim())
}

fn strip_word<'a>(t: &'a str, word: &str) -> &'a str {
    match t.get(..word.len()) {
        Some(head) if head.eq_ignore_ascii_case(word) => t[word.len()..].trim_start(),
        _ => t,
    }
}

/// "1 action or 8 hours" is two groups; "Until dispelled or triggered" is
/// "Until dispelled". A day is the same group as 24 hours.
fn either(t: &str) -> Vec<String> {
    t.split(" or ")
        .enumerate()
        .filter(|(i, p)| *i == 0 || p.trim().starts_with(|c: char| c.is_ascii_digit()))
        .map(|(_, p)| capital(p.trim()))
        .map(|p| if p == "1 day" { "24 hours".into() } else { p })
        .collect()
}

fn capital(t: &str) -> String {
    let mut c = t.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// A choice of spells: one group for any of the facts, and the fact the list
/// is sorted by (by name when there is none).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpellFilter {
    picks: Vec<(SpellFact, String)>,
    pub sort: Option<SpellFact>,
}

impl SpellFilter {
    pub fn pick(&self, fact: SpellFact) -> Option<&str> {
        self.picks.iter().find(|(f, _)| *f == fact).map(|(_, g)| g.as_str())
    }

    /// Show only the spells in `group` of `fact`; `None` shows any.
    pub fn set(&mut self, fact: SpellFact, group: Option<String>) {
        self.picks.retain(|(f, _)| *f != fact);
        self.picks.extend(group.map(|g| (fact, g)));
    }

    pub fn is_on(&self) -> bool {
        !self.picks.is_empty()
    }

    pub fn clear(&mut self) {
        self.picks.clear();
    }

    pub fn keeps(&self, s: &Spell) -> bool {
        self.picks.iter().all(|(f, g)| f.groups(s).contains(g))
    }

    /// The spells kept, in order, each with the heading it goes under (""
    /// when sorted by name).
    pub fn apply<'a>(&self, spells: impl IntoIterator<Item = &'a Spell>) -> Vec<(String, &'a Spell)> {
        let mut v: Vec<(String, &Spell)> = spells.into_iter().filter(|s| self.keeps(s)).map(|s| (self.sort.map(|f| f.groups(s).remove(0)).unwrap_or_default(), s)).collect();
        v.sort_by_cached_key(|(g, s)| (self.sort.map(|f| f.order(g)).unwrap_or(0), g.clone(), s.name.to_lowercase()));
        v
    }
}

/// Every group of a fact among these spells, in order.
pub fn options<'a>(fact: SpellFact, spells: impl IntoIterator<Item = &'a Spell>) -> Vec<String> {
    let mut v: Vec<String> = spells.into_iter().flat_map(|s| fact.groups(s)).collect();
    v.sort_by_cached_key(|g| (fact.order(g), g.clone()));
    v.dedup();
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spell(name: &str, time: &str, range: &str, duration: &str, components: &str) -> Spell {
        Spell { name: name.into(), school: "evocation".into(), casting_time: time.into(), range: range.into(), duration: duration.into(), components: components.into(), ..Default::default() }
    }

    #[test]
    fn headers_are_read_as_short_groups() {
        let s = spell("X", "1 reaction, which you take when you fall", "Self (60-foot cone)", "Concentration, up to 1 minute", "V, S, M (a bit of fleece, black)");
        let g = |f: SpellFact, s: &Spell| f.groups(s).join("|");
        assert_eq!(g(SpellFact::School, &s), "Evocation");
        assert_eq!(g(SpellFact::CastingTime, &s), "1 reaction");
        assert_eq!(g(SpellFact::Range, &s), "Self");
        assert_eq!(g(SpellFact::Duration, &s), "1 minute");
        assert_eq!(g(SpellFact::Components, &s), "V, S, M");
        assert_eq!(g(SpellFact::Ritual, &s), "Not a ritual");
        let s = spell("Y", "1 action or 8 hours", "", "Instantaneous or 1 hour (see below)", "V");
        assert_eq!(g(SpellFact::CastingTime, &s), "1 action|8 hours");
        assert_eq!(g(SpellFact::Duration, &s), "Instantaneous|1 hour");
        assert_eq!(g(SpellFact::Range, &s), "Not given");
        assert_eq!(g(SpellFact::Duration, &spell("Z", "", "", "Until dispelled or triggered", "")), "Until dispelled");
        assert_eq!(g(SpellFact::Duration, &spell("Z", "", "", "Concentration, up to 1 day", "")), "24 hours");
    }

    #[test]
    fn filters_combine_and_sorting_goes_near_to_far() {
        let all = [spell("Far", "1 action", "1 mile", "1 hour", "V"), spell("Near", "1 action", "Touch", "1 round", "V"), spell("Mid", "1 minute", "120 feet", "10 minutes", "V"), spell("Close", "1 action", "30 feet", "Special", "S")];
        assert_eq!(options(SpellFact::Range, &all), ["Touch", "30 feet", "120 feet", "1 mile"]);
        assert_eq!(options(SpellFact::Duration, &all), ["1 round", "10 minutes", "1 hour", "Special"]);
        assert_eq!(options(SpellFact::CastingTime, &all), ["1 action", "1 minute"]);
        let mut f = SpellFilter::default();
        let names = |f: &SpellFilter| f.apply(&all).iter().map(|(g, s)| format!("{g}:{}", s.name)).collect::<Vec<_>>();
        assert_eq!(names(&f), [":Close", ":Far", ":Mid", ":Near"]);
        f.sort = Some(SpellFact::Range);
        f.set(SpellFact::Components, Some("V".into()));
        assert_eq!(names(&f), ["Touch:Near", "120 feet:Mid", "1 mile:Far"]);
        f.set(SpellFact::CastingTime, Some("1 action".into()));
        assert_eq!(names(&f), ["Touch:Near", "1 mile:Far"]);
        f.clear();
        assert!(!f.is_on() && f.apply(&all).len() == 4);
    }
}
