//! The conditions of the rules: what being blinded, poisoned, prone or stunned does to a
//! creature's rolls and turns. A condition is kept by name; what it means is here.

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Condition {
    Blinded,
    Charmed,
    Deafened,
    Frightened,
    Grappled,
    Incapacitated,
    Invisible,
    Paralyzed,
    Petrified,
    Poisoned,
    Prone,
    Restrained,
    Stunned,
    Unconscious,
}

impl Condition {
    pub const ALL: [Condition; 14] = [
        Condition::Blinded,
        Condition::Charmed,
        Condition::Deafened,
        Condition::Frightened,
        Condition::Grappled,
        Condition::Incapacitated,
        Condition::Invisible,
        Condition::Paralyzed,
        Condition::Petrified,
        Condition::Poisoned,
        Condition::Prone,
        Condition::Restrained,
        Condition::Stunned,
        Condition::Unconscious,
    ];

    /// The word the master and the saves use for it.
    pub fn index(self) -> &'static str {
        match self {
            Condition::Blinded => "blinded",
            Condition::Charmed => "charmed",
            Condition::Deafened => "deafened",
            Condition::Frightened => "frightened",
            Condition::Grappled => "grappled",
            Condition::Incapacitated => "incapacitated",
            Condition::Invisible => "invisible",
            Condition::Paralyzed => "paralyzed",
            Condition::Petrified => "petrified",
            Condition::Poisoned => "poisoned",
            Condition::Prone => "prone",
            Condition::Restrained => "restrained",
            Condition::Stunned => "stunned",
            Condition::Unconscious => "unconscious",
        }
    }

    /// Reads a condition however it was written: its own word, a near form, or in Russian.
    pub fn parse(text: &str) -> Option<Self> {
        let word = text.trim().to_lowercase();
        let word = word.as_str();
        let found = match word {
            "blinded" | "blind" | "ослеплён" | "ослеплен" | "слепой" => Condition::Blinded,
            "charmed" | "очарован" | "очарованный" => Condition::Charmed,
            "deafened" | "deaf" | "оглохший" | "оглушён звуком" => Condition::Deafened,
            "frightened" | "afraid" | "scared" | "напуган" | "испуган" => Condition::Frightened,
            "grappled" | "схвачен" | "в захвате" => Condition::Grappled,
            "incapacitated" | "недееспособен" | "беспомощен" => Condition::Incapacitated,
            "invisible" | "невидим" | "невидимый" => Condition::Invisible,
            "paralyzed" | "paralysed" | "парализован" => Condition::Paralyzed,
            "petrified" | "окаменел" | "окаменевший" => Condition::Petrified,
            "poisoned" | "отравлен" | "отравленный" => Condition::Poisoned,
            "prone" | "лежит" | "сбит с ног" | "лежащий" => Condition::Prone,
            "restrained" | "bound" | "опутан" | "связан" | "обездвижен" => Condition::Restrained,
            "stunned" | "оглушён" | "оглушен" | "ошеломлён" => Condition::Stunned,
            "unconscious" | "asleep" | "без сознания" | "спит" => Condition::Unconscious,
            _ => return None,
        };
        Some(found)
    }

    /// It cannot move from its place.
    pub fn holds(self) -> bool {
        matches!(self, Condition::Grappled | Condition::Restrained | Condition::Paralyzed | Condition::Petrified | Condition::Stunned | Condition::Unconscious)
    }

    /// It can take no actions.
    pub fn incapacitates(self) -> bool {
        matches!(self, Condition::Incapacitated | Condition::Paralyzed | Condition::Petrified | Condition::Stunned | Condition::Unconscious)
    }

    /// Its own attacks have disadvantage.
    pub fn hinders_attacks(self) -> bool {
        matches!(self, Condition::Blinded | Condition::Frightened | Condition::Poisoned | Condition::Prone | Condition::Restrained)
    }

    /// Attacks against it have advantage (for prone, only from beside it).
    pub fn exposes(self) -> bool {
        matches!(self, Condition::Blinded | Condition::Paralyzed | Condition::Petrified | Condition::Restrained | Condition::Stunned | Condition::Unconscious)
    }

    /// A hit from beside it is a critical hit.
    pub fn helpless(self) -> bool {
        matches!(self, Condition::Paralyzed | Condition::Unconscious)
    }

    /// Its ability checks have disadvantage.
    pub fn hinders_checks(self) -> bool {
        matches!(self, Condition::Frightened | Condition::Poisoned)
    }

    /// It fails Strength and Dexterity saving throws without a roll.
    pub fn fails_body_saves(self) -> bool {
        matches!(self, Condition::Paralyzed | Condition::Petrified | Condition::Stunned | Condition::Unconscious)
    }
}

/// How a creature's conditions and weariness change a roll it makes or one made against it.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Bearing {
    pub advantage: bool,
    pub disadvantage: bool,
    /// The roll fails whatever the die says.
    pub fails: bool,
}

/// What the conditions do to an ability check (`save` false) or a saving throw of `ability`
/// (its index into the six: 0 Strength, 1 Dexterity …), with `exhaustion` levels of weariness.
pub fn bearing(conditions: &[Condition], exhaustion: u8, ability: usize, save: bool) -> Bearing {
    let mut b = Bearing::default();
    if save {
        b.fails = ability <= 1 && conditions.iter().any(|c| c.fails_body_saves());
        b.disadvantage = (ability == 1 && conditions.contains(&Condition::Restrained)) || exhaustion >= 3;
    } else {
        b.disadvantage = conditions.iter().any(|c| c.hinders_checks()) || exhaustion >= 1;
    }
    b
}

/// Speed after weariness: halved from the second level, none from the fifth.
pub fn wearied_speed(speed: u32, exhaustion: u8) -> u32 {
    match exhaustion {
        0 | 1 => speed,
        2..=4 => speed / 2,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_condition_reads_back_from_its_own_word() {
        for c in Condition::ALL {
            assert_eq!(Condition::parse(c.index()), Some(c));
        }
        assert_eq!(Condition::parse("Отравлен"), Some(Condition::Poisoned));
        assert_eq!(Condition::parse("cursed"), None);
    }

    #[test]
    fn a_stunned_creature_fails_dexterity_saves_and_a_poisoned_one_checks_worse() {
        assert!(bearing(&[Condition::Stunned], 0, 1, true).fails);
        assert!(!bearing(&[Condition::Stunned], 0, 4, true).fails);
        assert!(bearing(&[Condition::Poisoned], 0, 0, false).disadvantage);
        assert!(bearing(&[], 3, 2, true).disadvantage);
        assert_eq!(wearied_speed(30, 2), 15);
    }
}
