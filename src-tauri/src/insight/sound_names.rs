//! What the sounds of Keen 4-6, Keen Dreams and some source mods are for, by
//! number, after the names in their source code (`AUDIOCK4.H` and the like).
//! Those of Keen 1-3 have names in their files.

/// The sounds' ids as in the app's `inside.soundNames`, `-` where the source
/// doesn't tell. `tables`: as [`super::report::Program::tables`].
fn names(tables: &str) -> &'static str {
    match tables {
        "keen4" => {
            "keenwalksnd keenwlk2snd keenjumpsnd keenlandsnd keenfiresnd wormouthBite - \
             pogojumpsnd gotbonussnd ammo drop - wldentersnd lvldonesnd wldblocksnd bumpheadsnd \
             highBounce extramansnd dooropensnd gem plummetsnd switch squish keendiesnd - \
             shothit swim swim2 bounce eaterEats eaterGone councilSaved lickAttack \
             berkeloidAttack statusShow statusHide blub mineExplodes spriteShoots thunder \
             fireballLands dart burp flagSpins flagLands foot slugSlime paddleKeen paddleWall \
             paddleOther paddleLost paddleWon"
        }
        "keen5" => {
            "keenwalksnd keenwlk2snd keenjumpsnd keenlandsnd keenfiresnd mineExplodes \
             slicestarBounces pogojumpsnd gotbonussnd ammo drop - wldentersnd lvldonesnd \
             wldblocksnd bumpheadsnd highBounce extramansnd cardDoor gem plummetsnd switch - \
             keendiesnd - shothit - spirogripGrabs spindredBounces enemyShoots enemyShotHits \
             amptonWalks amptonWalks2 amptonHit statusShow statusHide shelleyExplodes \
             spindredTurns masterAttack masterSparks shikadiAttack teleportsnd shockshundBarks \
             flagSpins flagLands shockballBursts paddleKeen paddleWall paddleOther paddleLost \
             paddleWon - fuseBursts gameoversnd gameOver2 getcardsnd - fuseLanding \
             sparkyCharges spherefulBounces dooropensnd spirogripFlies - elevatorDoor"
        }
        "keen6" => {
            "keenwalksnd keenwlk2snd keenjumpsnd keenlandsnd keenfiresnd gemDrops blorbBounces \
             pogojumpsnd gotbonussnd ammo drop - wldentersnd lvldonesnd wldblocksnd bumpheadsnd \
             - extramansnd dooropensnd gem plummetsnd switch bipSquished keendiesnd \
             bipshipExplodes shothit bobbaJumps bobbaLands - enemyShoots enemyShotHits \
             bobbaShoots - satellite statusShow statusHide gikJumps gikLands orbatrixBounces - \
             - teleportsnd shotBounces flagSpins flagLands questItem paddleKeen paddleWall \
             paddleOther paddleLost paddleWon ceilickAttack slamsnd ropeThrown rocketFlies \
             ceilickLaughs rocketStarts grabbiter stomp flames"
        }
        "kdreams" => {
            "keenwalksnd keenwlk2snd keenjumpsnd keenlandsnd throw - flowerPower gotbonussnd \
             boobusBomb flowered unflowered wldentersnd wakeUp lvldonesnd wldblocksnd \
             bumpheadsnd taterSwings bounce extramansnd dooropensnd bombThrown bombExplodes \
             boobusGone key grapeScreams plummetsnd clicksnd tick"
        }
        "shadowlands" => {
            "keenwalksnd keenwlk2snd keenjumpsnd keenlandsnd keenfiresnd wormouthBite - \
             pogojumpsnd gotbonussnd ammo drop witchDoctorSearches wldentersnd lvldonesnd \
             wldblocksnd bumpheadsnd highBounce extramansnd dooropensnd gem plummetsnd switch \
             squish keendiesnd witchDoctorCharges shothit swim swim2 bounce eaterEats eaterGone \
             councilSaved lickAttack berkeloidAttack statusShow statusHide blub mineExplodes \
             spriteShoots thunder fireballLands dart burp flagSpins flagLands foot slugSlime \
             paddleKeen paddleWall paddleOther paddleLost paddleWon badoingPops stingaruJumps"
        }
        "atroxian" => {
            "keenwalksnd keenwlk2snd keenjumpsnd keenlandsnd keenfiresnd - larvacSlime \
             pogojumpsnd gotbonussnd ammo drop atroxianGrounded wldentersnd lvldonesnd \
             wldblocksnd bumpheadsnd dartfrogJumps extramansnd dooropensnd gem plummetsnd \
             gunclick axosisSquished keendiesnd atroxusBombExplodes shothit atroxusCharges \
             checkpoint krileGuardianThrows growl krileGhostAttack generatorExplodes \
             atroxiteAttack magmineExplodes statusShow statusHide splider atroxusBombDrops \
             hornetAttack axoclawShoots atroxiteStunned dart beetleboneJumps flagSpins \
             flagLands sentryShoots sentryShotHits paddleKeen paddleWall paddleOther paddleLost \
             paddleWon"
        }
        "foray" => {
            "keenwalksnd keenwlk2snd keenjumpsnd keenlandsnd keenfiresnd wormouthBite - \
             pogojumpsnd gotbonussnd ammo drop - wldentersnd lvldonesnd - bumpheadsnd \
             tentacleSwings extramansnd dooropensnd gem plummetsnd clicksnd squish keendiesnd \
             kittenMeows shothit swim swim2 bounce smirkySteals smirkyTeleports councilSaved \
             optiquatLicks berkeloidAttack statusShow statusHide blub kittenExplodes \
             spriteShoots birdLaysEgg fireballLands slugSlime allPoints flagSpins flagLands \
             foot yetiCloud paddleKeen paddleWall paddleOther paddleLost paddleWon - refill - \
             keenStunned roots - - glitch checkpoint - - mummy mummyWraps janitorTalks bird \
             eggCracks fungus"
        }
        "gold" => {
            "- keenScreams keenjumpsnd keenlandsnd throw pogojumpsnd flowerPower gotbonussnd \
             boobusBomb flowered unflowered wldentersnd wakeUp lvldonesnd wldblocksnd \
             bumpheadsnd taterSwings bounce extramansnd dooropensnd bombThrown bombExplodes \
             boobusGone key grapeScreams plummetsnd statusShow statusHide keenwalksnd \
             wldblocksnd"
        }
        _ => "",
    }
}

