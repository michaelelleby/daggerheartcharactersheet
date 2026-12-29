//! Level-up rules: which advancements are open, whether a plan is legal, applying and undoing it.
use crate::character::{Card, Character, Experience, tier_of};
use crate::rules::{CardDef, Rules};
use crate::stats::derive;
use serde_json::{Map, Value};

/// The discriminants index `Character::advances` and are part of the save format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Advance {
    Traits, Hp, Stress, Experience, Card, Evasion, Subclass, Proficiency, Multiclass, Combo,
}
impl Advance {
    pub const ALL: [Self; 10] = [
        Self::Traits, Self::Hp, Self::Stress, Self::Experience, Self::Card, Self::Evasion, Self::Subclass, Self::Proficiency, Self::Multiclass, Self::Combo,
    ];
    pub fn text(self) -> &'static str {
        match self {
            Self::Traits => "Gain +1 to two unmarked traits and mark them",
            Self::Hp => "Add a Hit Point slot",
            Self::Stress => "Add a Stress slot",
            Self::Experience => "Gain +1 to two Experiences",
            Self::Card => "Take an additional domain card",
            Self::Evasion => "Gain +1 Evasion",
            Self::Subclass => "Take an upgraded subclass card",
            Self::Proficiency => "Increase Proficiency by 1",
            Self::Multiclass => "Multiclass",
            Self::Combo => "Increase the Combo Die by one step",
        }
    }
    /// How many of the two choices it uses, which is also how many slots it marks.
    pub fn cost(self) -> i32 {
        if matches!(self, Self::Proficiency | Self::Multiclass) { 2 } else { 1 }
    }
    /// Slots in this tier, 0 when it isn't offered.
    pub fn slots(self, c: &Character, tier: i32) -> i32 {
        match self {
            Self::Traits => 3,
            Self::Hp | Self::Stress => 2,
            Self::Experience | Self::Card | Self::Evasion => 1,
            Self::Subclass => i32::from(tier >= 3),
            Self::Proficiency | Self::Multiclass => if tier >= 3 { 2 } else { 0 },
            Self::Combo => i32::from(c.is("Brawler")),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Pick {
    pub tier: i32,
    pub kind: Advance,
    /// The two traits or Experiences to raise.
    pub pair: [Option<usize>; 2],
    pub card: String,
    pub class: String,
    pub domain: String,
    pub sub: String,
}
impl Pick {
    pub fn new(tier: i32, kind: Advance) -> Self {
        Self { tier, kind, pair: [None; 2], card: String::new(), class: String::new(), domain: String::new(), sub: String::new() }
    }
    /// The highest card level this advancement can take.
    pub fn card_cap(&self) -> i32 {
        match self.tier { 2 => 4, 3 => 7, _ => 10 }
    }
    /// Selects or deselects one of the pair.
    pub fn toggle(&mut self, i: usize) {
        if let Some(slot) = self.pair.iter_mut().find(|s| **s == Some(i)) {
            *slot = None;
        } else if self.pair[0].is_none() {
            self.pair[0] = Some(i);
        } else {
            self.pair[1] = Some(i);
        }
    }
    fn both(&self) -> Option<[usize; 2]> {
        match self.pair { [Some(a), Some(b)] if a != b => Some([a, b]), _ => None }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub picks: Vec<Pick>,
    /// At levels 2, 5 and 8.
    pub new_experience: String,
    /// The card every level grants.
    pub card: String,
    /// An optional exchange of one card for another.
    pub swap_out: String,
    pub swap_in: String,
}

/// Levels that start a new tier.
pub fn is_achievement(level: i32) -> bool {
    matches!(level, 2 | 5 | 8)
}
/// Levels that clear the marks on traits.
pub fn clears_traits(level: i32) -> bool {
    matches!(level, 5 | 8)
}

/// Why an advancement can't be chosen now, or `Ok`. `taken` are the picks already made in this plan.
pub fn check(c: &Character, level: i32, tier: i32, kind: Advance, taken: &[Pick]) -> Result<(), &'static str> {
    if tier > tier_of(level) { return Err("Not available until a later tier."); }
    let marked = |k: Advance| c.advances[tier as usize - 2][k as usize];
    let here = |k: Advance| taken.iter().filter(|p| p.kind == k && p.tier == tier).count() as i32;
    let total = |k: Advance| taken.iter().filter(|p| p.kind == k).count();
    let spent: i32 = taken.iter().map(|p| p.kind.cost()).sum();

    if marked(kind) + (here(kind) + 1) * kind.cost() > kind.slots(c, tier) { return Err("All slots are marked."); }
    if spent + kind.cost() > 2 {
        return Err(if kind.cost() == 2 { "Uses both of your choices." } else { "Both choices are spent." });
    }
    match kind {
        Advance::Subclass if marked(Advance::Multiclass) + here(Advance::Multiclass) > 0 => Err("Crossed out by multiclassing in this tier."),
        Advance::Subclass if c.subclass_stage + total(Advance::Subclass) >= 3 => Err("You already have the mastery card."),
        Advance::Multiclass if !c.multiclass.is_empty() || total(Advance::Multiclass) > 0 => Err("You can only multiclass once."),
        Advance::Multiclass if marked(Advance::Subclass) + here(Advance::Subclass) > 0 => Err("Crossed out by the subclass upgrade in this tier."),
        Advance::Traits => {
            let open = c.trait_marked.iter().filter(|m| !**m || clears_traits(level)).count();
            if open < 2 * (total(kind) + 1) { Err("Fewer than two unmarked traits remain.") } else { Ok(()) }
        }
        Advance::Experience if c.experiences.len() + usize::from(is_achievement(level)) < 2 => Err("You need two Experiences."),
        _ => Ok(()),
    }
}

/// Whether a card can be taken at `level`, from the class's domains or, at half level, the multiclass domain.
pub fn card_allowed(rules: &Rules, c: &Character, card: &CardDef, level: i32, cap: i32, plan: Option<&Plan>) -> bool {
    if c.cards.iter().any(|k| k.name == card.name) { return false; }
    if card.level <= level.min(cap) && rules.class(&c.class).is_some_and(|k| k.domains.contains(&card.domain)) { return true; }
    let planned = plan.and_then(|p| p.picks.iter().find(|k| k.kind == Advance::Multiclass)).map(|k| &k.domain);
    let multi = planned.unwrap_or(&c.multi_domain);
    !multi.is_empty() && card.domain == *multi && card.level <= ((level + 1) / 2).min(cap)
}

/// What is still missing from the plan, or `Ok` when it can be applied.
pub fn validate(rules: &Rules, c: &Character, plan: &Plan) -> Result<(), &'static str> {
    let level = c.level + 1;
    if level > 10 { return Err("Level 10 is the highest level."); }
    let mut raised = Vec::new();
    for (i, k) in plan.picks.iter().enumerate() {
        check(c, level, k.tier, k.kind, &plan.picks[..i])?;
        match k.kind {
            Advance::Traits => for t in k.both().ok_or("Choose two different traits to increase.")? {
                if c.trait_marked[t] && !clears_traits(level) { return Err("One of the chosen traits is already marked."); }
                if raised.contains(&t) { return Err("Each trait can only be increased once per tier."); }
                raised.push(t);
            },
            Advance::Experience => { k.both().ok_or("Choose two different Experiences to increase.")?; }
            Advance::Multiclass => {
                let class = rules.class(&k.class).filter(|m| m.name != c.class).ok_or("Choose the class to multiclass into.")?;
                if !class.domains.contains(&k.domain) { return Err("Choose one of the new class's domains."); }
                if rules.subclass(&k.sub).is_none_or(|s| s.class != class.name) { return Err("Choose a foundation card for the new class."); }
            }
            _ => {}
        }
    }
    match plan.picks.iter().map(|k| k.kind.cost()).sum::<i32>() {
        0 => return Err("Choose two advancements."),
        1 => return Err("Choose one more advancement."),
        _ => {}
    }
    if is_achievement(level) && plan.new_experience.is_empty() { return Err("Name your new Experience."); }
    let allowed = |name: &str, cap| rules.card(name).filter(|d| card_allowed(rules, c, d, level, cap, Some(plan)));
    let mut cards = Vec::new();
    for k in plan.picks.iter().filter(|k| k.kind == Advance::Card) {
        cards.push(&allowed(&k.card, k.card_cap()).ok_or("Choose the additional domain card.")?.name);
    }
    cards.push(&allowed(&plan.card, 10).ok_or("Choose your new domain card.")?.name);
    if !plan.swap_out.is_empty() || !plan.swap_in.is_empty() {
        let new = allowed(&plan.swap_in, 10).ok_or("Choose the card you want in exchange.")?;
        if rules.card(&plan.swap_out).is_some_and(|old| new.level > old.level) { return Err("The exchanged card must be the same level or lower."); }
        cards.push(&new.name);
    }
    cards.sort();
    if cards.windows(2).any(|w| w[0] == w[1]) { return Err("The same card is chosen twice."); }
    Ok(())
}

/// What a level-up changes and "undo level" restores.
const BUILD_FIELDS: [&str; 12] = [
    "level", "traits", "traitMarked", "experiences", "cards", "advances", "subclassStage", "multiclass", "multiDomain", "multiSubclass", "stances", "companion",
];

/// Applies a plan that [`validate`] accepts.
pub fn apply(rules: &Rules, c: &mut Character, plan: &Plan) {
    let full = serde_json::to_value(&*c).expect("a character always serialises");
    c.history.push(Value::Object(BUILD_FIELDS.iter().map(|f| ((*f).to_owned(), full[f].clone())).collect::<Map<_, _>>()));
    c.level += 1;
    if is_achievement(c.level) {
        c.experiences.push(Experience::new(&plan.new_experience));
        if clears_traits(c.level) { c.trait_marked = [false; 6]; }
        if c.has_sub("Beastbound") { c.companion.experiences.push(Experience::default()); }
    }
    let room = derive(rules, c).loadout.value;
    let gain = |c: &mut Character, name: &str| {
        let loadout = name == "Notorious" || (c.loadout_used() < room && name != "Vitality");
        c.cards.push(Card { loadout, ..Card::new(name) });
    };
    for k in &plan.picks {
        c.advances[k.tier as usize - 2][k.kind as usize] += k.kind.cost();
        let pair = k.pair.iter().flatten().copied();
        match k.kind {
            Advance::Traits => for t in pair {
                c.traits[t] += 1;
                c.trait_marked[t] = true;
            },
            Advance::Experience => for e in pair {
                if let Some(e) = c.experiences.get_mut(e) { e.bonus += 1; }
            },
            Advance::Card => gain(c, &k.card),
            Advance::Subclass => c.subclass_stage += 1,
            Advance::Multiclass => {
                c.multiclass = k.class.clone();
                c.multi_domain = k.domain.clone();
                c.multi_subclass = k.sub.clone();
            }
            _ => {}
        }
    }
    if let Some(k) = c.cards.iter_mut().find(|k| !plan.swap_out.is_empty() && k.name == plan.swap_out) {
        *k = Card { loadout: k.loadout, ..Card::new(&plan.swap_in) };
    }
    gain(c, &plan.card);
}

pub fn undo(c: &mut Character) {
    let Some(before) = c.history.pop() else { return };
    let mut full = serde_json::to_value(&*c).expect("a character always serialises");
    if let (Some(full), Some(before)) = (full.as_object_mut(), before.as_object()) {
        full.extend(before.clone());
    }
    if let Ok(restored) = Character::from_value(full) { *c = restored; }
}
