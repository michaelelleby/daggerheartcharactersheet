//! Trackers on domain cards: limited uses, tokens, active effects, dice that grow, countdowns and notes.
//!
//! What each card needs is data (`data/card_trackers.json`); the values live on the character's [`Card`].
use crate::character::{Card, Character};
use crate::rules::{Bonus, CardDef, KNOWLEDGE, PRESENCE, Rules};
use crate::stats::Derived;
use serde::Deserialize;

/// When something runs out or comes back, from shortest to longest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Period { Scene, Rest, Long, Session, Never }

/// A moment in play. Each also ends everything shorter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment { SceneEnd, ShortRest, LongRest, SessionStart }
impl Moment {
    fn ends(self, p: Period) -> bool {
        match self {
            Self::SceneEnd => p == Period::Scene,
            Self::ShortRest => p <= Period::Rest,
            Self::LongRest => p <= Period::Long,
            // A new session isn't a rest, so only sessions and scenes turn over.
            Self::SessionStart => matches!(p, Period::Scene | Period::Session),
        }
    }
}

/// When tokens are placed: automatically after a long rest or at session start, by casting, or one by one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Place { Long, Session, Cast, Gain }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Amount { Spellcast, Agility, Presence, Knowledge, Level, SageCards, Fixed, Manual }

#[derive(Clone, Debug, Deserialize)]
pub struct Choice {
    pub name: String,
    pub bonus: Vec<Bonus>,
}

