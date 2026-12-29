//! Class trackers and the secondary tabs.
use super::create::card_face;
use super::level_up::paint_slots;
use super::sheet::rest;
use super::theme::{BODY, BOLD, HEAD, SMALL, body, font, theme};
use super::widgets::*;
use crate::app::{App, CardTarget, Dialog, Filter, Pause, Tab};
use crate::character::{CustomFeature, Experience, TRAINING, Tracker, VICIOUS, capitalize};
use crate::dice::{die, join};
use crate::level::{self, Advance};
use crate::rules::{Feature, INSTINCT, find, trait_index};
use crate::stats::active_features;
use crate::trackers::face_of;
use egui::{Sense, Ui, pos2, vec2};

/// A tracker's name in a fixed column, followed by its controls.
fn row<R>(ui: &mut Ui, name: &str, why: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        let (rect, r) = ui.allocate_exact_size(vec2(118.0, 24.0), Sense::hover());
        ui.painter().text(rect.left_center(), egui::Align2::LEFT_CENTER, name, font(BOLD, BODY), theme().ink);
        r.tip(why);
        ui.horizontal_wrapped(add).inner
    }).inner
}

impl App {
    pub(crate) fn class_trackers(&mut self, ui: &mut Ui) {
        let (t, tier, spell) = (theme(), self.ch.tier(), self.stats.spell_count());
        let high = self.ch.level >= 5;
        let mut any = false;
        let mut is = |app: &App, class: &str| { let yes = app.ch.is(class); any |= yes; yes };
        if is(self, "Bard") {
            let sides = if self.ch.subclass == "Wordsmith" && self.ch.subclass_stage >= 3 { "d10" } else if high { "d8" } else { "d6" };
            row(ui, "Rally Die", "Once per session.", |ui| {
                if chip_colored(ui, if self.ch.rally { "Used this session" } else { "Ready" }, !self.ch.rally, t.good).clicked() { self.ch.rally ^= true; }
                if button(ui, format!("Roll {sides}")).clicked() { self.roll_dice("Rally Die", sides); }
            });
        }
        if is(self, "Guardian") {
            let max = if high { 6 } else { 4 };
            row(ui, "Unstoppable", "Once per long rest.", |ui| {
                Pips::new(max, Pip::Dot, t.accent).show(ui, &mut self.ch.unstoppable);
                label(ui, if self.ch.unstoppable > 0 { format!("+{} damage (d{max})", self.ch.unstoppable) } else { "Off".into() });
            });
        }
        if is(self, "Seraph") {
            row(ui, "Prayer Dice", "Click a die to spend it.", |ui| {
                if button_if(ui, spell > 0, format!("Roll {spell}d4")).clicked() { self.ch.prayer = (0..spell).map(|_| die(4)).collect(); }
                let mut spent = None;
                for (i, v) in self.ch.prayer.iter().enumerate() {
                    if chip_colored(ui, v.to_string(), true, t.hope).tip("Spend this die").clicked() { spent = Some(i); }
                }
                if let Some(i) = spent {
                    let v = self.ch.prayer.remove(i);
                    self.toast(format!("Spent a Prayer Die worth {v}."));
                }
            });
        }
        if is(self, "Wizard") {
            row(ui, "Strange Patterns", "When you roll this number on a Duality Die, gain a Hope or clear a Stress.", |ui| {
                stepper(ui, &mut self.ch.pattern, 0..=12, false);
                label(ui, if self.ch.pattern > 0 { "Your number" } else { "Choose 1 to 12" });
            });
        }
        if is(self, "Sorcerer") {
            row(ui, "Channel Power", "Once per long rest.", |ui| {
                if chip_colored(ui, if self.ch.raw_power { "Used until long rest" } else { "Ready" }, !self.ch.raw_power, t.good).clicked() { self.ch.raw_power ^= true; }
            });
        }
        if is(self, "Rogue") {
            row(ui, "Cloaked", "", |ui| {
                if chip_colored(ui, if self.ch.cloaked { "Cloaked" } else { "Not cloaked" }, self.ch.cloaked, t.hope).clicked() { self.ch.cloaked ^= true; }
                if button(ui, format!("Sneak Attack {tier}d6")).clicked() { self.roll_dice("Sneak Attack", &format!("{tier}d6")); }
            });
        }
        if is(self, "Assassin") {
            row(ui, "Marked for Death", "", |ui| {
                let w = ui.available_width() - 62.0;
                field(ui, &mut self.ch.target, "Target", w);
                if button(ui, format!("+{tier}d4")).clicked() { self.roll_dice("Marked for Death", &format!("{tier}d4")); }
            });
        }
        for (class, name, hint) in [("Ranger", "Ranger's Focus", "Target"), ("Witch", "Hexed", "Creatures")] {
            if is(self, class) {
                row(ui, name, "", |ui| {
                    let w = ui.available_width();
                    field(ui, &mut self.ch.target, hint, w);
                });
                if class == "Witch" { label(ui, format!("Up to {spell} at once, −{tier} to their damage and Difficulty.")); }
            }
        }
        if is(self, "Brawler") {
            row(ui, "Combo Die", "Marks a Stress. Keep rolling until a roll is lower than the one before.", |ui| {
                let combo = self.stats.combo;
                if button_if(ui, self.ch.stress_marked < self.stats.stress.value, format!("Combo strike ({combo})")).clicked() {
                    self.ch.stress_marked += 1;
                    let sides = combo[1..].parse().unwrap_or(4);
                    let mut rolls = vec![die(sides)];
                    while rolls.len() < 50 && (rolls.len() < 2 || rolls[rolls.len() - 1] >= rolls[rolls.len() - 2]) { rolls.push(die(sides)); }
                    self.log("Combo strike", rolls.iter().sum::<i32>().to_string(), format!("{combo}: {}", join(&rolls)), t.ink);
                }
                label(ui, "Marks a Stress");
            });
        }
        if self.ch.has_sub("Martial Artist") { self.martial_trackers(ui); }
        if is(self, "Warlock") {
            row(ui, "Favor", "", |ui| {
                stepper(ui, &mut self.ch.favor, 0..=99, false);
                let sides = if high { "d8" } else { "d6" };
                if button_if(ui, self.ch.favor > 0, format!("Spend and roll {sides}")).clicked() {
                    self.ch.favor -= 1;
                    self.roll_dice("Patron Die", sides);
                }
            });
            let half = (ui.available_width() - 8.0) / 2.0;
            ui.horizontal(|ui| {
                field(ui, &mut self.ch.patron, "Patron's name", half);
                field(ui, &mut self.ch.sphere, "Sphere of influence", half);
            });
        }
        if is(self, "Druid") {
            row(ui, "Beastform", "", |ui| if self.ch.beast.is_empty() {
                if button(ui, "Choose a form").clicked() { self.tab = Tab::Beastform; }
            } else {
                if chip_colored(ui, &self.ch.beast, true, t.hope).clicked() { self.tab = Tab::Beastform; }
                if button(ui, "Drop form").clicked() { self.ch.beast.clear(); }
            });
        }
        let mut remove = None;
        for (i, tr) in self.ch.trackers.iter_mut().enumerate() {
            ui.push_id(i, |ui| ui.horizontal(|ui| {
                field(ui, &mut tr.name, "Tracker", 118.0);
                stepper(ui, &mut tr.value, 0..=99, false);
                if quiet(ui, "Remove").clicked() { remove = Some(i); }
            }));
        }
        if let Some(i) = remove { self.ch.trackers.remove(i); }
        if !any && self.ch.trackers.is_empty() { label(ui, "This class has nothing to track. Add a tracker of your own for homebrew."); }
        if quiet(ui, "Add tracker").clicked() { self.ch.trackers.push(Tracker { max: 99, ..Tracker::default() }); }
    }

