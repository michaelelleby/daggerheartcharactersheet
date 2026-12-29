//! Dialogs: damage, rests, death moves and the catalogues.
use super::create::card_face;
use super::theme::{BOLD, body, font, theme};
use super::widgets::*;
use crate::app::{App, CardTarget, Dialog, Filter, Hand, Pause};
use crate::character::{Armor, Card, Item, Weapon, capitalize};
use crate::dice::{DualityRoll, die};
use crate::level::card_allowed;
use crate::rules::{CardDef, feature_text};
use crate::trackers::{Moment, pass};
use egui::{Context, CursorIcon, Key, Label, RichText, ScrollArea, TextEdit, Ui, vec2};

/// Search and filter controls. Returns whether an entry should be shown.
fn filter_bar(ui: &mut Ui, f: &mut Filter, tiers: bool) {
    ui.horizontal_wrapped(|ui| {
        search(ui, f, 220.0);
        if tiers {
            for t in 0..=4 {
                if chip(ui, if t == 0 { "All tiers".into() } else { format!("Tier {t}") }, f.tier == t).clicked() { f.tier = t; }
            }
        }
        for (i, name) in ["Both books", "Core", "Hope & Fear"].into_iter().enumerate() {
            if chip(ui, name, f.book == i).clicked() { f.book = i; }
        }
    });
    ui.add_space(4.0);
}
fn search(ui: &mut Ui, f: &mut Filter, width: f32) {
    let r = ui.add(TextEdit::singleline(&mut f.query).hint_text("Search").desired_width(width).margin(egui::Margin::symmetric(7, 5)));
    // Ready to type as soon as the dialog opens.
    let first = ui.scope_id().with("focused");
    if !ui.data(|d| d.get_temp(first).unwrap_or(false)) {
        r.request_focus();
        ui.data_mut(|d| d.insert_temp(first, true));
    }
}
fn passes(f: &Filter, name: &str, text: &str, tier: i32, source: &str) -> bool {
    (f.tier == 0 || f.tier == tier) && (f.book == 0 || (source == "hf") == (f.book == 2)) && (contains(name, &f.query) || contains(text, &f.query))
}
/// A list of clickable rows: name, facts on the right, rules text below. Returns the index clicked.
fn catalogue(ui: &mut Ui, salt: &str, rows: &[(usize, String, String, String)]) -> Option<usize> {
    let mut picked = None;
    let height = dialog_list_height(ui.ctx());
    ScrollArea::vertical().id_salt(salt).auto_shrink(false).max_height(height).show(ui, |ui| {
        if rows.is_empty() { label(ui, "Nothing matches."); }
        masonry(ui, "rows", rows.len(), 2000.0, false, |ui, i, tile| {
            let (id, name, facts, body_text) = &rows[i];
            tile_content(ui, |ui| {
                ui.horizontal(|ui| {
                    strong(ui, name);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| label(ui, facts));
                });
                if !body_text.is_empty() { rich_sized(ui, body_text, 14.0, theme().soft); }
            });
            if tile.clone().on_hover_cursor(CursorIcon::PointingHand).clicked() { picked = Some(*id); }
            Look { fill: if tile.hovered() || tile.has_focus() { theme().line } else { theme().raised }, outline: None }
        });
    });
    picked
}

