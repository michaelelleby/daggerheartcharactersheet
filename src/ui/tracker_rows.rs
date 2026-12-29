//! The controls for card trackers, used on the cards themselves and on the main sheet.
use super::theme::{BOLD, SMALL, font, theme};
use super::widgets::*;
use crate::app::App;
use crate::character::{Card, capitalize};
use crate::rules::{Bonus, TRAIT_KEYS};
use crate::trackers::{Amount, Period, Place, TrackerDef, capacity, face_of, of_card};
use egui::Ui;

fn again(p: Period) -> &'static str {
    match p { Period::Scene => "scene", Period::Rest => "rest", Period::Long => "long rest", Period::Session => "session", Period::Never => "time" }
}
fn lasts(p: Period) -> &'static str {
    match p {
        Period::Scene => "Ends with the scene, or click to end it.",
        Period::Rest => "Ends at your next rest, or click to end it.",
        Period::Long => "Ends at your next long rest, or click to end it.",
        Period::Session => "Ends with the session.",
        Period::Never => "Stays until you click it again.",
    }
}
fn effects(bonus: &[Bonus]) -> String {
    if bonus.len() == 6 { return format!(" {} to all traits.", signed(bonus[0].add)); }
    let one = |b: &Bonus| {
        let name = match b.stat.as_str() { "hp" => "Hit Points".into(), "major" => "Major threshold".into(), "severe" => "Severe threshold".into(), "armor" => "Armor Score".into(), "damage" => "to damage rolls".into(), s => capitalize(s) };
        if b.stat == "noArmorSlots" { return "no Armor Slots".into(); }
        if b.per.is_empty() { format!("{} {name}", signed(b.add)) } else { format!("{name} equals your Spellcast trait") }
    };
    if bonus.is_empty() { String::new() } else { format!(" {}.", bonus.iter().map(one).collect::<Vec<_>>().join(", ")) }
}

impl App {
    /// Draws every tracker of the card at `index`.
    pub(crate) fn card_trackers(&mut self, ui: &mut Ui, index: usize) {
        let (def, t) = (face_of(self.rules, &self.ch.cards[index]), theme());
        let list = of_card(&def, &self.ch.cards[index]);
        if list.is_empty() { return; }
        ui.push_id(("trackers", index), |ui| {
            ui.add_space(2.0);
            // On/off trackers share a line.
            let switches = |t: &TrackerDef| matches!(t, TrackerDef::Use { .. } | TrackerDef::Active { .. });
            if list.iter().any(switches) {
                ui.horizontal_wrapped(|ui| for tr in list.iter().filter(|t| switches(t)) {
                    let card = &mut self.ch.cards[index];
                    match tr {
                        TrackerDef::Use { name, per } => {
                            let used = card.mark(name) != 0;
                            let what = if name == "Uses" { format!("Once per {}", again(*per)) } else { name.clone() };
                            let tip = if used { format!("Comes back after a {}. Click to make it ready.", again(*per)) } else { format!("Once per {}. Click when you use it.", again(*per)) };
                            let shown = if used { format!("{what}: used") } else { format!("{what}: ready") };
                            if chip_colored(ui, shown, !used, t.good).tip(&tip).clicked() { card.set_mark(name, i32::from(!used)); }
                        }
                        TrackerDef::Active { name, ends, bonus } => {
                            let on = card.mark(name) != 0;
                            let tip = if on { format!("{}{}", lasts(*ends), effects(bonus)) } else { format!("Click when this starts.{}", effects(bonus)) };
                            if chip_colored(ui, format!("{name}: {}", if on { "on" } else { "off" }), on, t.hope).tip(&tip).clicked() { card.set_mark(name, i32::from(!on)); }
                        }
                        _ => {}
                    }
                });
            }
            for tr in &list { self.tracker_line(ui, index, tr); }
        });
    }