    fn martial_trackers(&mut self, ui: &mut Ui) {
        let t = theme();
        row(ui, "Focus", "Once per rest, clear your Focus and roll d6s equal to your Instinct. Gain Focus equal to the highest.", |ui| {
            Pips::new(6, Pip::Diamond, t.stress).size(20.0).show(ui, &mut self.ch.focus);
            if button(ui, "Refocus").clicked() {
                let rolls: Vec<_> = (0..self.stats.traits[INSTINCT].value.max(0)).map(|_| die(6)).collect();
                self.ch.focus = rolls.iter().copied().max().unwrap_or(0);
                self.log("Refocus", self.ch.focus.to_string(), if rolls.is_empty() { "Your Instinct is too low to roll.".into() } else { format!("Rolled {}", join(&rolls)) }, t.stress);
            }
        });
        row(ui, "Stance", "Shifting into a stance costs a Focus.", |ui| {
            let mut new = self.ch.stance.clone();
            let known: Vec<_> = std::iter::once(String::new()).chain(self.ch.stances.iter().cloned()).collect();
            let w = ui.available_width();
            if choice(ui, "stance", &mut new, known, "No stance", w) {
                if new.is_empty() {
                    self.ch.stance.clear();
                } else if self.ch.focus > 0 {
                    self.ch.focus -= 1;
                    self.ch.stance = new;
                    self.toast("Spent a Focus to shift stance.");
                } else {
                    self.toast("Shifting stance costs a Focus.");
                }
            }
        });
        if let Some(s) = self.rules.stances.iter().find(|s| s.name == self.ch.stance) { rich_sized(ui, &s.text, 14.0, t.soft); }
    }