impl App {
    pub(crate) fn view_dialog(&mut self, ctx: &Context) {
        // Taken out while it is drawn, and put back unless it closed or opened another.
        let Some(mut d) = self.dialog.take() else { return };
        let mut open = true;
        let (title, width) = match &d {
            Dialog::Damage { .. } => ("Take damage", 430.0),
            Dialog::Rest { .. } => ("Rest", 620.0),
            Dialog::Death { .. } => ("Death move", 600.0),
            Dialog::Weapon(Hand::Primary, _) => ("Choose a primary weapon", 900.0),
            Dialog::Weapon(..) => ("Choose a secondary weapon", 900.0),
            Dialog::Armor(_) => ("Choose armor", 900.0),
            Dialog::Item(_) => ("Add an item", 820.0),
            Dialog::Card(CardTarget::Add, _) => ("Add a domain card", 1080.0),
            Dialog::Card(..) => ("Choose a domain card", 1080.0),
            Dialog::Homebrew { .. } => ("Homebrew card", 520.0),
            Dialog::Delete(_) => ("Delete character?", 430.0),
            Dialog::About => ("About Sheetwright", 560.0),
        };
        let dismissed = dialog(ctx, title, width, |ui| {
            open = match &mut d {
                Dialog::Damage { amount, armor } => self.damage_dialog(ui, amount, armor),
                Dialog::Rest { pause, moves, together, efficient } => self.rest_dialog(ui, pause, moves, together, efficient),
                Dialog::Death { result, pool } => self.death_dialog(ui, result, pool),
                Dialog::Weapon(hand, f) => self.weapon_dialog(ui, *hand, f),
                Dialog::Armor(f) => self.armor_dialog(ui, f),
                Dialog::Item(f) => self.item_dialog(ui, f),
                Dialog::Card(target, f) => self.card_dialog(ui, *target, f),
                Dialog::Homebrew { name, text, limit } => self.homebrew_dialog(ui, name, text, limit),
                Dialog::Delete(i) => self.delete_dialog(ui, *i),
                Dialog::About => self.about_dialog(ui),
            };
        });
        if open && !dismissed && self.dialog.is_none() { self.dialog = Some(d); }
    }

    fn damage_dialog(&mut self, ui: &mut Ui, amount: &mut i32, armor: &mut bool) -> bool {
        let mut typed = if *amount == 0 { String::new() } else { amount.to_string() };
        ui.horizontal(|ui| {
            let r = ui.add(TextEdit::singleline(&mut typed).hint_text("0").desired_width(90.0).font(font(BOLD, 20.0)).margin(egui::Margin::symmetric(8, 6)));
            if !r.has_focus() && *amount == 0 && !r.lost_focus() { r.request_focus(); }
            strong(ui, "damage");
        });
        *amount = typed.chars().filter(char::is_ascii_digit).take(3).collect::<String>().parse().unwrap_or(0);
        let severity = self.stats.severity(*amount);
        let blocked = self.stats.armor_blocked;
        let left = if blocked { 0 } else { self.stats.armor.value - self.ch.armor_marked };
        ui.add_enabled_ui(left > 0 && severity > 0, |ui| ui.checkbox(armor, "Mark an Armor Slot to reduce it by one step"));
        if left <= 0 {
            *armor = false;
            label(ui, if blocked { "You can't use Armor Slots while Frenzied." } else { "No Armor Slots left." });
        }
        let after = (severity - i32::from(*armor)).max(0);
        ui.add_space(4.0);
        heading(ui, ["No damage", "Minor damage", "Major damage", "Severe damage"][severity as usize], 22.0);
        label(ui, format!("Mark {after} Hit Point{}.", if after == 1 { "" } else { "s" }));
        ui.add_space(6.0);
        let enter = ui.input(|i| i.key_pressed(Key::Enter));
        ui.horizontal(|ui| {
            if (primary_if(ui, severity > 0, "Apply").clicked() || enter) && severity > 0 {
                self.ch.hp_marked = (self.ch.hp_marked + after).min(self.stats.hp.value);
                self.ch.armor_marked += i32::from(*armor);
                if after == 3 && self.ch.has_sub("Martial Artist") && !self.ch.stance.is_empty() {
                    self.ch.stance.clear();
                    self.toast("Severe damage ends your stance.");
                }
                return false;
            }
            !button(ui, "Cancel").clicked()
        }).inner
    }