fn period_never() -> Period { Period::Never }
fn uses() -> String { "Uses".into() }
fn tokens() -> String { "Tokens".into() }
fn countdown() -> String { "Countdown".into() }

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum TrackerDef {
    /// Once per period.
    Use { #[serde(default = "uses")] name: String, per: Period },
    Tokens {
        #[serde(default = "tokens")] name: String,
        from: Amount,
        #[serde(default)] min: i32,
        place: Place,
        clear: Period,
        /// Rolled once per token spent.
        #[serde(default)] die: i32,
        /// Or a flat bonus per token.
        #[serde(default)] flat: i32,
        /// Stress marked to refill by hand (Unleash Chaos).
        #[serde(default)] refill: i32,
    },
    /// An effect that is on or off, with the bonuses it gives you while it's on.
    Active { name: String, ends: Period, #[serde(default)] bonus: Vec<Bonus> },
    /// A die that starts at 1 and grows. With `rolls`, it is added to every action roll and grows by itself.
    Die { name: String, sides: i32, ends: Period, #[serde(default)] rolls: bool },
    Countdown { #[serde(default = "countdown")] name: String, from: i32 },
    /// A free number; with `stat` it is added to that stat, with `die` it can be rolled.
    Count { name: String, ends: Period, #[serde(default)] stat: String, #[serde(default)] die: i32 },
    Note { name: String, #[serde(default = "period_never")] clear: Period },
    /// Permanent picks, such as Vitality's two benefits.
    Choices { name: String, max: usize, options: Vec<Choice> },
}

/// The most tokens a card holds and the number it is filled with. `None` means any number.
pub fn capacity(rules: &Rules, c: &Character, d: &Derived, from: Amount, min: i32) -> Option<i32> {
    let n = match from {
        Amount::Spellcast => d.spell_count(),
        Amount::Agility => d.traits[0].value,
        Amount::Presence => d.traits[PRESENCE].value,
        Amount::Knowledge => d.traits[KNOWLEDGE].value,
        Amount::Level => c.level,
        Amount::SageCards => c.cards.iter().filter(|k| rules.card(&k.name).is_some_and(|k| k.domain == "sage")).count() as i32,
        Amount::Fixed => min,
        Amount::Manual => return None,
    };
    Some(n.max(min).max(0))
}

/// The catalogue card, or one made from a homebrew card's own text.
pub fn face_of(rules: &Rules, card: &Card) -> CardDef {
    rules.card(&card.name).cloned().unwrap_or_else(|| CardDef { name: card.name.clone(), text: card.text.clone(), kind: "homebrew".into(), ..CardDef::default() })
}

/// Trackers of a card in play. Homebrew cards always have tokens, and a use limit if one was set.
pub fn of_card(def: &CardDef, card: &Card) -> Vec<TrackerDef> {
    if def.level > 0 { return def.trackers.clone(); }
    let per = match card.limit.as_str() { "scene" => Some(Period::Scene), "rest" => Some(Period::Rest), "long" => Some(Period::Long), _ => None };
    let limit = per.map(|per| TrackerDef::Use { name: uses(), per });
    limit.into_iter().chain([TrackerDef::Tokens { name: tokens(), from: Amount::Manual, min: 0, place: Place::Gain, clear: Period::Never, die: 0, flat: 0, refill: 0 }]).collect()
}

/// Bonuses the card gives right now because of its trackers.
pub fn active_bonuses<'a>(def: &'a CardDef, card: &Card) -> Vec<&'a Bonus> {
    let mut out = Vec::new();
    for t in &def.trackers {
        match t {
            TrackerDef::Active { name, bonus, .. } if card.loadout && card.mark(name) != 0 => out.extend(bonus),
            // Permanent, and Vitality lives in the vault.
            TrackerDef::Choices { options, .. } => out.extend(options.iter().filter(|o| card.mark(&o.name) != 0).flat_map(|o| &o.bonus)),
            _ => {}
        }
    }
    out
}

/// Free numbers that change a stat, such as Ferocity's Evasion bonus.
pub fn counted<'a>(rules: &'a Rules, c: &'a Character) -> impl Iterator<Item = (&'a str, &'a str, i32)> {
    c.cards.iter().filter(|k| k.loadout).filter_map(|k| Some((k, rules.card(&k.name)?))).flat_map(|(k, def)| {
        def.trackers.iter().filter_map(move |t| match t {
            TrackerDef::Count { name, stat, .. } if !stat.is_empty() => Some((def.name.as_str(), stat.as_str(), k.mark(name))),
            _ => None,
        })
    })
}

/// Ends, refreshes and refills everything a rest, scene or session changes.
/// Returns the names of the cards that changed.
pub fn pass(rules: &Rules, c: &mut Character, d: &Derived, moment: Moment) -> Vec<String> {
    let mut changed = Vec::new();
    for i in 0..c.cards.len() {
        let def = face_of(rules, &c.cards[i]);
        let before = c.cards[i].clone();
        for t in of_card(&def, &before) {
            // Work out amounts before borrowing the card.
            let fill = match &t {
                TrackerDef::Tokens { from, min, place, .. } => {
                    let now = matches!((place, moment), (Place::Long, Moment::LongRest) | (Place::Session, Moment::SessionStart));
                    if now && before.loadout { capacity(rules, c, d, *from, *min) } else { None }
                }
                _ => None,
            };
            let card = &mut c.cards[i];
            match t {
                TrackerDef::Use { name, per: ends } | TrackerDef::Active { name, ends, .. } | TrackerDef::Die { name, ends, .. } | TrackerDef::Count { name, ends, .. } => {
                    if moment.ends(ends) { card.set_mark(&name, 0); }
                }
                TrackerDef::Tokens { clear, .. } => {
                    if moment.ends(clear) { card.tokens = 0; }
                    if let Some(n) = fill { card.tokens = n; }
                }
                TrackerDef::Note { name, clear } => if moment.ends(clear) { card.notes.remove(&name); },
                TrackerDef::Countdown { .. } | TrackerDef::Choices { .. } => {}
            }
        }
        if c.cards[i] != before { changed.push(before.name); }
    }
    changed
}

/// Applies dice that add themselves to action rolls (Wild Surge). Returns the bonus and a note for each.
/// When the die would pass its highest face the form drops and marks a Stress.
pub fn roll_dice_on_cards(rules: &Rules, c: &mut Character, stress_max: i32) -> (i32, Vec<String>) {
    let (mut total, mut notes) = (0, Vec::new());
    for card in c.cards.iter_mut().filter(|k| k.loadout) {
        let Some(def) = rules.card(&card.name) else { continue };
        for t in &def.trackers {
            let TrackerDef::Die { name, sides, rolls: true, .. } = t else { continue };
            let value = card.mark(name);
            if value == 0 { continue; }
            total += value;
            if value < *sides {
                card.set_mark(name, value + 1);
                notes.push(format!("{} added {value} and is now {}.", card.name, value + 1));
            } else {
                card.set_mark(name, 0);
                c.stress_marked = (c.stress_marked + 1).min(stress_max);
                notes.push(format!("{} added {value} and ends. Marked a Stress.", card.name));
            }
        }
    }
    (total, notes)
}