    fn tracker_line(&mut self, ui: &mut Ui, index: usize, tracker: &TrackerDef) {
        let t = theme();
        let title = self.ch.cards[index].name.clone();
        match tracker {
            TrackerDef::Use { .. } | TrackerDef::Active { .. } => {}
            TrackerDef::Tokens { name, from, min, place, die, flat, refill, .. } => {
                let most = capacity(self.rules, &self.ch, &self.stats, *from, *min);
                let card = &mut self.ch.cards[index];
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().interact_size.y = 26.0;
                    name_label(ui, name);
                    match most {
                        // Slots when the number is small and known, otherwise a stepper.
                        Some(n) if n.max(card.tokens) <= 10 => {
                            let shown = n.max(card.tokens);
                            Pips::new(shown, Pip::Dot, t.hope).size(17.0).show(ui, &mut card.tokens);
                            if shown == 0 { label(ui, format!("None: your {} is too low", amount_name(*from))); }
                        }
                        _ => { stepper(ui, &mut card.tokens, 0..=99, false); }
                    }
                    if let Some(n) = most.filter(|n| *n > 0 && *place != Place::Gain && card.tokens < *n) {
                        let verb = if *place == Place::Cast { "Place" } else { "Refill" };
                        let cost = if *refill > 0 { ", marks a Stress" } else { "" };
                        let can = self.ch.stress_marked + refill <= self.stats.stress.value;
                        if button_if(ui, can, format!("{verb} {n}{cost}")).clicked() {
                            card.tokens = n;
                            self.ch.stress_marked += refill;
                        }
                    }
                });
                if card.tokens > 0 && (*die > 0 || *flat > 0) {
                    let have = card.tokens;
                    let mut n = self.spend.get(&title).copied().unwrap_or(have).clamp(1, have);
                    let mut rolled = false;
                    ui.horizontal_wrapped(|ui| {
                        name_label(ui, "Spend");
                        if have > 1 && stepper(ui, &mut n, 1..=have, false) { self.spend.insert(title.clone(), n); }
                        rolled = button(ui, if *die > 0 { format!("Roll {n}d{die}") } else { format!("Add +{} damage", n * flat) }).clicked();
                    });
                    if rolled {
                        self.ch.cards[index].tokens -= n;
                        self.spend.remove(&title);
                        if *die > 0 { self.roll_dice(&title, &format!("{n}d{die}")); } else { self.log(title, format!("+{}", n * flat), format!("Spent {n} tokens. Add this to your damage."), t.ink); }
                    }
                }
            }
            TrackerDef::Die { name, sides, rolls, .. } => {
                let card = &mut self.ch.cards[index];
                let v = card.mark(name);
                ui.horizontal_wrapped(|ui| {
                    name_label(ui, name);
                    if v == 0 {
                        if button(ui, format!("Place a d{sides} at 1")).clicked() { card.set_mark(name, 1); }
                        return;
                    }
                    text(ui, format!("d{sides} showing {v}"), font(BOLD, 15.0), t.hope);
                    if v < *sides {
                        if button(ui, "Raise").tip(if *rolls { "Raised automatically after each action roll." } else { "Raise it each time it's used." }).clicked() { card.set_mark(name, v + 1); }
                    } else {
                        label(ui, "Ends after this use");
                    }
                    if quiet(ui, "End").clicked() { card.set_mark(name, 0); }
                });
                if v > 0 && *rolls { label(ui, "Added to every action roll."); }
            }
            TrackerDef::Countdown { name, from } => {
                let card = &mut self.ch.cards[index];
                let v = card.mark(name);
                ui.horizontal_wrapped(|ui| {
                    name_label(ui, name);
                    if v == 0 {
                        if button(ui, format!("Start at {from}")).clicked() { card.set_mark(name, *from); }
                        return;
                    }
                    text(ui, v.to_string(), font(BOLD, 17.0), t.hope);
                    if button(ui, if v == 1 { "Trigger" } else { "Tick down" }).clicked() { card.set_mark(name, v - 1); }
                    if quiet(ui, "Stop").clicked() { card.set_mark(name, 0); }
                });
                if v == 1 && self.ch.cards[index].mark(name) == 0 { self.toast(format!("The {title} countdown triggers.")); }
            }
            TrackerDef::Count { name, die, stat, .. } => {
                let card = &mut self.ch.cards[index];
                let mut v = card.mark(name);
                let mut roll = false;
                ui.horizontal_wrapped(|ui| {
                    name_label(ui, name);
                    if stepper(ui, &mut v, 0..=30, !stat.is_empty()) { card.set_mark(name, v); }
                    roll = *die > 0 && v > 0 && button(ui, format!("Roll {v}d{die}")).clicked();
                });
                if roll { self.roll_dice(&title, &format!("{v}d{die}")); }
            }
            TrackerDef::Note { name, .. } => {
                let card: &mut Card = &mut self.ch.cards[index];
                ui.horizontal(|ui| {
                    name_label(ui, name);
                    let note = card.notes.entry(name.clone()).or_default();
                    let w = ui.available_width();
                    ui.push_id(name, |ui| field(ui, note, "", w));
                });
                card.notes.retain(|_, v| !v.is_empty());
            }
            TrackerDef::Choices { name, max, options } => {
                let card = &mut self.ch.cards[index];
                let chosen = options.iter().filter(|o| card.mark(&o.name) != 0).count();
                name_label(ui, &format!("{name}: {chosen} of {max} chosen"));
                ui.horizontal_wrapped(|ui| for o in options {
                    let on = card.mark(&o.name) != 0;
                    if chip_colored(ui, &o.name, on, t.hope).tip("Permanent, and added to your sheet even from the vault.").clicked() && (on || chosen < *max) { card.set_mark(&o.name, i32::from(!on)); }
                });
            }
        }
    }
}
fn name_label(ui: &mut Ui, s: &str) {
    text(ui, s, font(BOLD, SMALL), theme().soft);
}
fn amount_name(a: Amount) -> &'static str {
    match a {
        Amount::Spellcast => "Spellcast trait",
        Amount::Agility => TRAIT_KEYS[0],
        Amount::Presence => TRAIT_KEYS[4],
        Amount::Knowledge => TRAIT_KEYS[5],
        Amount::Level => "level",
        Amount::SageCards => "number of Sage cards",
        Amount::Fixed | Amount::Manual => "limit",
    }
}