    fn rest_dialog(&mut self, ui: &mut Ui, pause: &mut Pause, moves: &mut [usize; 3], together: &mut bool, efficient: &mut bool) -> bool {
        ui.horizontal(|ui| for (p, name) in [(Pause::Scene, "End of scene"), (Pause::Short, "Short rest"), (Pause::Long, "Long rest"), (Pause::Session, "New session")] {
            if chip(ui, name, *pause == p).clicked() { *pause = p; }
        });
        ui.add_space(4.0);
        let (long, rests) = (*pause == Pause::Long, matches!(pause, Pause::Short | Pause::Long));
        let tier = self.ch.tier();
        // Ancestry features that change downtime (Elf: a third move; Clank: one long-rest move on a short rest).
        let count = if self.has_feature("Celestial Trance") { 3 } else { 2 };
        let can_deepen = self.has_feature("Efficient") && *pause == Pause::Short;
        let warlock = self.ch.is("Warlock");
        if rests {
            label(ui, if count == 3 { "Choose three downtime moves (Celestial Trance grants one). You can repeat a move." } else { "Choose two downtime moves. You can choose the same one twice." });
            let amount = |deep: bool| if deep { "all".to_owned() } else { format!("1d4+{tier}") };
            for (m, chosen) in moves.iter_mut().take(count).enumerate() {
                ui.push_id(m, |ui| {
                    ui.horizontal(|ui| {
                        strong(ui, ["First move", "Second move", "Third move"][m]);
                        if m == 0 && can_deepen { ui.checkbox(efficient, "Use the long rest version (Efficient)"); }
                    });
                    let n = amount(long || (m == 0 && can_deepen && *efficient));
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for (i, s) in [
                        format!("Tend to Wounds: clear {n} Hit Points"), format!("Clear Stress: clear {n} Stress"), format!("Repair Armor: clear {n} Armor Slots"), "Prepare: gain Hope".into(),
                        "Show tribute to your patron: gain Favor".into(), if long { "Something else, such as work on a project".into() } else { "Something else".into() },
                    ].into_iter().enumerate().filter(|(i, _)| *i != 4 || warlock) {
                        ui.radio_value(chosen, i, s);
                    }
                });
                ui.add_space(4.0);
            }
            if moves[..count].contains(&3) { ui.checkbox(together, "Preparing together with a party member (2 Hope instead of 1)"); }
            label(ui, "Card trackers refresh by themselves. You can also swap domain cards between loadout and vault for free.");
        } else if *pause == Pause::Scene {
            rich_soft(ui, "Ends effects that last for the scene and refreshes features you can use once per scene.");
        } else {
            rich_soft(ui, "Refills cards that are charged at the start of a session, such as Unleash Chaos, and readies once-per-session features. It isn't a rest.");
        }
        ui.add_space(6.0);
        let action = match pause { Pause::Scene => "End the scene", Pause::Short => "Take the short rest", Pause::Long => "Take the long rest", Pause::Session => "Start the session" };
        ui.horizontal(|ui| {
            if primary_if(ui, true, action).clicked() {
                let deepen = can_deepen && *efficient;
                self.pass_time(*pause, if rests { &moves[..count] } else { &[] }, *together, deepen);
                return false;
            }
            !button(ui, "Cancel").clicked()
        }).inner
    }
    /// Applies a rest, the end of a scene or a new session. `deepen` makes the first move a long-rest move.
    pub fn pass_time(&mut self, pause: Pause, moves: &[usize], together: bool, deepen: bool) {
        let (d, mut done) = (self.stats.clone(), Vec::new());
        let long = pause == Pause::Long;
        let c = &mut self.ch;
        for (i, m) in moves.iter().enumerate() {
            let n = if long || (i == 0 && deepen) { i32::MAX } else { die(4) + c.tier() };
            let mut clear = |marked: &mut i32, what: &str| {
                let k = n.min(*marked);
                *marked -= k;
                done.push(format!("cleared {k} {what}"));
            };
            match m {
                0 => clear(&mut c.hp_marked, "HP"),
                1 => clear(&mut c.stress_marked, "Stress"),
                2 => clear(&mut c.armor_marked, "Armor"),
                3 => {
                    let before = c.hope;
                    c.hope = (c.hope + if together { 2 } else { 1 }).min(d.hope.value);
                    done.push(format!("gained {} Hope", c.hope - before));
                }
                4 => {
                    c.favor += d.spell_count();
                    done.push(format!("gained {} Favor", d.spell_count()));
                }
                _ => {}
            }
        }
        let rest = matches!(pause, Pause::Short | Pause::Long);
        if rest {
            if c.is("Assassin") { c.target.clear(); }
            if c.community == "Frostborne" && c.hp_marked > 0 {
                c.hp_marked -= 1;
                done.push("cleared 1 HP from Hardy".into());
            }
        }
        if long {
            c.raw_power = false;
            c.unstoppable = 0;
            if c.has_sub("Beastbound") && c.companion.stress_marked == c.companion.stress_max() { c.companion.stress_marked -= 1; }
        }
        if pause == Pause::Session { c.rally = false; }
        let (moment, title) = match pause {
            Pause::Scene => (Moment::SceneEnd, "End of scene"),
            Pause::Short => (Moment::ShortRest, "Short rest"),
            Pause::Long => (Moment::LongRest, "Long rest"),
            Pause::Session => (Moment::SessionStart, "New session"),
        };
        let cards = pass(self.rules, &mut self.ch, &d, moment);
        self.spend.clear();
        if !cards.is_empty() { done.push(format!("reset {}", cards.join(", "))); }
        let summary = if done.is_empty() { "Nothing to reset.".into() } else { format!("{}.", capitalize(&done.join(", "))) };
        self.log(title, "", summary, theme().good);
        self.toast(format!("{title}."));
    }

