//! Which levels have a Keen, as others can't be started.

use std::cell::OnceCell;

use super::maps::AllMaps;
use super::opened::Opened;
use super::program::Program;
use super::tables::tables;
use crate::catalog::Engine;

/// Which levels of Keen 4-6 have a Keen: without one the game shows a black
/// screen and hangs. Keen 1-3 always have one, whom the level only moves to
/// his place.
pub(super) struct Keens<'a> {
    opened: &'a Opened,
    /// Of Keen 4-6 alone.
    maps: Option<AllMaps>,
    /// `None` for a source mod, which has values of its own.
    program: OnceCell<Option<Program>>,
}

impl<'a> Keens<'a> {
    pub fn new(opened: &'a Opened) -> Keens<'a> {
        Keens {
            opened,
            maps: (opened.game.engine == Engine::Galaxy).then(|| opened.maps()),
            program: OnceCell::new(),
        }
    }

    /// The info plane of level `n`.
    fn info(&self, n: u8) -> Option<&[u16]> {
        let (_, map) = self.maps.as_ref()?.get(&n)?;
        map.info(self.opened.game.engine)
    }

    /// Whether he starts in level `n` as in the games' levels.
    pub fn start_in(&self, n: u8) -> bool {
        self.info(n)
            .is_some_and(|info| info.iter().any(|v| matches!(v, 1 | 2)))
    }

    /// Whether level `n` has him in some way, or that can't be told.
    pub fn may_be_in(&self, n: u8) -> bool {
        let Some(info) = self.info(n) else {
            return true;
        };
        let keens = tables(&self.opened.game.id).map_or(&[][..], |t| t.keens);
        if info.iter().any(|v| keens.contains(v)) {
            return true;
        }
        let Some(program) = self.program.get_or_init(|| self.opened.program()) else {
            return true;
        };
        let spawns = program.spawns();
        info.iter().any(|&v| spawns.may_be_keen(v, keens))
    }
}