    // ---- domain cards ----
    pub(crate) fn tab_cards(&mut self, ui: &mut Ui) {
        let (used, limit) = (self.ch.loadout_used(), self.stats.loadout.value);
        ui.horizontal(|ui| {
            heading(ui, "Loadout", 24.0);
            label(ui, format!("{used} of {limit} cards"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if quiet(ui, "New session").tip("Refills cards charged at the start of a session.").clicked() { self.dialog = Some(rest(Pause::Session)); }
                if quiet(ui, "End scene").tip("Ends effects that last for the scene.").clicked() { self.pass_time(Pause::Scene, &[], false, false); }
            });
        });
        if used > limit { warn(ui, "Your loadout is over its limit. Move a card to the vault."); }
        if !self.ch.cards.iter().any(|k| k.loadout) { label(ui, "No cards in your loadout."); }
        self.deck(ui, true);
        ui.add_space(14.0);
        heading(ui, "Vault", 24.0);
        if self.ch.cards.iter().all(|k| k.loadout) { label(ui, "Cards you aren't using rest here."); }
        self.deck(ui, false);
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if button(ui, "Add a card").clicked() { self.dialog = Some(Dialog::Card(CardTarget::Add, Filter::default())); }
            if button(ui, "Homebrew card").clicked() { self.dialog = Some(Dialog::Homebrew { name: String::new(), text: String::new(), limit: String::new() }); }
            label(ui, "Right-click a card's title to remove it.");
        });
    }
    fn deck(&mut self, ui: &mut Ui, loadout: bool) {
        let index: Vec<usize> = (0..self.ch.cards.len()).filter(|i| self.ch.cards[*i].loadout == loadout).collect();
        let mut remove = None;
        masonry(ui, if loadout { "loadout" } else { "vault" }, index.len(), 300.0, false, |ui, n, _| {
            let i = index[n];
            let def = face_of(self.rules, &self.ch.cards[i]);
            let title = card_face(ui, &def, !loadout, |ui| {
                // Vitality's choices count from the vault; other trackers wait there.
                if loadout || def.name == "Vitality" { self.card_trackers(ui, i); }
                ui.add_space(2.0);
                ui.horizontal(|ui| self.move_buttons(ui, i, def.recall));
            });
            title.context_menu(|ui| if ui.button("Remove this card").clicked() { remove = Some(i); });
            Look::plain()
        });
        if let Some(i) = remove { self.ch.cards.remove(i); }
    }
    fn move_buttons(&mut self, ui: &mut Ui, i: usize, recall: i32) {
        let card = &mut self.ch.cards[i];
        if card.name == "Notorious" { return; } // can't be placed in the vault
        if card.loadout {
            if quiet(ui, "To vault").clicked() { card.loadout = false; }
            return;
        }
        let room = self.ch.loadout_used() < self.stats.loadout.value;
        let full = "Your loadout is full";
        if button_if(ui, room, "Recall").tip(&if room { format!("Marks {recall} Stress") } else { full.to_owned() }).clicked() {
            if self.ch.stress_marked + recall > self.stats.stress.value {
                self.toast("Not enough unmarked Stress to recall this card.");
            } else {
                self.ch.stress_marked += recall;
                self.ch.cards[i].loadout = true;
            }
        }
        if button_if(ui, room, "Swap in").tip(if room { "Free during a rest" } else { full }).clicked() { self.ch.cards[i].loadout = true; }
    }

    // ---- features ----
    pub(crate) fn tab_features(&mut self, ui: &mut Ui) {
        let c = &self.ch;
        let origins = [&c.ancestry, &c.ancestry2, &c.community, &c.transformation];
        let (heritage, class): (Vec<_>, Vec<_>) = active_features(self.rules, c).into_iter().partition(|(_, from)| origins.contains(&from));
        heading(ui, "Class and subclass", 24.0);
        feature_grid(ui, "class", &class);
        ui.add_space(14.0);
        if self.ch.has_sub("Martial Artist") { self.stance_grid(ui); }
        heading(ui, "Heritage", 24.0);
        feature_grid(ui, "heritage", &heritage);
        ui.horizontal(|ui| {
            text(ui, "Transformation", body(BODY), theme().ink);
            let names = std::iter::once("").chain(self.rules.transformations.iter().map(|t| t.name.as_str()));
            choice(ui, "transformation", &mut self.ch.transformation, names, "None", 220.0);
            label(ui, "Hope & Fear, if your GM allows it");
        });
        if let Some(t) = find(&self.rules.transformations, &self.ch.transformation).filter(|t| !t.questions.is_empty()) { rich_soft(ui, &t.questions); }
        ui.add_space(14.0);
        heading(ui, "Other features", 24.0);
        let mut remove = None;
        for (i, f) in self.ch.custom.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.horizontal(|ui| {
                    field(ui, &mut f.name, "Name", 300.0);
                    if quiet(ui, "Remove").clicked() { remove = Some(i); }
                });
                area(ui, &mut f.text, "What it does", 3);
            });
        }
        if let Some(i) = remove { self.ch.custom.remove(i); }
        if button(ui, "Add a feature").clicked() { self.ch.custom.push(CustomFeature::default()); }
    }
    fn stance_grid(&mut self, ui: &mut Ui) {
        let c = &mut self.ch;
        ui.horizontal(|ui| {
            heading(ui, "Martial stances", 24.0);
            label(ui, format!("{} of {} known. Choose two at level 1 and one more each level.", c.stances.len(), 1 + c.level));
        });
        let list: Vec<_> = self.rules.stances.iter().filter(|s| s.tier <= c.tier()).collect();
        masonry(ui, "stances", list.len(), 250.0, false, |ui, i, tile| {
            let s = list[i];
            let known = c.stances.iter().position(|n| *n == s.name);
            tile_content(ui, |ui| {
                ui.horizontal(|ui| {
                    heading(ui, &s.name, 18.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| label(ui, format!("Tier {}", s.tier)));
                });
                rich_sized(ui, &s.text, BODY, if known.is_some() { theme().ink } else { theme().soft });
            });
            if tile.clone().on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                if let Some(k) = known {
                    if c.stance == s.name { c.stance.clear(); }
                    c.stances.remove(k);
                } else {
                    c.stances.push(s.name.clone());
                }
            }
            Look::choice(tile, known.is_some())
        });
        ui.add_space(14.0);
    }

    // ---- story ----
    pub(crate) fn tab_story(&mut self, ui: &mut Ui) {
        ui.set_max_width(900.0);
        let class = self.class_def();
        let c = &mut self.ch;
        panel(ui, "Character", |ui| {
            field(ui, &mut c.pronouns, "Pronouns", 200.0);
            area(ui, &mut c.look, "Clothes, eyes, body, skin, attitude", 3);
        });
        let empty = Vec::new();
        for (title, questions, answers, more, hint, rows) in [
            ("Background", class.map_or(&empty, |k| &k.questions), &mut c.answers, &mut c.background, "Anything else about their past", 6),
            ("Connections", class.map_or(&empty, |k| &k.connections), &mut c.bonds, &mut c.connections, "Other people and ties", 4),
        ] {
            panel(ui, title, |ui| {
                for (q, a) in questions.iter().zip(answers) {
                    rich_soft(ui, q);
                    area(ui, a, "", 2);
                }
                area(ui, more, hint, rows);
            });
        }
        panel(ui, "Session notes", |ui| area(ui, &mut c.notes, "Names, clues, debts, promises", 16));
    }

    // ---- advancement ----
    pub(crate) fn tab_advancement(&mut self, ui: &mut Ui) {
        heading(ui, "Advancement", 24.0);
        label(ui, "Marked slots from every level so far.");
        let w = ((ui.available_width() - 28.0) / 3.0).floor();
        let tier_column = |tier: i32| move |ui: &mut Ui, app: &mut App| {
            let title = ["Tier 2, levels 2 to 4", "Tier 3, levels 5 to 7", "Tier 4, levels 8 to 10"][tier as usize - 2];
            panel(ui, title, |ui| for kind in Advance::ALL {
                let slots = kind.slots(&app.ch, tier);
                if slots == 0 { continue; }
                let marked = app.ch.advances[tier as usize - 2][kind as usize];
                ui.horizontal_top(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(50.0, 18.0), Sense::hover());
                    paint_slots(ui, rect.min + vec2(0.0, 3.0), slots, marked, 0, false);
                    ui.vertical(|ui| rich_sized(ui, kind.text(), 14.0, if marked > 0 { theme().ink } else { theme().soft }));
                });
            });
        };
        let (mut a, mut b, mut c) = (tier_column(2), tier_column(3), tier_column(4));
        columns(ui, self, 14.0, &mut [(w, &mut a), (w, &mut b), (w, &mut c)]);
        if !self.ch.history.is_empty() {
            ui.horizontal(|ui| {
                if button(ui, format!("Undo level {}", self.ch.level)).clicked() {
                    level::undo(&mut self.ch);
                    self.toast(format!("Back to level {}.", self.ch.level));
                }
                label(ui, "Restores traits, cards, Experiences and slots from before the level-up.");
            });
        }
    }

    // ---- companion ----
    pub(crate) fn tab_companion(&mut self, ui: &mut Ui) {
        let w = ((ui.available_width() - 14.0) / 2.0).floor();
        let mut left = |ui: &mut Ui, app: &mut App| {
            panel(ui, "Companion", |ui| app.companion_panel(ui));
            panel(ui, "Companion Experiences", |ui| {
                let k = &mut app.ch.companion;
                let mut remove = None;
                for (i, e) in k.experiences.iter_mut().enumerate() {
                    ui.push_id(i, |ui| ui.horizontal(|ui| {
                        let w = ui.available_width() - 172.0;
                        field(ui, &mut e.name, "Experience", w);
                        stepper(ui, &mut e.bonus, 0..=9, true);
                        if i > 1 && quiet(ui, "Remove").clicked() { remove = Some(i); }
                    }));
                }
                if let Some(i) = remove { k.experiences.remove(i); }
                if quiet(ui, "Add Experience").clicked() { k.experiences.push(Experience::default()); }
            });
        };
        let mut right = |ui: &mut Ui, app: &mut App| panel(ui, "Training", |ui| {
            let c = &mut app.ch;
            // Expert Training and Advanced Training add picks.
            let total = c.level - 1 + match c.subclass_stage { 1 => 0, 2 => 2, _ => 3 };
            let k = &mut c.companion;
            let used: i32 = k.training.iter().sum();
            text(ui, format!("{used} of {total} chosen. Pick one each time you level up."), body(SMALL), if used > total { theme().hp } else { theme().soft });
            for (i, (name, what, slots)) in TRAINING.iter().enumerate() {
                ui.push_id(i, |ui| ui.horizontal_top(|ui| {
                    let before = k.training[i];
                    ui.vertical(|ui| {
                        ui.add_space(3.0);
                        Pips::new(*slots, Pip::Slot, theme().accent).shown(3).size(16.0).show(ui, &mut k.training[i]);
                    });
                    ui.vertical(|ui| {
                        rich_sized(ui, &format!("\x02{name}:\x02 {what}"), 14.0, theme().ink);
                        if i == VICIOUS {
                            // New picks go to the damage die until moved to range.
                            k.vicious_die = (k.vicious_die + (k.training[i] - before).max(0)).min(k.training[i]);
                            if k.training[i] > 0 { ui.horizontal(|ui| { label(ui, "Steps on the die"); stepper(ui, &mut k.vicious_die, 0..=k.training[i], false); }); }
                        }
                    });
                }));
            }
            label(ui, "Intelligent: raise the Experience yourself on the left.");
        });
        columns(ui, self, 14.0, &mut [(w, &mut left), (w, &mut right)]);
    }
    fn companion_panel(&mut self, ui: &mut Ui) {
        let half = (ui.available_width() - 8.0) / 2.0;
        let k = &mut self.ch.companion;
        ui.horizontal(|ui| {
            field(ui, &mut k.name, "Name", half);
            field(ui, &mut k.kind, "Animal", half);
        });
        ui.horizontal_top(|ui| {
            stat_shield(ui, "Evasion", k.evasion());
            ui.add_space(8.0);
            ui.vertical(|ui| {
                text(ui, "Stress", font(BOLD, 14.0), theme().stress);
                Pips::new(k.stress_max(), Pip::Slot, theme().stress).shown(6).size(20.0).show(ui, &mut k.stress_marked);
                if k.stress_marked >= k.stress_max() { warn(ui, "Out of the scene until your next long rest."); }
            });
        });
        let (sides, name) = (k.die(), if k.name.is_empty() { "Companion".to_owned() } else { k.name.clone() });
        ui.horizontal(|ui| {
            let w = ui.available_width() - 120.0;
            field(ui, &mut self.ch.companion.attack, "Attack, e.g. Bite", w);
            if button(ui, format!("Damage {}{sides}", self.stats.proficiency.value)).clicked() { self.roll_damage(&name, sides); }
        });
        label(ui, format!("Range {}. Command it with a Spellcast Roll.", self.ch.companion.range()));
    }

    // ---- beastform ----
    pub(crate) fn tab_beastform(&mut self, ui: &mut Ui) {
        heading(ui, "Beastform", 24.0);
        label(ui, "Mark a Stress to transform. Bonuses apply to your sheet while a form is active.");
        if !self.ch.beast.is_empty() && primary_if(ui, true, "Drop out of Beastform").clicked() { self.ch.beast.clear(); }
        let tier = self.ch.tier();
        let list: Vec<_> = self.rules.beasts.iter().filter(|b| b.tier <= tier).collect();
        masonry(ui, "beasts", list.len(), 310.0, false, |ui, i, _| {
            let b = list[i];
            let on = self.ch.beast == b.name;
            tile_content(ui, |ui| {
                ui.horizontal(|ui| {
                    heading(ui, &b.name, 19.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| label(ui, format!("Tier {}", b.tier)));
                });
                let mut s = format!("\x03{}\x03", b.examples);
                if !b.attack.is_empty() {
                    s += &format!("\n\x02{} {}, Evasion {}\x02\n{}\nAdvantage on: {}", capitalize(&b.trait_key), signed(b.trait_bonus), signed(b.evasion), b.attack, b.advantage.join(", "));
                }
                s += &format!("\n{}", crate::rules::feature_text(&b.features));
                rich_sized(ui, &s, 14.0, theme().ink);
                ui.horizontal(|ui| if !on {
                    if button(ui, "Transform").clicked() {
                        if self.ch.stress_marked >= self.stats.stress.value {
                            self.toast("You have no Stress left to mark.");
                        } else {
                            self.ch.stress_marked += 1;
                            self.ch.beast = b.name.clone();
                        }
                    }
                } else if let Some(dice) = b.damage() {
                    if button(ui, "Attack").clicked() { self.load_roll(trait_index(&b.trait_key), &b.name, 0); }
                    if button(ui, "Damage").clicked() { self.roll_damage(&b.name, dice); }
                });
            });
            Look { outline: on.then_some(theme().hope), ..Look::plain() }
        });
    }
}

fn feature_grid(ui: &mut Ui, salt: &str, list: &[(&Feature, String)]) {
    masonry(ui, salt, list.len(), 320.0, false, |ui, i, _| {
        let (f, from) = &list[i];
        tile_content(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
            paint_fitted(ui, rect.min, &f.name, font(HEAD, 18.0), theme().ink, rect.width());
            paint_fitted(ui, pos2(rect.left(), rect.top() + 25.0), from, body(SMALL), theme().soft, rect.width());
            rich(ui, &f.text);
        });
        Look::plain()
    });
}