    fn death_dialog(&mut self, ui: &mut Ui, result: &mut String, pool: &mut i32) -> bool {
        let entry = |ui: &mut Ui, name: &str, text: &str| {
            heading(ui, name, 19.0);
            rich_soft(ui, text);
        };
        entry(ui, "Blaze of Glory", "Take one final action. It automatically critically succeeds (with GM approval), and then you cross through the veil of death.");
        entry(ui, "Avoid Death", "You drop unconscious and the situation worsens. Roll your Hope Die: if it is equal to or less than your level, you gain a scar and cross out a Hope slot.");
        if button_if(ui, result.is_empty(), "Roll for a scar").clicked() {
            let hope = die(12);
            let scar = hope <= self.ch.level;
            if scar { self.ch.scars = (self.ch.scars + 1).min(6); }
            *result = format!("Hope Die {hope}. {}", if scar { "You gain a scar and lose a Hope slot." } else { "No scar." });
        }
        entry(ui, "Risk It All", "Roll your Duality Dice. With Hope, you stay up and clear HP or Stress equal to the Hope Die. With Fear, you die. On matching dice, you clear everything.");
        if button_if(ui, result.is_empty(), "Roll the Duality Dice").clicked() {
            let r = DualityRoll::new(0, 0);
            let end = if r.critical() {
                self.ch.hp_marked = 0;
                self.ch.stress_marked = 0;
                "Critical! All Hit Points and Stress are cleared."
            } else if r.with_hope() {
                *pool = r.hope;
                "You stay on your feet."
            } else {
                "You cross through the veil of death."
            };
            *result = format!("Hope {}, Fear {}. {end}", r.hope, r.fear);
        }
        if !result.is_empty() {
            ui.add_space(4.0);
            ui.add(Label::new(RichText::new(result.as_str()).font(font(BOLD, 16.0)).color(theme().ink)).wrap());
        }
        if *pool > 0 {
            ui.horizontal(|ui| {
                text(ui, format!("Still to clear: {pool}"), body(14.5), theme().ink);
                for (name, marked) in [("Clear 1 HP", &mut self.ch.hp_marked), ("Clear 1 Stress", &mut self.ch.stress_marked)] {
                    if button_if(ui, *marked > 0, name).clicked() {
                        *marked -= 1;
                        *pool -= 1;
                    }
                }
            });
        }
        ui.add_space(6.0);
        !primary_if(ui, true, "Close").clicked()
    }

