//! The map on a screen the whole table sees and touches: which tokens may
//! be moved there, and the checks on a move or a door. The same rules as a
//! player's own phone, except that the screen can't tell who touches it.

use crate::grid::Pos;
use crate::model::{CombatantKind, WallKind};
use crate::view::Viewer;
use crate::World;

/// What a player is told where there is no door (or a secret one).
pub const NO_DOOR: &str = "no door there";
/// And when the DM opens the doors in this game.
pub const DM_OPENS: &str = "ask the DM to open it";

impl World {
    /// A player character the shared screen shows.
    fn on_table(&self, cid: &str) -> bool {
        self.campaign.encounter.find(cid).is_some_and(|c| matches!(c.kind, CombatantKind::Pc { .. }) && c.pos.is_some() && !self.unseen_by(c, &Viewer::Party))
    }

    /// Whether a token may be moved on the shared screen: a player character
    /// shown there, in a game where players move their tokens, and in a
    /// fight only on its own turn.
    pub fn table_moves(&self, cid: &str) -> bool {
        let e = &self.campaign.encounter;
        self.campaign.settings.players_move_tokens && self.on_table(cid) && (!e.active || e.current().is_some_and(|c| c.id == cid))
    }

    /// Walk a token on the shared screen, as far as its player could.
    pub fn table_walk(&mut self, cid: &str, to: Pos) -> Result<u32, String> {
        if !self.table_moves(cid) {
            return Err(if !self.campaign.settings.players_move_tokens { "the DM moves the tokens in this game" } else if self.on_table(cid) { "wait for your turn" } else { "only the players' characters move here" }.into());
        }
        // everyone reads this screen: don't say that someone unseen is there
        let unseen = self.campaign.encounter.combatants.iter().any(|c| c.id != cid && c.pos == Some(to) && self.unseen_by(c, &Viewer::Party));
        self.player_walk(cid, to).map_err(|e| if unseen { "you cannot get there from here".to_string() } else { e })
    }

    /// Open or close the door at a point on the shared screen: a character
    /// shown there has to stand beside it.
    pub fn table_door(&mut self, x: f32, y: f32) -> Result<bool, String> {
        let pcs: Vec<String> = self.campaign.encounter.combatants.iter().filter(|c| self.on_table(&c.id)).map(|c| c.id.clone()).collect();
        let by = pcs.iter().find(|id| self.beside_door(id, x, y)).or(pcs.first()).cloned();
        self.player_door(&by.ok_or("nobody is on the map")?, x, y)
    }

    fn beside_door(&self, cid: &str, x: f32, y: f32) -> bool {
        let Some(i) = self.campaign.map.door_near(x, y, 0.45) else { return false };
        let Some(c) = self.campaign.encounter.find(cid) else { return false };
        let side = self.library.rules.size_squares(&c.size) as f32;
        let at = c.pos.unwrap_or_default();
        let (cx, cy) = (at.x as f32 + side / 2.0, at.y as f32 + side / 2.0);
        let (mx, my) = self.campaign.map.walls[i].mid();
        (cx - mx).abs().max((cy - my).abs()) <= side / 2.0 + 0.6
    }

