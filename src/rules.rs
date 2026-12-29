//! Read-only game content, parsed once at start-up from the embedded JSON files.
use crate::trackers::TrackerDef;
use serde::Deserialize;
use std::collections::HashMap;

pub const TRAITS: [&str; 6] = ["Agility", "Strength", "Finesse", "Instinct", "Presence", "Knowledge"];
pub const TRAIT_KEYS: [&str; 6] = ["agility", "strength", "finesse", "instinct", "presence", "knowledge"];
pub const TRAIT_VERBS: [[&str; 3]; 6] = [
    ["Sprint", "Leap", "Maneuver"],
    ["Lift", "Smash", "Grapple"],
    ["Control", "Hide", "Tinker"],
    ["Perceive", "Sense", "Navigate"],
    ["Charm", "Perform", "Deceive"],
    ["Recall", "Analyze", "Comprehend"],
];
pub const STRENGTH: usize = 1;
pub const INSTINCT: usize = 3;
pub const PRESENCE: usize = 4;
pub const KNOWLEDGE: usize = 5;

/// Finds a trait by name, in any letter case.
pub fn trait_index(name: &str) -> Option<usize> {
    TRAITS.iter().position(|t| t.eq_ignore_ascii_case(name))
}

/// One change to a derived number, such as "+1 Evasion" or "+Proficiency to thresholds".
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Bonus {
    /// evasion, armor, major, severe, hp, stress, proficiency, loadout, damage, noArmorSlots or a trait key
    pub stat: String,
    pub add: i32,
    /// Optional scaling variable (proficiency, tier, itemTier, ...), multiplied by `mul`.
    pub per: String,
    pub mul: i32,
    /// Optional condition (hope2, unarmed, armored, touched).
    pub when: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Feature {
    pub name: String,
    pub text: String,
    #[serde(default)]
    pub bonus: Vec<Bonus>,
}

/// Everything in the catalogue that can be looked up by name.
pub trait Named {
    fn name(&self) -> &str;
    /// "hf" for Hope & Fear, otherwise "core".
    fn source(&self) -> &str {
        "core"
    }
}
macro_rules! named {
    ($($t:ty),*) => { $(impl Named for $t {
        fn name(&self) -> &str { &self.name }
        fn source(&self) -> &str { &self.source }
    })* };
}
named!(ClassDef, SubclassDef, HeritageDef, CardDef, WeaponDef, ArmorDef, ItemDef, BeastDef);

pub fn find<'a, T: Named>(list: &'a [T], name: &str) -> Option<&'a T> {
    list.iter().find(|e| e.name() == name)
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Suggested {
    pub traits: HashMap<String, i32>,
    pub primary: String,
    pub secondary: String,
    pub armor: String,
}
impl Suggested {
    pub fn trait_values(&self) -> [i32; 6] {
        TRAIT_KEYS.map(|k| self.traits.get(k).copied().unwrap_or(0))
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClassDef {
    pub name: String,
    pub source: String,
    pub text: String,
    pub domains: [String; 2],
    pub hp: i32,
    pub evasion: i32,
    pub hope: Feature,
    pub features: Vec<Feature>,
    pub suggested: Suggested,
    pub take: Vec<String>,
    pub choice_a: Vec<String>,
    pub choice_b: Vec<String>,
    pub questions: Vec<String>,
    pub connections: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct SubclassDef {
    pub name: String,
    pub source: String,
    pub text: String,
    pub class: String,
    pub spellcast: String,
    pub foundation: Vec<Feature>,
    pub specialization: Vec<Feature>,
    pub mastery: Vec<Feature>,
}
impl SubclassDef {
    pub fn stages(&self) -> [(&'static str, &[Feature]); 3] {
        [("foundation", &self.foundation), ("specialization", &self.specialization), ("mastery", &self.mastery)]
    }
    pub fn spellcast(&self) -> Option<usize> {
        trait_index(&self.spellcast)
    }
}

#[derive(Debug, Deserialize)]
pub struct HeritageDef {
    pub name: String,
    pub source: String,
    pub features: Vec<Feature>,
    #[serde(default)]
    pub questions: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct CardDef {
    pub name: String,
    pub source: String,
    pub text: String,
    pub domain: String,
    #[serde(rename = "type")]
    pub kind: String,
    /// 0 marks a homebrew card.
    pub level: i32,
    pub recall: i32,
    pub bonus: Vec<Bonus>,
    #[serde(skip)]
    pub trackers: Vec<TrackerDef>,
}

#[derive(Debug, Deserialize)]
pub struct WeaponDef {
    pub name: String,
    pub source: String,
    pub tier: i32,
    pub secondary: bool,
    #[serde(rename = "trait")]
    pub trait_key: String,
    pub range: String,
    pub damage: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub hands: i32,
    #[serde(default)]
    pub attack: i32,
    pub features: Vec<Feature>,
    #[serde(default)]
    pub bonus: Vec<Bonus>,
}

#[derive(Debug, Deserialize)]
pub struct ArmorDef {
    pub name: String,
    pub source: String,
    pub tier: i32,
    pub score: i32,
    pub major: i32,
    pub severe: i32,
    pub features: Vec<Feature>,
    #[serde(default)]
    pub bonus: Vec<Bonus>,
}

#[derive(Debug, Deserialize)]
pub struct ItemDef {
    pub name: String,
    pub source: String,
    pub text: String,
    pub kind: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BeastDef {
    pub name: String,
    pub source: String,
    pub tier: i32,
    pub examples: String,
    #[serde(rename = "trait")]
    pub trait_key: String,
    pub trait_bonus: i32,
    pub evasion: i32,
    pub attack: String,
    pub advantage: Vec<String>,
    pub features: Vec<Feature>,
}
impl BeastDef {
    /// The dice in an attack such as "Melee, Agility, d8+2 phy".
    pub fn damage(&self) -> Option<&str> {
        let last = self.attack.rsplit_once(", ")?.1;
        Some(last.rsplit_once(' ')?.0)
    }
}

#[derive(Debug, Deserialize)]
pub struct StanceDef {
    pub name: String,
    pub text: String,
    pub tier: i32,
}

#[derive(Debug, Deserialize)]
pub struct Rules {
    pub notice: String,
    pub classes: Vec<ClassDef>,
    pub subclasses: Vec<SubclassDef>,
    pub ancestries: Vec<HeritageDef>,
    pub communities: Vec<HeritageDef>,
    pub transformations: Vec<HeritageDef>,
    pub cards: Vec<CardDef>,
    pub weapons: Vec<WeaponDef>,
    pub armors: Vec<ArmorDef>,
    pub items: Vec<ItemDef>,
    #[serde(rename = "beastforms")]
    pub beasts: Vec<BeastDef>,
    pub stances: Vec<StanceDef>,
}

impl Rules {
    /// Parses the content compiled into the program. It lives as long as the program does.
    pub fn embedded() -> &'static Rules {
        static RULES: std::sync::LazyLock<Rules> = std::sync::LazyLock::new(|| {
            let mut rules: Rules = serde_json::from_str(include_str!("../data/rules.json")).expect("rules.json is valid");
            let mut trackers: HashMap<String, Vec<TrackerDef>> =
                serde_json::from_str(include_str!("../data/card_trackers.json")).expect("card_trackers.json is valid");
            for card in &mut rules.cards {
                card.trackers = trackers.remove(&card.name).unwrap_or_default();
            }
            assert!(trackers.is_empty(), "trackers for unknown cards: {:?}", trackers.keys());
            rules
        });
        &RULES
    }
    pub fn class(&self, name: &str) -> Option<&ClassDef> {
        find(&self.classes, name)
    }
    pub fn subclass(&self, name: &str) -> Option<&SubclassDef> {
        find(&self.subclasses, name)
    }
    pub fn card(&self, name: &str) -> Option<&CardDef> {
        find(&self.cards, name)
    }
}

/// Joins features into rich text: a bold name, then what it does.
pub fn feature_text<'a>(features: impl IntoIterator<Item = &'a Feature>) -> String {
    let lines: Vec<_> = features.into_iter().map(|f| format!("\x02{}:\x02 {}", f.name, f.text)).collect();
    lines.join("\n")
}