    fn weapon_dialog(&mut self, ui: &mut Ui, hand: Hand, f: &mut Filter) -> bool {
        filter_bar(ui, f, true);
        let rows: Vec<_> = self.rules.weapons.iter().enumerate().filter(|(_, w)| w.secondary == (hand == Hand::Secondary)).filter_map(|(i, w)| {
            let text = feature_text(&w.features);
            let facts = format!("{}, {}, {} {}, {}, tier {}", capitalize(&w.trait_key), w.range, w.damage, w.kind, if w.hands == 2 { "two-handed" } else { "one-handed" }, w.tier);
            passes(f, &w.name, &text, w.tier, &w.source).then(|| (i, w.name.clone(), facts, text))
        }).collect();
        if let Some(i) = catalogue(ui, "weapons", &rows) {
            let w = Weapon::from(&self.rules.weapons[i]);
            if hand == Hand::Primary && w.hands == 2 && !self.ch.secondary.is_empty() {
                // Keep the secondary weapon if there is room for it.
                if let Some(free) = self.ch.spare.iter().position(Weapon::is_empty) && self.path.is_some() {
                    self.ch.spare[free] = std::mem::take(&mut self.ch.secondary);
                    self.toast("Stowed your secondary weapon: this one needs both hands.");
                } else if self.path.is_none() {
                    self.ch.secondary = Weapon::default();
                }
            }
            *self.weapon(hand) = w;
            return false;
        }
        ui.horizontal(|ui| {
            if button(ui, "Custom weapon").clicked() {
                *self.weapon(hand) = Weapon { name: "New weapon".into(), trait_name: "Agility".into(), range: "Melee".into(), damage: "d8".into(), kind: "phy".into(), ..Weapon::default() };
                self.editing[hand as usize] = true;
                return false;
            }
            !button(ui, "Cancel").clicked()
        }).inner
    }
    fn armor_dialog(&mut self, ui: &mut Ui, f: &mut Filter) -> bool {
        filter_bar(ui, f, true);
        let rows: Vec<_> = self.rules.armors.iter().enumerate().filter_map(|(i, a)| {
            let text = feature_text(&a.features);
            passes(f, &a.name, &text, a.tier, &a.source).then(|| (i, a.name.clone(), format!("Thresholds {} / {}, score {}, tier {}", a.major, a.severe, a.score, a.tier), text))
        }).collect();
        let picked = catalogue(ui, "armors", &rows).map(|i| Armor::from(&self.rules.armors[i]));
        let mut open = true;
        let mut custom = false;
        ui.horizontal(|ui| {
            custom = button(ui, "Custom armor").clicked();
            open = !button(ui, "Cancel").clicked();
        });
        let new = picked.or_else(|| custom.then(|| Armor { name: "New armor".into(), score: 3, major: 5, severe: 11, ..Armor::default() }));
        let Some(new) = new else { return open };
        self.ch.armor = new;
        self.ch.armor_marked = 0;
        self.editing[2] = custom;
        false
    }
    fn item_dialog(&mut self, ui: &mut Ui, f: &mut Filter) -> bool {
        filter_bar(ui, f, false);
        let rows: Vec<_> = self.rules.items.iter().enumerate().filter(|(_, t)| passes(f, &t.name, &t.text, 0, &t.source)).map(|(i, t)| (i, t.name.clone(), capitalize(&t.kind), t.text.clone())).collect();
        if let Some(i) = catalogue(ui, "items", &rows) {
            let t = &self.rules.items[i];
            match self.ch.items.iter_mut().find(|o| o.name == t.name) {
                Some(o) => o.qty += 1,
                None => self.ch.items.push(Item { name: t.name.clone(), text: t.text.clone(), qty: 1 }),
            }
            return false;
        }
        !button(ui, "Cancel").clicked()
    }

