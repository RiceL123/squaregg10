//! Which skin the player has chosen. Saved between visits.

use bevy::{
    prelude::*,
    settings::{ReflectSettingsGroup, SettingsGroup},
};

use crate::{
    own_skin::OwnSkin,
    skins::{Skin, SKINS},
};

/// What the skin that the player makes is saved as.
pub const OWN: &str = "own";

#[derive(Resource, SettingsGroup, Reflect, Clone, PartialEq, Debug)]
#[reflect(Resource, SettingsGroup, Default)]
pub struct SkinChoice {
    pub id: String,
    /// Also kept while another one is chosen.
    pub own: OwnSkin,
}

impl Default for SkinChoice {
    fn default() -> Self {
        Self {
            id: SKINS[0].id.to_string(),
            own: OwnSkin::default(),
        }
    }
}

/// What to paint the eggs with.
#[derive(Clone, Copy)]
pub enum Look {
    BuiltIn(&'static Skin),
    Own(OwnSkin),
}

impl SkinChoice {
    pub fn look(&self) -> Look {
        match find_skin(&self.id) {
            Some(skin) => Look::BuiltIn(skin),
            None if self.id == OWN => Look::Own(self.own),
            // from a version of the game that had other ones
            None => Look::BuiltIn(&SKINS[0]),
        }
    }
}

impl Look {
    pub fn id(self) -> &'static str {
        match self {
            Look::BuiltIn(skin) => skin.id,
            Look::Own(_) => OWN,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Look::BuiltIn(skin) => skin.name,
            Look::Own(_) => "Your own",
        }
    }
}

pub fn find_skin(id: &str) -> Option<&'static Skin> {
    SKINS.iter().find(|skin| skin.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_skins_look_natural() {
        assert_eq!(SkinChoice::default().look().id(), "natural");

        let choice = |id: &str| SkinChoice {
            id: id.to_string(),
            ..default()
        };
        assert_eq!(choice("scrambled").look().id(), "natural");
        assert_eq!(choice(OWN).look().id(), OWN);
        for skin in &SKINS {
            assert_eq!(choice(skin.id).look().id(), skin.id);
        }
    }

    #[test]
    fn every_skin_has_an_id_of_its_own() {
        let mut ids: Vec<&str> = SKINS.iter().map(|skin| skin.id).collect();
        ids.push(OWN);
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), SKINS.len() + 1);
    }
}
