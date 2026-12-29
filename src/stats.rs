//! Every number on the sheet that follows from the rules, with where it comes from.
use crate::character::{Character, LIGHT_IN_THE_DARK};
use crate::level::Advance;
use crate::rules::{Bonus, Feature, PRESENCE, Rules, STRENGTH, TRAIT_KEYS, find, trait_index};
use crate::trackers;
use std::collections::HashMap;

#[derive(Clone, Debug, Default)]
pub struct Stat {
    pub value: i32,
    pub parts: Vec<(String, i32)>,
}
impl Stat {
    fn add(&mut self, why: &str, n: i32) {
        if n != 0 {
            self.value += n;
            self.parts.push((why.into(), n));
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Derived {
    pub traits: [Stat; 6],
    pub evasion: Stat,
    pub armor: Stat,
    pub major: Stat,
    pub severe: Stat,
    pub hp: Stat,
    pub stress: Stat,
    pub hope: Stat,
    pub proficiency: Stat,
    pub loadout: Stat,
    /// A flat bonus to every damage roll, e.g. from Frenzy.
    pub damage: Stat,
    /// Set while something stops you using Armor Slots.
    pub armor_blocked: bool,
    /// The trait used for Spellcast Rolls, if the character has one.
    pub spellcast: Option<usize>,
    pub combo: &'static str,
}
impl Derived {
    /// The Spellcast trait's value, never below zero, for "a number of ... equal to your Spellcast trait".
    pub fn spell_count(&self) -> i32 {
        self.spellcast.map_or(0, |t| self.traits[t].value.max(0))
    }
    /// Hit Points to mark for this much damage: 0 to 3.
    pub fn severity(&self, damage: i32) -> i32 {
        if damage <= 0 { 0 } else if damage >= self.severe.value { 3 } else if damage >= self.major.value { 2 } else { 1 }
    }
}

/// Class, subclass and heritage features the character currently has, with their origin.
pub fn active_features<'r>(rules: &'r Rules, c: &Character) -> Vec<(&'r Feature, String)> {
    let mut out = Vec::new();
    let mut class = |name: &str, sub: &str, stages: usize, main: bool| {
        if let Some(d) = rules.class(name) {
            if main { out.push((&d.hope, format!("{} Hope feature", d.name))); } // multiclassing never grants it
            out.extend(d.features.iter().map(|f| (f, d.name.clone())));
        }
        if let Some(s) = rules.subclass(sub) {
            for (stage, features) in s.stages().into_iter().take(stages) {
                out.extend(features.iter().map(|f| (f, format!("{} {stage}", s.name))));
            }
        }
    };
    class(&c.class, &c.subclass, c.subclass_stage, true);
    if !c.multiclass.is_empty() { class(&c.multiclass, &c.multi_subclass, 1, false); }
    // Mixed ancestry: the first feature of one, the second of the other.
    if let Some(a) = find(&rules.ancestries, &c.ancestry) {
        let take = if c.ancestry2.is_empty() { usize::MAX } else { 1 };
        out.extend(a.features.iter().take(take).map(|f| (f, a.name.clone())));
        if let Some(b) = find(&rules.ancestries, &c.ancestry2) {
            out.extend(b.features.iter().skip(1).map(|f| (f, b.name.clone())));
        }
    }
    for h in [find(&rules.communities, &c.community), find(&rules.transformations, &c.transformation)].into_iter().flatten() {
        out.extend(h.features.iter().map(|f| (f, h.name.clone())));
    }
    out
}

/// A bonus together with what grants it.
struct Source<'a> {
    name: &'a str,
    bonus: &'a Bonus,
    item_tier: i32,
    /// For "-Touched" cards: whether four cards of the domain are in the loadout.
    touched: bool,
}

pub fn derive(rules: &Rules, c: &Character) -> Derived {
    let mut d = Derived::default();
    let tier = c.tier();

    let mut sources: Vec<Source> = Vec::new();
    let features = active_features(rules, c);
    for (f, _) in &features {
        sources.extend(f.bonus.iter().map(|bonus| Source { name: &f.name, bonus, item_tier: 0, touched: false }));
    }
    let mut in_domain: HashMap<&str, i32> = HashMap::new();
    let loadout = || c.cards.iter().filter(|k| k.loadout).filter_map(|k| rules.card(&k.name));
    for card in loadout() {
        *in_domain.entry(&card.domain).or_default() += 1;
    }
    for card in loadout() {
        let touched = in_domain[card.domain.as_str()] >= 4;
        sources.extend(card.bonus.iter().map(|bonus| Source { name: &card.name, bonus, item_tier: 0, touched }));
    }
    for card in &c.cards {
        if let Some(def) = rules.card(&card.name) {
            let active = trackers::active_bonuses(def, card);
            sources.extend(active.into_iter().map(|bonus| Source { name: &def.name, bonus, item_tier: 0, touched: false }));
        }
    }
    for w in [&c.primary, &c.secondary] {
        if let Some(def) = find(&rules.weapons, &w.catalogue) {
            sources.extend(def.bonus.iter().map(|bonus| Source { name: &w.name, bonus, item_tier: def.tier, touched: false }));
        }
    }
    if let Some(def) = find(&rules.armors, &c.armor.catalogue) {
        sources.extend(def.bonus.iter().map(|bonus| Source { name: &c.armor.name, bonus, item_tier: def.tier, touched: false }));
    }

    // With two Spellcast traits (multiclass), use the better one.
    for sub in [&c.subclass, &c.multi_subclass] {
        if let Some(t) = rules.subclass(sub).and_then(|s| s.spellcast()) && d.spellcast.is_none_or(|old| c.traits[t] > c.traits[old]) {
            d.spellcast = Some(t);
        }
    }

    let counted: Vec<_> = trackers::counted(rules, c).collect();
    let unarmed = c.primary.is_empty() && c.secondary.is_empty() && c.beast.is_empty();
    // Adds everything that changes `key`. Reads `d`, so fill what others scale with first.
    let fill = |d: &Derived, key: &str, stat: &mut Stat| {
        for s in sources.iter().filter(|s| s.bonus.stat == key) {
            let applies = match s.bonus.when.as_str() {
                "hope2" => c.hope >= 2,
                "armored" => !c.armor.is_empty(),
                "touched" => s.touched,
                "unarmed" => unarmed,
                _ => true,
            };
            if !applies { continue; }
            let agility = d.traits[0].value;
            let scale = match s.bonus.per.as_str() {
                "proficiency" => d.proficiency.value,
                "tier" => tier,
                "itemTier" => s.item_tier,
                "spellcast" => d.spellcast.map_or(0, |t| d.traits[t].value),
                "presence" => d.traits[PRESENCE].value,
                "halfAgility" => if agility > 0 { (agility + 1) / 2 } else { agility / 2 },
                "markedStress" => c.stress_marked,
                _ => 0,
            };
            stat.add(s.name, s.bonus.add + s.bonus.mul * scale);
        }
        for (card, _, n) in counted.iter().filter(|(_, stat, _)| *stat == key) { stat.add(card, *n); }
        if let Some(&n) = c.adjust.get(key) { stat.add("Manual adjustment", n); }
    };
    macro_rules! fill { ($stat:ident) => {{
        let mut stat = std::mem::take(&mut d.$stat);
        fill(&d, stringify!($stat), &mut stat);
        d.$stat = stat;
    }}; }
    let advanced = |a: Advance| c.advances.iter().map(|t| t[a as usize]).sum::<i32>();

    for (i, key) in TRAIT_KEYS.iter().enumerate() {
        let mut stat = Stat::default();
        stat.add("Base", c.traits[i]);
        fill(&d, key, &mut stat);
        d.traits[i] = stat;
    }
    // "Make your Presence equal to your Spellcast trait."
    if let Some(s) = sources.iter().find(|s| s.bonus.per == "spellcastOverPresence") {
        let spell = d.spellcast.map_or(0, |t| d.traits[t].value);
        let change = spell - d.traits[PRESENCE].value;
        d.traits[PRESENCE].add(s.name, change);
    }

    d.proficiency.add("Base", 1);
    d.proficiency.add("Tier achievements", tier - 1);
    d.proficiency.add("Advancements", advanced(Advance::Proficiency) / 2);
    fill!(proficiency);

    let class = rules.class(&c.class);
    d.evasion.add(&c.class, class.map_or(10, |k| k.evasion));
    d.evasion.add("Advancements", advanced(Advance::Evasion));
    fill!(evasion);
    d.hp.add(&c.class, class.map_or(6, |k| k.hp));
    d.hp.add("Advancements", advanced(Advance::Hp));
    fill!(hp);
    d.stress.add("Base", 6);
    d.stress.add("Advancements", advanced(Advance::Stress));
    fill!(stress);
    d.hope.add("Base", 6);
    d.hope.add("Scars", -c.scars);
    if c.has_sub("Beastbound") { d.hope.add("Light in the Dark", c.companion.training[LIGHT_IN_THE_DARK]); }
    fill!(hope);
    d.loadout.add("Base", 5);
    fill!(loadout);
    fill!(damage);
    d.armor_blocked = sources.iter().any(|s| s.bonus.stat == "noArmorSlots");

    if !c.armor.is_empty() {
        let a = &c.armor;
        d.armor.add(&a.name, a.score);
        d.major.add(&a.name, a.major);
        d.severe.add(&a.name, a.severe);
        d.major.add("Level", c.level);
        d.severe.add("Level", c.level);
    } else if loadout().any(|k| k.name == "Bare Bones") {
        let (major, severe) = [(9, 19), (11, 24), (13, 31), (15, 38)][tier as usize - 1];
        d.armor.add("Bare Bones", 3 + d.traits[STRENGTH].value);
        d.major.add("Bare Bones", major);
        d.severe.add("Bare Bones", severe);
        d.major.add("Level", c.level);
        d.severe.add("Level", c.level);
    } else {
        d.major.add("Unarmored (level)", c.level);
        d.severe.add("Unarmored (2 × level)", 2 * c.level);
    }
    fill!(armor);
    fill!(major);
    fill!(severe);

    if c.has_sub("Martial Artist") {
        match c.stance.as_str() {
            "Aggressive" => d.evasion.add("Aggressive stance", -1),
            "Anchored" => {
                d.major.add("Anchored stance", 2);
                d.severe.add("Anchored stance", 2);
            }
            _ => {}
        }
    }
    if let Some(b) = find(&rules.beasts, &c.beast) {
        d.evasion.add(&b.name, b.evasion);
        if let Some(t) = trait_index(&b.trait_key) { d.traits[t].add(&b.name, b.trait_bonus); }
    }

    d.armor.value = d.armor.value.clamp(0, 12);
    d.hp.value = d.hp.value.clamp(1, 12);
    d.stress.value = d.stress.value.clamp(1, 12);
    d.hope.value = d.hope.value.max(0);
    d.proficiency.value = d.proficiency.value.clamp(1, 6);
    d.combo = ["d4", "d6", "d8", "d10"][advanced(Advance::Combo).clamp(0, 3) as usize];
    d
}