    fn card_dialog(&mut self, ui: &mut Ui, target: CardTarget, f: &mut Filter) -> bool {
        // What the rules allow for this choice.
        let next = self.ch.level + 1;
        let (level, cap, plan, not) = match target {
            CardTarget::Add => (self.ch.level, 10, None, None),
            CardTarget::PlanMain => (next, 10, Some(&self.plan), None),
            CardTarget::PlanExtra(i) => (next, self.plan.picks.get(i).map_or(0, |p| p.card_cap()), Some(&self.plan), Some(&self.plan.card)),
            CardTarget::PlanSwap => (next, self.rules.card(&self.plan.swap_out).map_or(0, |c| c.level), Some(&self.plan), Some(&self.plan.card)),
        };
        let allowed = |k: &CardDef| card_allowed(self.rules, &self.ch, k, level, cap, plan) && not.is_none_or(|n| *n != k.name);
        ui.horizontal_wrapped(|ui| {
            search(ui, f, 190.0);
            let mut domains: Vec<&str> = self.rules.cards.iter().filter(|k| f.everything || allowed(k)).map(|k| k.domain.as_str()).collect();
            domains.sort_unstable();
            domains.dedup();
            for d in domains {
                let on = f.domain == d;
                if chip_colored(ui, capitalize(d), on, super::theme::domain_color(d)).clicked() { f.domain = if on { String::new() } else { d.into() }; }
            }
            let levels = std::iter::once(String::new()).chain((1..=10).map(|n| format!("Level {n}")));
            choice(ui, "level", &mut f.level, levels, "Any level", 120.0);
            // A level-up has to follow the rules; adding a card by hand doesn't.
            if target == CardTarget::Add { ui.checkbox(&mut f.everything, "Show cards outside the rules"); }
        });
        let cards: Vec<_> = self.rules.cards.iter().filter(|k| {
            !self.ch.cards.iter().any(|o| o.name == k.name) && (f.everything || allowed(k)) && (f.domain.is_empty() || k.domain == f.domain)
                && (f.level.is_empty() || f.level == format!("Level {}", k.level)) && (contains(&k.name, &f.query) || contains(&k.text, &f.query))
        }).collect();
        let mut picked = None;
        let height = dialog_list_height(ui.ctx());
        ScrollArea::vertical().auto_shrink(false).max_height(height).show(ui, |ui| {
            if cards.is_empty() { label(ui, "No cards match."); }
            masonry(ui, "cards", cards.len(), 300.0, false, |ui, i, tile| {
                let title = card_face(ui, cards[i], false, |_| {});
                if tile.clone().on_hover_cursor(CursorIcon::PointingHand).clicked() || title.clicked() { picked = Some(cards[i].name.clone()); }
                Look { fill: if tile.hovered() { theme().line } else { theme().raised }, outline: None }
            });
        });
        let Some(name) = picked else { return !button(ui, "Cancel").clicked() };
        match target {
            CardTarget::Add => {
                let loadout = name == "Notorious" || (name != "Vitality" && self.ch.loadout_used() < self.stats.loadout.value);
                self.ch.cards.push(Card { loadout, ..Card::new(&name) });
            }
            CardTarget::PlanMain => self.plan.card = name,
            CardTarget::PlanExtra(i) => if let Some(p) = self.plan.picks.get_mut(i) { p.card = name; },
            CardTarget::PlanSwap => self.plan.swap_in = name,
        }
        false
    }

    fn homebrew_dialog(&mut self, ui: &mut Ui, name: &mut String, text: &mut String, limit: &mut String) -> bool {
        let w = ui.available_width();
        field(ui, name, "Name", w);
        area(ui, text, "What it does", 6);
        small_strong(ui, "How often can it be used?");
        ui.horizontal(|ui| for (key, s) in [("", "No limit"), ("scene", "Once per scene"), ("rest", "Once per rest"), ("long", "Once per long rest")] {
            if chip(ui, s, limit == key).clicked() { *limit = key.into(); }
        });
        label(ui, "Homebrew cards also get a token counter.");
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if primary_if(ui, !name.trim().is_empty(), "Add card").clicked() {
                let loadout = self.ch.loadout_used() < self.stats.loadout.value;
                self.ch.cards.push(Card { loadout, text: std::mem::take(text), limit: std::mem::take(limit), ..Card::new(name.trim()) });
                return false;
            }
            !button(ui, "Cancel").clicked()
        }).inner
    }

    fn delete_dialog(&mut self, ui: &mut Ui, i: usize) -> bool {
        let Some(f) = self.files.get(i).cloned() else { return false };
        rich_soft(ui, &format!("{} will be moved to the Recycle Bin.", f.name));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if primary_if(ui, true, "Delete").clicked() {
                if let Err(e) = self.platform.recycle(&f.path) { self.toast(format!("The file could not be moved to the Recycle Bin: {e}")); }
                self.rescan();
                return false;
            }
            !button(ui, "Keep").clicked()
        }).inner
    }

    fn about_dialog(&mut self, ui: &mut Ui) -> bool {
        rich(ui, concat!("Version ", env!("CARGO_PKG_VERSION"), ". An offline character sheet for Daggerheart. It never connects to the internet; characters are plain files on this computer."));
        rich_soft(ui, &format!(
            "{}\nMore information: darringtonpress.com/license. This is an unofficial tool, not endorsed by Darrington Press or Critical Role. The rules text was reformatted from the \
             Foundryborne content packs.\nBuilt with egui. Fonts: Grenze and Source Sans 3 (SIL Open Font License).", self.rules.notice));
        ui.add_space(6.0);
        !primary_sized(ui, true, "Close", vec2(80.0, 0.0)).clicked()
    }
}