/// The ids of all `count` sounds; none where there are more or fewer than
/// known, as their numbers may stand for others then.
pub(super) fn ids(tables: &str, count: usize) -> Vec<Option<&'static str>> {
    let ids: Vec<_> = names(tables).split_whitespace().collect();
    if ids.len() != count {
        return Vec::new();
    }
    ids.into_iter()
        .map(|id| (id != "-").then_some(id))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_sounds_by_number() {
        let at = |tables, count, n: usize| ids(tables, count)[n];
        assert_eq!(at("keen4", 52, 42), Some("burp"));
        assert_eq!(at("keen5", 64, 63), Some("elevatorDoor"));
        assert_eq!(at("keen6", 60, 51), Some("ceilickAttack"));
        assert_eq!(at("kdreams", 28, 24), Some("grapeScreams"));
        assert_eq!(at("shadowlands", 54, 53), Some("stingaruJumps"));
        assert_eq!(at("atroxian", 52, 27), Some("checkpoint"));
        assert_eq!(at("foray", 69, 68), Some("fungus"));
        assert_eq!(at("gold", 30, 28), Some("keenwalksnd"));
        // The source has only a number for it.
        assert_eq!(at("keen4", 52, 6), None);
        assert!(ids("keen5", 77).is_empty());
        assert!(ids("keen1", 50).is_empty());
    }

    #[test]
    fn the_app_has_a_name_for_each() {
        let names_of = |json: &str| -> serde_json::Value {
            serde_json::from_str::<serde_json::Value>(json).unwrap()["inside"]["soundNames"].take()
        };
        let locales = [
            names_of(include_str!("../../../src/locales/en.json")),
            names_of(include_str!("../../../src/locales/de.json")),
        ];
        let all = [
            "keen4",
            "keen5",
            "keen6",
            "kdreams",
            "shadowlands",
            "atroxian",
            "foray",
            "gold",
        ];
        for id in all.iter().flat_map(|t| names(t).split_whitespace()) {
            assert!(
                id == "-" || locales.iter().all(|l| l[id].is_string()),
                "{id}"
            );
        }
    }
}
