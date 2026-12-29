//! The player's character: exactly what is saved to disk.
use crate::rules::{ArmorDef, WeaponDef, feature_text};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub const FORMAT: &str = "sheetwright-character";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Experience {
    pub name: String,
    #[serde(rename = "mod")]
    pub bonus: i32,
}
impl Default for Experience {
    fn default() -> Self {
        Self { name: String::new(), bonus: 2 }
    }
}
impl Experience {
    pub fn new(name: &str) -> Self {
        Self { name: name.into(), bonus: 2 }
    }
}

/// Copied from the catalogue so players can rename or homebrew it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Weapon {
    pub name: String,
    #[serde(rename = "trait")]
    pub trait_name: String,
    pub range: String,
    pub damage: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub feature: String,
    /// Catalogue entry that supplies stat bonuses; empty for homebrew.
    pub catalogue: String,
    pub tier: i32,
    pub hands: i32,
    pub attack: i32,
}
impl Default for Weapon {
    fn default() -> Self {
        let s = String::new;
        Self { name: s(), trait_name: s(), range: s(), damage: s(), kind: s(), feature: s(), catalogue: s(), tier: 1, hands: 1, attack: 0 }
    }
}
impl Weapon {
    pub fn is_empty(&self) -> bool {
        self.name.is_empty() && self.damage.is_empty()
    }
}
impl From<&WeaponDef> for Weapon {
    fn from(d: &WeaponDef) -> Self {
        Self {
            name: d.name.clone(),
            trait_name: capitalize(&d.trait_key),
            range: d.range.clone(),
            damage: d.damage.clone(),
            kind: d.kind.clone(),
            feature: feature_text(&d.features),
            catalogue: d.name.clone(),
            tier: d.tier,
            hands: d.hands,
            attack: d.attack,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Armor {
    pub name: String,
    pub feature: String,
    pub catalogue: String,
    pub tier: i32,
    pub score: i32,
    pub major: i32,
    pub severe: i32,
}
impl Default for Armor {
    fn default() -> Self {
        Self { name: String::new(), feature: String::new(), catalogue: String::new(), tier: 1, score: 0, major: 0, severe: 0 }
    }
}
impl Armor {
    pub fn is_empty(&self) -> bool {
        self.name.is_empty() && self.score == 0 && self.major == 0
    }
}
impl From<&ArmorDef> for Armor {
    fn from(d: &ArmorDef) -> Self {
        let (name, feature) = (d.name.clone(), feature_text(&d.features));
        Self { catalogue: name.clone(), name, feature, tier: d.tier, score: d.score, major: d.major, severe: d.severe }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    pub name: String,
    pub text: String,
    pub qty: i32,
}
impl Default for Item {
    fn default() -> Self {
        Self { name: String::new(), text: String::new(), qty: 1 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Card {
    pub name: String,
    pub loadout: bool,
    pub tokens: i32,
    /// Rules text, for homebrew cards only.
    pub text: String,
    /// Homebrew cards: "scene", "rest" or "long" when the card has a limited use.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub limit: String,
    /// Tracker values by tracker name: 1 for used or active, or a count or die value.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub marks: BTreeMap<String, i32>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub notes: BTreeMap<String, String>,
}
impl Default for Card {
    fn default() -> Self {
        Self { name: String::new(), loadout: true, tokens: 0, text: String::new(), limit: String::new(), marks: BTreeMap::new(), notes: BTreeMap::new() }
    }
}
impl Card {
    pub fn new(name: &str) -> Self {
        Self { name: name.into(), ..Self::default() }
    }
    pub fn mark(&self, key: &str) -> i32 {
        self.marks.get(key).copied().unwrap_or(0)
    }
    pub fn set_mark(&mut self, key: &str, value: i32) {
        if value == 0 { self.marks.remove(key); } else { self.marks.insert(key.into(), value); }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tracker {
    pub name: String,
    pub value: i32,
    pub max: i32,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomFeature {
    pub name: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Companion {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub attack: String,
    pub stress_marked: i32,
    pub experiences: Vec<Experience>,
    /// Marked slots, in the order of [`TRAINING`].
    pub training: [i32; 8],
    /// How many Vicious picks went to the damage die; the rest extend range.
    pub vicious_die: i32,
}
pub const LIGHT_IN_THE_DARK: usize = 1;
pub const VICIOUS: usize = 4;
pub const TRAINING: [(&str, &str, i32); 8] = [
    ("Intelligent", "Your companion gains a permanent +1 to an Experience of your choice.", 3),
    ("Light in the Dark", "Gain an additional Hope slot for your character.", 1),
    ("Creature Comfort", "Once per rest, when you give your companion love and attention, gain a Hope or both clear a Stress.", 1),
    ("Armored", "When your companion takes damage, you can mark one of your Armor Slots instead of one of their Stress.", 1),
    ("Vicious", "Increase your companion's damage die or range by one step.", 3),
    ("Resilient", "Your companion gains an additional Stress slot.", 3),
    ("Bonded", "When you mark your last Hit Point, roll d6s equal to your companion's unmarked Stress and mark them. On any 6, clear your last Hit Point.", 1),
    ("Aware", "Your companion gains a permanent +2 bonus to Evasion.", 3),
];
impl Default for Companion {
    fn default() -> Self {
        Self { name: String::new(), kind: String::new(), attack: String::new(), stress_marked: 0, experiences: vec![Experience::default(); 2], training: [0; 8], vicious_die: 0 }
    }
}
impl Companion {
    pub fn evasion(&self) -> i32 {
        10 + 2 * self.training[7]
    }
    pub fn stress_max(&self) -> i32 {
        3 + self.training[5]
    }
    pub fn die(&self) -> &'static str {
        ["d6", "d8", "d10", "d12"][self.vicious_die.clamp(0, 3) as usize]
    }
    pub fn range(&self) -> &'static str {
        ["Melee", "Very Close", "Close", "Far"][(self.training[VICIOUS] - self.vicious_die).clamp(0, 3) as usize]
    }
}

pub const ADVANCES: usize = 10;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Character {
    pub format: String,
    pub version: i32,
    pub id: String,
    pub name: String,
    pub pronouns: String,
    #[serde(rename = "cls")]
    pub class: String,
    pub subclass: String,
    pub ancestry: String,
    /// Second ancestry, for mixed heritage.
    pub ancestry2: String,
    pub community: String,
    pub transformation: String,
    pub level: i32,
    pub traits: [i32; 6],
    pub trait_marked: [bool; 6],
    pub experiences: Vec<Experience>,
    pub hp_marked: i32,
    pub stress_marked: i32,
    pub armor_marked: i32,
    pub hope: i32,
    pub scars: i32,
    pub handfuls: i32,
    pub bags: i32,
    pub chests: i32,
    pub primary: Weapon,
    pub secondary: Weapon,
    pub spare: [Weapon; 2],
    pub armor: Armor,
    pub items: Vec<Item>,
    pub cards: Vec<Card>,
    /// Manual corrections by stat key.
    pub adjust: BTreeMap<String, i32>,
    /// Marked advancement slots for tiers 2, 3 and 4.
    pub advances: [[i32; ADVANCES]; 3],
    /// 1 foundation, 2 specialization, 3 mastery.
    pub subclass_stage: usize,
    pub multiclass: String,
    pub multi_domain: String,
    pub multi_subclass: String,
    /// The build before each level-up, for undoing it.
    pub history: Vec<Value>,
    pub favor: i32,
    pub focus: i32,
    pub unstoppable: i32,
    pub pattern: i32,
    pub rally: bool,
    pub cloaked: bool,
    pub raw_power: bool,
    pub prayer: Vec<i32>,
    /// Marked for Death, Ranger's Focus or Hexed creatures.
    pub target: String,
    pub patron: String,
    pub sphere: String,
    pub stance: String,
    pub beast: String,
    pub stances: Vec<String>,
    pub companion: Companion,
    pub trackers: Vec<Tracker>,
    pub custom: Vec<CustomFeature>,
    pub look: String,
    pub background: String,
    pub connections: String,
    pub notes: String,
    pub answers: [String; 3],
    pub bonds: [String; 3],
}

impl Default for Character {
    fn default() -> Self {
        let s = String::new;
        Self {
            format: FORMAT.into(), version: 1, id: s(), name: s(), pronouns: s(), class: s(), subclass: s(), ancestry: s(), ancestry2: s(),
            community: s(), transformation: s(), level: 1, traits: [0; 6], trait_marked: [false; 6], experiences: vec![], hp_marked: 0,
            stress_marked: 0, armor_marked: 0, hope: 2, scars: 0, handfuls: 1, bags: 0, chests: 0, primary: Weapon::default(),
            secondary: Weapon::default(), spare: Default::default(), armor: Armor::default(), items: vec![], cards: vec![],
            adjust: BTreeMap::new(), advances: [[0; ADVANCES]; 3], subclass_stage: 1, multiclass: s(), multi_domain: s(), multi_subclass: s(),
            history: vec![], favor: 3, focus: 0, unstoppable: 0, pattern: 0, rally: false, cloaked: false, raw_power: false, prayer: vec![],
            target: s(), patron: s(), sphere: s(), stance: s(), beast: s(), stances: vec![], companion: Companion::default(), trackers: vec![],
            custom: vec![], look: s(), background: s(), connections: s(), notes: s(), answers: Default::default(), bonds: Default::default(),
        }
    }
}

impl Character {
    /// Reads a saved character. Missing fields get their defaults; foreign files are refused.
    pub fn from_json(text: &str) -> Result<Self, String> {
        let value: Value = serde_json::from_str(text).map_err(|e| format!("The file is damaged ({e})."))?;
        Self::from_value(value)
    }
    pub fn from_value(value: Value) -> Result<Self, String> {
        if value.get("format").and_then(Value::as_str) != Some(FORMAT) {
            return Err("This file is not a Sheetwright character.".into());
        }
        let mut c: Self = serde_json::from_value(value).map_err(|e| format!("The file is damaged ({e})."))?;
        c.level = c.level.clamp(1, 10);
        c.subclass_stage = c.subclass_stage.clamp(1, 3);
        c.scars = c.scars.clamp(0, 6);
        if c.companion.experiences.len() < 2 {
            c.companion.experiences.resize_with(2, Experience::default);
        }
        Ok(c)
    }
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("a character always serialises")
    }
    pub fn tier(&self) -> i32 {
        tier_of(self.level)
    }
    /// True for the main class and a multiclass.
    pub fn is(&self, class: &str) -> bool {
        self.class == class || self.multiclass == class
    }
    pub fn has_sub(&self, subclass: &str) -> bool {
        self.subclass == subclass || self.multi_subclass == subclass
    }
    pub fn heritage(&self) -> String {
        let mut s = self.ancestry.clone();
        if !self.ancestry2.is_empty() { s += &format!(" / {}", self.ancestry2); }
        if !self.community.is_empty() { s = format!("{} {s}", self.community); }
        if !self.transformation.is_empty() { s += &format!(", {}", self.transformation); }
        s
    }
    /// Cards that count against the loadout limit. Notorious says it doesn't.
    pub fn loadout_used(&self) -> i32 {
        self.cards.iter().filter(|k| k.loadout && k.name != "Notorious").count() as i32
    }
}

pub fn tier_of(level: i32) -> i32 {
    match level { ..2 => 1, 2..5 => 2, 5..8 => 3, _ => 4 }
}
pub fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map_or(String::new(), |c| c.to_uppercase().collect::<String>() + chars.as_str())
}
