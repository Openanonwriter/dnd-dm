//! Tiny deterministic PRNG (xoshiro256**). No external dependency, seedable
//! so tests and replays are reproducible.

use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub struct Rng {
    s: [u64; 4],
    /// While set, dice come from numbers the DM typed instead (Manual).
    script: Option<Script>,
    /// What the next dice are for, to say so when asking for them.
    about: String,
}

/// Dice the DM rolls by hand and types in: [`Rng::script`] hands these out
/// in order; the first die there is no number for is noted in `asked`.
#[derive(Debug, Clone, Default)]
struct Script {
    given: std::collections::VecDeque<u32>,
    asked: Option<Ask>,
    /// The character whose player rolls them; `None`: the DM.
    player: Option<String>,
}

/// See [`Rng::set_aside`].
pub(crate) struct Held(Option<Script>);

/// A roll the DM is asked to make by hand: `count` dice of `sides` sides
/// (their total, when more than one), for `about`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Ask {
    pub count: u32,
    pub sides: u32,
    pub about: String,
}

impl Ask {
    /// The dice, as written: `d20`, `2d6`.
    pub fn dice(&self) -> String {
        if self.count == 1 {
            format!("d{}", self.sides)
        } else {
            format!("{}d{}", self.count, self.sides)
        }
    }

    /// The numbers the dice can show together.
    pub fn range(&self) -> std::ops::RangeInclusive<u32> {
        self.count..=self.count * self.sides
    }
}

impl Rng {
    pub fn seeded(seed: u64) -> Self {
        // splitmix64 to expand the seed
        let mut x = seed;
        let mut next = || {
            x = x.wrapping_add(0x9E3779B97F4A7C15);
            let mut z = x;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
            z ^ (z >> 31)
        };
        Self { s: [next(), next(), next(), next()], script: None, about: String::new() }
    }

    pub fn from_time() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x1234_5678);
        Self::seeded(nanos)
    }

    pub fn next_u64(&mut self) -> u64 {
        let result = self.s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = self.s[1] << 17;
        self.s[2] ^= self.s[0];
        self.s[3] ^= self.s[1];
        self.s[1] ^= self.s[2];
        self.s[0] ^= self.s[3];
        self.s[2] ^= t;
        self.s[3] = self.s[3].rotate_left(45);
        result
    }

    /// Uniform integer in `1..=sides`.
    pub fn roll_die(&mut self, sides: u32) -> u32 {
        if sides == 0 {
            return 0;
        }
        if self.script.is_some() {
            return self.roll_dice(1, sides)[0];
        }
        (self.next_u64() % sides as u64) as u32 + 1
    }

    /// `count` dice of `sides` sides. Typed in by hand (see [`Rng::script`]),
    /// the dice are asked for together: one number, their total, spread over them.
    pub fn roll_dice(&mut self, count: u32, sides: u32) -> Vec<u32> {
        if self.script.is_none() {
            return (0..count).map(|_| self.roll_die(sides)).collect();
        }
        if count == 0 || sides == 0 {
            return vec![0; count as usize];
        }
        let ask = Ask { count, sides, about: self.about.clone() };
        let Some(sc) = self.script.as_mut() else { return Vec::new() };
        let total = match sc.given.pop_front() {
            Some(t) => t.clamp(*ask.range().start(), *ask.range().end()),
            None => {
                // not typed in yet: noted, and a stand-in so the rest can run
                sc.asked.get_or_insert(ask);
                count
            }
        };
        // spread the total as evenly as it goes: 7 on 2d6 is 4 and 3
        (0..count).map(|i| total / count + u32::from(i < total % count)).collect()
    }

    /// Say what the next dice are for, so the DM is told when asked for them.
    pub fn about(&mut self, what: impl Into<String>) {
        self.about = what.into();
    }

    /// From now on, dice are the numbers given here, in order (Manual).
    pub fn script(&mut self, given: Vec<u32>) {
        self.script = Some(Script { given: given.into(), asked: None, player: None });
        self.about.clear();
    }

    /// The dice given are this character's player's: a monster's are still
    /// rolled here.
    pub(crate) fn script_is_players(&mut self, character: &str) {
        if let Some(s) = self.script.as_mut() {
            s.player = Some(character.to_string());
        }
    }

    /// Whose player rolls the dice now, if a player does.
    pub(crate) fn player(&self) -> Option<&str> {
        self.script.as_ref()?.player.as_deref()
    }

    /// Where the app's own dice stand, to roll the same again.
    pub(crate) fn state(&self) -> [u64; 4] {
        self.s
    }

    pub(crate) fn back_to(&mut self, s: [u64; 4]) {
        self.s = s;
    }

    /// Dice that aren't theirs to roll, in the middle of a player's own: the
    /// app rolls them.
    pub fn aside<R>(&mut self, roll: impl FnOnce(&mut Rng) -> R) -> R {
        let held = self.set_aside();
        let out = roll(self);
        self.take_up(held);
        out
    }

    /// The dice typed in, put down for a while ([`Rng::take_up`]).
    pub(crate) fn set_aside(&mut self) -> Held {
        Held(self.script.take())
    }

    pub(crate) fn take_up(&mut self, held: Held) {
        self.script = held.0;
    }

    /// Back to rolling by itself. Returns the first roll there was no number
    /// for, if any: then what was done with stand-ins must be undone.
    pub fn end_script(&mut self) -> Option<Ask> {
        self.about.clear();
        self.script.take().and_then(|s| s.asked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_in_dice() {
        let mut r = Rng::seeded(1);
        r.script(vec![15, 7]);
        r.about("attack");
        assert_eq!(r.roll_die(20), 15);
        r.about("damage");
        assert_eq!(r.roll_dice(2, 6), vec![4, 3]);
        assert_eq!(r.roll_die(8), 1, "no number left: a stand-in");
        assert_eq!(r.end_script(), Some(Ask { count: 1, sides: 8, about: "damage".into() }));
        // too big or too small for the dice is held to what they can show
        r.script(vec![30, 0]);
        assert_eq!(r.roll_die(20), 20);
        assert_eq!(r.roll_dice(3, 6), vec![1, 1, 1]);
        assert_eq!(r.end_script(), None);
        assert!((1..=20).contains(&r.roll_die(20)), "rolls by itself again");
    }
}

impl Default for Rng {
    fn default() -> Self {
        Self::from_time()
    }
}