    /// A player's character opens or closes the door at a point on the map:
    /// one it stands beside, that isn't locked or still a secret.
    pub fn player_door(&mut self, cid: &str, x: f32, y: f32) -> Result<bool, String> {
        if !self.campaign.settings.players_move_tokens {
            return Err(DM_OPENS.into());
        }
        let i = self.campaign.map.door_near(x, y, 0.45).ok_or(NO_DOOR)?;
        let door = &self.campaign.map.walls[i];
        if door.kind == WallKind::SecretDoor && !door.open {
            return Err(NO_DOOR.into());
        }
        if !self.beside_door(cid, x, y) {
            return Err("you are too far from that door".into());
        }
        let open = self.toggle_door(i, false)?;
        self.campaign.log(format!("{} {} a door", self.who_is(cid), if open { "opens" } else { "closes" }));
        Ok(open)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    fn world() -> World {
        let mut w = World::default();
        let mut m = MapState::new("Made-up hall", 12, 3);
        m.cells = vec!["............".replace('.', &tile::FLOOR.to_string()); 3];
        // a door on the far side of square 1, and a secret one further on
        m.walls.push(Wall { x1: 2.0, y1: 0.0, x2: 2.0, y2: 1.0, kind: WallKind::Door, ..Default::default() });
        m.walls.push(Wall { x1: 2.0, y1: 1.0, x2: 2.0, y2: 2.0, kind: WallKind::SecretDoor, ..Default::default() });
        w.campaign.map = m;
        w.campaign.settings.players_move_tokens = true;
        w.campaign.settings.hide_invisible = true;
        for (id, name, x, y) in [("ann", "Ann", 1, 0), ("bo", "Bo", 1, 2)] {
            w.campaign.characters.push(Character::new(id, name));
            w.campaign.encounter.combatants.push(Combatant { id: id.into(), name: name.into(), kind: CombatantKind::Pc { id: id.into() }, hp: 9, hp_max: 9, pos: Some(Pos::new(x, y)), visible: true, ..Default::default() });
        }
        w.campaign.encounter.combatants.push(Combatant { id: "rat".into(), name: "Rat".into(), kind: CombatantKind::Creature { template: "rat".into() }, hp: 1, hp_max: 1, pos: Some(Pos::new(0, 1)), visible: true, ..Default::default() });
        w
    }

    #[test]
    fn the_shared_screen_moves_characters_by_the_phones_rules() {
        let mut w = world();
        // out of a fight, any character; never a creature
        assert!(w.table_moves("ann") && w.table_moves("bo") && !w.table_moves("rat"));
        assert!(w.table_walk("rat", Pos::new(0, 0)).is_err());
        assert_eq!(w.table_walk("bo", Pos::new(1, 1)), Ok(5));
        // in one, only whoever's turn it is, and only so far
        w.campaign.encounter.active = true;
        w.campaign.encounter.turn = 1;
        assert!(!w.table_moves("ann") && w.table_moves("bo"));
        assert_eq!(w.table_walk("ann", Pos::new(0, 0)), Err("wait for your turn".into()));
        assert!(w.table_walk("bo", Pos::new(11, 2)).is_err(), "over 30 feet");
        assert_eq!(w.campaign.encounter.find("bo").unwrap().pos, Some(Pos::new(1, 1)), "and it stays where it was");
        // the DM moves the tokens in this game
        w.campaign.settings.players_move_tokens = false;
        assert!(!w.table_moves("bo") && w.table_walk("bo", Pos::new(1, 2)).is_err());
    }

    #[test]
    fn nothing_unseen_is_given_away_on_the_shared_screen() {
        let mut w = world();
        let shown = |w: &World| w.map_view(&Viewer::Party).tokens.iter().map(|t| t.id.clone()).collect::<Vec<_>>();
        assert_eq!(shown(&w), ["ann", "bo", "rat"]);
        // an invisible character isn't there for anyone, so nobody moves it there
        w.campaign.encounter.find_mut("ann").unwrap().conditions.push("invisible".into());
        w.campaign.encounter.find_mut("rat").unwrap().visible = false;
        assert_eq!(shown(&w), ["bo"]);
        assert!(!w.table_moves("ann"));
        // walking into a hidden creature doesn't say it is there
        let e = w.table_walk("bo", Pos::new(0, 1)).unwrap_err();
        assert!(!e.contains("someone"), "{e}");
        // with the DM's switch off, invisible characters are back
        w.campaign.settings.hide_invisible = false;
        assert!(shown(&w).contains(&"ann".to_string()) && w.table_moves("ann"));
    }

    #[test]
    fn doors_on_the_shared_screen_need_someone_beside_them() {
        let mut w = world();
        assert_eq!(w.table_door(2.0, 0.5), Ok(true), "Ann is beside it");
        assert_eq!(w.table_door(2.0, 0.5), Ok(false));
        assert_eq!(w.table_door(2.0, 1.5), Err(NO_DOOR.into()), "a secret door is just a wall");
        w.campaign.encounter.find_mut("ann").unwrap().pos = Some(Pos::new(8, 0));
        assert_eq!(w.table_door(2.0, 0.5), Err("you are too far from that door".into()));
        w.campaign.encounter.find_mut("ann").unwrap().pos = Some(Pos::new(1, 0));
        w.campaign.map.walls[0].locked = true;
        assert!(w.table_door(2.0, 0.5).is_err());
        assert!(!w.campaign.map.walls[0].open);
    }
}
