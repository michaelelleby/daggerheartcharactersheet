//! The play screen: header, tabs and the main sheet.
use super::theme::{BODY, BOLD, HEAD, SMALL, body, domain_color, font, mix, theme};
use super::widgets::*;
use crate::app::{App, Dialog, Filter, Hand, Pause, Screen, Tab};
use crate::character::{Armor, Experience, Item, Weapon, capitalize};
use crate::dice::Dice;
use crate::level::Plan;
use crate::rules::{TRAIT_KEYS, TRAIT_VERBS, TRAITS, trait_index};
use crate::stats::Stat;
use crate::trackers::{face_of, of_card};
use egui::{Align2, Color32, CursorIcon, Popup, Rect, Response, Sense, Shape, Stroke, TextEdit, Ui, pos2, vec2};

fn breakdown(name: &str, s: &Stat, hint: &str) -> String {
    let mut t = format!("\x02{name} {}\x02", s.value);
    for (why, n) in &s.parts { t += &format!("\n{why}  {}", signed(*n)); }
    if !hint.is_empty() { t += &format!("\n\x03{hint}\x03"); }
    t
}
const ADJUST: &str = "Right-click to adjust";
/// "d8+3" with Proficiency applied, and the damage type.
fn damage_line(w: &Weapon, proficiency: i32) -> String {
    let dice = Dice::parse(&w.damage).map_or_else(|| w.damage.clone(), |d| d.scaled(proficiency));
    format!("{dice} {}", w.kind).trim_end().to_owned()
}

impl App {
    /// Right-click a derived number to correct it by hand, for homebrew or unusual items.
    fn adjustable(&mut self, r: &Response, keys: &[(&str, &str)]) {
        r.context_menu(|ui| {
            for (key, name) in keys {
                small_strong(ui, format!("Adjust {name}"));
                let mut v = self.ch.adjust.get(*key).copied().unwrap_or(0);
                if ui.push_id(key, |ui| stepper(ui, &mut v, -20..=40, true)).inner {
                    if v == 0 { self.ch.adjust.remove(*key); } else { self.ch.adjust.insert((*key).into(), v); }
                }
            }
        });
    }

    pub(crate) fn view_sheet(&mut self, ui: &mut Ui) {
        let screen = ui.ctx().content_rect();
        let (header, below) = screen.split_top_bottom_at_y(screen.top() + 78.0);
        let (body_rect, tray) = below.split_left_right_at_x(below.right() - 300.0);
        self.sheet_header(ui, header);
        if self.screen != Screen::Sheet { return; }

        let (tab_bar, content) = body_rect.split_top_bottom_at_y(body_rect.top() + 46.0);
        let mut tabs = vec![(Tab::Sheet, "Sheet"), (Tab::Cards, "Domain cards"), (Tab::Features, "Features")];
        if self.ch.is("Druid") { tabs.push((Tab::Beastform, "Beastform")); }
        if self.ch.has_sub("Beastbound") { tabs.push((Tab::Companion, "Companion")); }
        tabs.extend([(Tab::Story, "Story"), (Tab::Advancement, "Advancement")]);
        if !tabs.iter().any(|(t, _)| *t == self.tab) { self.tab = Tab::Sheet; }
        region(ui, "tabs", tab_bar, vec2(14.0, 4.0), |ui| ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (tab, name) in tabs {
                let t = theme();
                let w = ui.fonts_mut(|f| f.layout_no_wrap(name.into(), font(BOLD, 15.0), t.ink)).size().x;
                let (rect, r) = ui.allocate_exact_size(vec2(w + 28.0, 36.0), Sense::click());
                let on = self.tab == tab;
                if on { ui.painter().rect_filled(Rect::from_min_max(pos2(rect.left(), rect.bottom() - 3.0), rect.max), 0.0, t.accent); }
                let color = if on || r.hovered() || r.has_focus() { t.ink } else { t.soft };
                ui.painter().text(rect.center(), Align2::CENTER_CENTER, name, font(BOLD, 15.0), color);
                if r.on_hover_cursor(CursorIcon::PointingHand).clicked() { self.tab = tab; }
            }
        }));
        scroll_region(ui, ("tab", self.tab as usize), content, vec2(16.0, 4.0), |ui| match self.tab {
            Tab::Sheet => self.tab_sheet(ui),
            Tab::Cards => self.tab_cards(ui),
            Tab::Features => self.tab_features(ui),
            Tab::Beastform => self.tab_beastform(ui),
            Tab::Companion => self.tab_companion(ui),
            Tab::Story => self.tab_story(ui),
            Tab::Advancement => self.tab_advancement(ui),
        });
        let t = theme();
        ui.painter().rect_filled(tray, 0.0, if t.dark { mix(t.bg, t.panel, 0.5) } else { t.panel });
        region(ui, "tray", tray, vec2(18.0, 12.0), |ui| self.dice_tray(ui));
    }

    fn sheet_header(&mut self, ui: &mut Ui, rect: Rect) {
        let t = theme();
        let class = self.class_def();
        let (a, h) = (rect.min, rect.height());
        ui.painter().rect_filled(rect, 0.0, t.panel);
        let slab = |x0: f32, x1: f32, cut: bool| vec![a + vec2(x0, 0.0), a + vec2(x1, 0.0), a + vec2(x1 - 40.0, h), a + vec2(if cut { x0 - 40.0 } else { x0 }, h)];
        ui.painter().add(Shape::convex_polygon(slab(0.0, 220.0, false), t.accent, Stroke::NONE));
        ui.painter().add(Shape::convex_polygon(slab(220.0, 234.0, true), domain_color(class.map_or("", |c| &c.domains[1])), Stroke::NONE));
        ui.painter().text(a + vec2(20.0, 30.0), Align2::LEFT_CENTER, if self.ch.class.is_empty() { "No class" } else { &self.ch.class }, font(HEAD, 28.0), Color32::WHITE);
        if let Some(c) = class {
            let domains = format!("{} and {}", capitalize(&c.domains[0]), capitalize(&c.domains[1]));
            ui.painter().text(a + vec2(21.0, 57.0), Align2::LEFT_CENTER, domains, body(13.5), Color32::from_white_alpha(225));
        }
        let right = rect.right() - 330.0;
        let middle = Rect::from_min_max(a + vec2(246.0, 6.0), pos2(right - 8.0, rect.bottom()));
        region(ui, "name", middle, egui::Vec2::ZERO, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add(TextEdit::singleline(&mut self.ch.name).font(font(HEAD, 26.0)).frame(egui::Frame::NONE).hint_text("Name").desired_width(f32::INFINITY));
            let c = &self.ch;
            let mut s = c.subclass.clone();
            if !c.multiclass.is_empty() { s += &format!(" and {} ({})", c.multiclass, c.multi_subclass); }
            s += &format!(", {}", c.heritage());
            if !c.pronouns.is_empty() { s += &format!(", {}", c.pronouns); }
            fitted(ui, s, body(14.0), t.soft);
        });
        ui.painter().text(pos2(right + 26.0, a.y + 31.0), Align2::CENTER_CENTER, self.ch.level.to_string(), font(HEAD, 30.0), t.ink);
        ui.painter().text(pos2(right + 26.0, a.y + 58.0), Align2::CENTER_CENTER, "Level", font(BOLD, 12.5), t.soft);
        let buttons = Rect::from_min_max(pos2(right + 62.0, a.y + 25.0), rect.max);
        region(ui, "actions", buttons, egui::Vec2::ZERO, |ui| ui.horizontal(|ui| {
            if primary_if(ui, self.ch.level < 10, "Level up").clicked() {
                self.checkpoint();
                self.plan = Plan::default();
                self.screen = Screen::LevelUp;
            }
            if button(ui, "Rest").tip("Rests, the end of a scene, and new sessions").clicked() { self.dialog = Some(rest(Pause::Short)); }
            let menu = button(ui, "Menu");
            Popup::menu(&menu).show(|ui| {
                ui.set_min_width(150.0);
                if ui.button("All characters").clicked() {
                    self.checkpoint();
                    self.rescan();
                    self.screen = Screen::Library;
                }
                if ui.button("Export a copy").clicked() { self.export(); }
                ui.separator();
                if ui.button("Undo    Ctrl+Z").clicked() { self.undo(); }
                if ui.button(if t.dark { "Light theme" } else { "Dark theme" }).clicked() { self.toggle_theme(); }
                label(ui, "Zoom with Ctrl and + or −");
            });
        }));
    }
    fn export(&mut self) {
        self.checkpoint();
        let name = if self.ch.name.is_empty() { "character" } else { &self.ch.name };
        if let Some(path) = self.platform.save_file(name) {
            let result = crate::storage::write(&path, &self.ch.to_json());
            self.toast(result.map_or_else(|e| format!("The copy could not be saved: {e}."), |()| "Copy saved.".into()));
        }
    }

    // ---- the main tab ----
    fn tab_sheet(&mut self, ui: &mut Ui) {
        let w = ui.available_width();
        self.stat_band(ui, w);
        ui.add_space(4.0);
        let left = ((w - 14.0) * 0.47).floor();
        let mut col_left = |ui: &mut Ui, app: &mut App| {
            panel(ui, "Damage and health", |ui| app.health_panel(ui));
            panel(ui, "Hope", |ui| app.hope_panel(ui));
            panel(ui, "Class trackers", |ui| app.class_trackers(ui));
            app.card_tracker_panel(ui);
            panel(ui, "Gold", |ui| app.gold_panel(ui));
        };
        let mut col_right = |ui: &mut Ui, app: &mut App| {
            panel(ui, "Active weapons", |ui| app.weapons_panel(ui));
            panel(ui, "Active armor", |ui| app.armor_panel(ui));
            panel(ui, "Experiences", |ui| app.experience_panel(ui));
            panel(ui, "Inventory", |ui| app.inventory_panel(ui));
        };
        columns(ui, self, 14.0, &mut [(left, &mut col_left), (w - 14.0 - left, &mut col_right)]);
    }

    fn stat_band(&mut self, ui: &mut Ui, w: f32) {
        let d = self.stats.clone();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let r = stat_shield(ui, "Evasion", d.evasion.value).tip(&breakdown("Evasion", &d.evasion, ADJUST));
            self.adjustable(&r, &[("evasion", "Evasion")]);
            ui.add_space(16.0);
            let r = stat_shield(ui, "Armor", d.armor.value).tip(&breakdown("Armor Score", &d.armor, ADJUST));
            self.adjustable(&r, &[("armor", "Armor Score")]);
            ui.add_space(12.0);
            Pips::new(d.armor.value, Pip::Shield, theme().armor).shown(12).per_row(3).size(18.0).show(ui, &mut self.ch.armor_marked);
            ui.add_space(12.0);
            let each = ((w - 270.0) / 6.0).floor();
            for i in 0..6 {
                let shield = TraitShield {
                    name: TRAITS[i], verbs: &TRAIT_VERBS[i], value: d.traits[i].value, marked: self.ch.trait_marked[i],
                    selected: self.roller.trait_index == Some(i), spell: d.spellcast == Some(i),
                };
                let r = shield.show(ui, each).tip(&breakdown(TRAITS[i], &d.traits[i], "Click to load the dice, right-click to adjust"));
                if r.clicked() { self.load_roll(Some(i), "", 0); }
                self.adjustable(&r, &[(TRAIT_KEYS[i], TRAITS[i])]);
            }
        });
    }

    fn health_panel(&mut self, ui: &mut Ui) {
        let (t, d) = (theme(), self.stats.clone());
        let w = ui.available_width();
        let (rect, r) = ui.allocate_exact_size(vec2(w, 44.0), Sense::click());
        let seg = (w - 10.0) / 3.0;
        let texts = [("Minor", format!("below {}", d.major.value)), ("Major", format!("{} or more", d.major.value)), ("Severe", format!("{} or more", d.severe.value))];
        for (i, (name, range)) in texts.iter().enumerate() {
            let x = rect.left() + i as f32 * seg + if i > 0 { 3.0 } else { 0.0 };
            let (end, y0, y1, ym) = (rect.left() + (i + 1) as f32 * seg, rect.top(), rect.bottom(), rect.center().y);
            let fill = mix(t.raised, t.hp, 0.14 + 0.2 * i as f32);
            // An arrow: a rectangle, a point on the right, and a notch on the left.
            let notch = if i > 0 { 10.0 } else { 0.0 };
            for poly in [vec![pos2(x, y0), pos2(end, y0), pos2(end + 10.0, ym), pos2(x + notch, ym)], vec![pos2(x + notch, ym), pos2(end + 10.0, ym), pos2(end, y1), pos2(x, y1)]] {
                ui.painter().add(Shape::convex_polygon(poly, fill, Stroke::NONE));
            }
            let c = x + seg / 2.0 + 3.0;
            ui.painter().text(pos2(c, y0 + 14.0), Align2::CENTER_CENTER, *name, font(BOLD, 14.0), t.ink);
            ui.painter().text(pos2(c, y0 + 31.0), Align2::CENTER_CENTER, range, body(SMALL), t.ink);
        }
        let r = r.tip(&format!("{}\n{}", breakdown("Major", &d.major, ""), breakdown("Severe", &d.severe, ADJUST)));
        self.adjustable(&r, &[("major", "Major threshold"), ("severe", "Severe threshold")]);

        ui.add_space(4.0);
        let size = ((w - 58.0) / 12.0 - 5.0).clamp(9.0, 26.0) / 1.25;
        for (name, key, stat, color) in [("HP", "hp", &d.hp, t.hp), ("Stress", "stress", &d.stress, t.stress)] {
            ui.horizontal(|ui| {
                let (rect, r) = ui.allocate_exact_size(vec2(50.0, 18.0), Sense::click());
                ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, name, font(BOLD, 14.0), color);
                self.adjustable(&r.tip(&breakdown(name, stat, ADJUST)), &[(key, name)]);
                let marked = if key == "hp" { &mut self.ch.hp_marked } else { &mut self.ch.stress_marked };
                Pips::new(stat.value, Pip::Slot, color).shown(12).size(size).show(ui, marked);
            });
        }
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            if primary_if(ui, true, "Take damage").clicked() { self.dialog = Some(Dialog::Damage { amount: 0, armor: false }); }
            if self.ch.hp_marked >= d.hp.value && button(ui, "Make a death move").clicked() { self.dialog = Some(Dialog::Death { result: String::new(), pool: 0 }); }
        });
        if self.ch.stress_marked >= d.stress.value { text(ui, "All Stress marked: you are Vulnerable, and further Stress marks HP.", body(SMALL), t.stress); }
    }

    fn hope_panel(&mut self, ui: &mut Ui) {
        let max = self.stats.hope.value;
        Pips::new(max, Pip::Diamond, theme().hope).shown(max.max(6)).size(28.0).show(ui, &mut self.ch.hope).tip(&breakdown("Hope slots", &self.stats.hope, ""));
        if let Some(class) = self.class_def() {
            rich(ui, &format!("\x02{}:\x02 {}", class.hope.name, class.hope.text));
            if contains(&class.hope.text, "spend 3 Hope") && button_if(ui, self.ch.hope >= 3, "Spend 3 Hope").clicked() {
                self.ch.hope -= 3;
                match class.name.as_str() {
                    "Assassin" => self.ch.stress_marked = (self.ch.stress_marked - 2).max(0),
                    "Guardian" => self.ch.armor_marked = (self.ch.armor_marked - 2).max(0),
                    _ => {}
                }
                self.toast(format!("Used {}.", class.hope.name));
            }
        }
        if self.ch.scars > 0 {
            ui.horizontal(|ui| {
                label(ui, format!("{} {}", self.ch.scars, if self.ch.scars == 1 { "scar" } else { "scars" }));
                if quiet(ui, "Heal a scar").clicked() { self.ch.scars -= 1; }
            });
        }
    }

    /// Trackers of the cards in the loadout, so they can be used without changing tab.
    fn card_tracker_panel(&mut self, ui: &mut Ui) {
        let tracked: Vec<usize> = (0..self.ch.cards.len()).filter(|i| {
            let k = &self.ch.cards[*i];
            k.loadout && !of_card(&face_of(self.rules, k), k).is_empty()
        }).collect();
        if tracked.is_empty() { return; }
        panel(ui, "Card trackers", |ui| for (n, i) in tracked.into_iter().enumerate() {
            if n > 0 { ui.separator(); }
            let def = face_of(self.rules, &self.ch.cards[i]);
            strong(ui, &def.name).on_hover_cursor(CursorIcon::Help).tip(&def.text);
            self.card_trackers(ui, i);
        });
    }

    fn experience_panel(&mut self, ui: &mut Ui) {
        let mut remove = None;
        for i in 0..self.ch.experiences.len() {
            ui.push_id(i, |ui| ui.horizontal(|ui| {
                let e = &mut self.ch.experiences[i];
                let w = ui.available_width() - 158.0;
                field(ui, &mut e.name, "Experience", w).context_menu(|ui| if ui.button("Remove Experience").clicked() { remove = Some(i); });
                stepper(ui, &mut e.bonus, -3..=12, true);
                let on = self.roller.experiences.contains(&i);
                if chip_colored(ui, "Use", on, theme().hope).tip("Add to the next roll for a Hope").clicked() && !self.roller.experiences.remove(&i) { self.roller.experiences.insert(i); }
            }));
        }
        if let Some(i) = remove {
            self.ch.experiences.remove(i);
            self.roller.experiences.clear();
        }
        if quiet(ui, "Add Experience").clicked() { self.ch.experiences.push(Experience::default()); }
    }

    fn gold_panel(&mut self, ui: &mut Ui) {
        let c = &mut self.ch;
        ui.horizontal_wrapped(|ui| {
            for (name, value) in [("Handfuls", &mut c.handfuls), ("Bags", &mut c.bags)] {
                ui.vertical(|ui| {
                    Pips::new(9, Pip::Coin, theme().hope).size(15.0).show(ui, value);
                    label(ui, name);
                });
                ui.add_space(8.0);
            }
        });
        ui.horizontal(|ui| {
            label(ui, "Chests");
            stepper(ui, &mut c.chests, 0..=99, false);
            let full = c.handfuls == 9 && c.bags < 9;
            if quiet_if(ui, full, "Turn 10 handfuls into a bag").tip("When you gain a handful with 9 marked, mark a bag and clear the handfuls.").clicked() {
                c.handfuls = 0;
                c.bags += 1;
            }
        });
    }

    fn weapons_panel(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let r = ui.add(egui::Label::new(egui::RichText::new("Proficiency").font(font(BOLD, SMALL)).color(theme().soft)).sense(Sense::click()));
            self.adjustable(&r.tip(&breakdown("Proficiency", &self.stats.proficiency, ADJUST)), &[("proficiency", "Proficiency")]);
            for i in 0..6 {
                let (rect, _) = ui.allocate_exact_size(vec2(13.0, 13.0), Sense::hover());
                let on = i < self.stats.proficiency.value;
                ui.painter().circle(rect.center(), 6.0, if on { theme().accent } else { Color32::TRANSPARENT }, Stroke::new(1.5, if on { theme().accent } else { theme().faint }));
            }
        });
        if !self.ch.beast.is_empty() { warn(ui, "You can't use weapons while in Beastform."); }
        self.weapon_block(ui, Hand::Primary);
        ui.separator();
        self.weapon_block(ui, Hand::Secondary);
        let (a, b) = (&self.ch.primary, &self.ch.secondary);
        if !a.is_empty() && !b.is_empty() && a.hands + b.hands > 2 { warn(ui, "These weapons need more than two hands."); }
    }

    fn weapon_block(&mut self, ui: &mut Ui, hand: Hand) {
        let slot = hand as usize;
        ui.push_id(slot, |ui| {
            small_strong(ui, ["Primary", "Secondary"][slot]);
            let w = self.weapon(hand).clone();
            if self.editing[slot] && !w.is_empty() { return self.weapon_editor(ui, hand); }
            let prof = self.stats.proficiency.value;
            let unarmed_brawler = hand == Hand::Primary && w.is_empty() && self.ch.is("Brawler") && self.ch.secondary.is_empty();
            if unarmed_brawler {
                text(ui, "Brawler's Strike", font(BOLD, 16.0), theme().ink);
                label(ui, format!("Any trait, Melee, {prof}d8+{prof}d6 phy"));
            } else if !w.is_empty() {
                fitted(ui, &w.name, font(BOLD, 16.0), theme().ink);
                let mut line = format!("{}, {}, {}", w.trait_name, w.range, damage_line(&w, prof));
                if w.hands == 2 { line += ", two-handed"; }
                if w.attack != 0 { line += &format!(", {} to attack", signed(w.attack)); }
                label(ui, line);
                if !w.feature.is_empty() { rich_sized(ui, &w.feature, 14.0, theme().ink); }
                if w.tier > self.ch.tier() { warn(ui, format!("Tier {} is above your current tier.", w.tier)); }
            }
            ui.horizontal_wrapped(|ui| {
                if unarmed_brawler {
                    if button(ui, "Attack").tip("Uses the trait selected at the top of the sheet.").clicked() { self.load_roll(Some(self.roller.trait_index.unwrap_or(0)), "Brawler's Strike", 0); }
                    if button(ui, "Damage").clicked() { self.roll_damage("Brawler's Strike", "d8+d6"); }
                } else if !w.is_empty() {
                    if button(ui, "Attack").clicked() { self.load_roll(trait_index(&w.trait_name), &w.name, w.attack); }
                    if button(ui, "Damage").clicked() { self.roll_damage(&w.name, &w.damage); }
                }
                ui.spacing_mut().item_spacing.x = 0.0;
                if quiet(ui, if w.is_empty() { "Choose" } else { "Change" }).clicked() { self.dialog = Some(Dialog::Weapon(hand, Filter::default())); }
                if w.is_empty() { return; }
                if quiet(ui, "Edit").clicked() { self.editing[slot] = true; }
                if quiet(ui, "Stow").clicked() {
                    if let Some(free) = self.ch.spare.iter().position(Weapon::is_empty) {
                        self.ch.spare[free] = std::mem::take(self.weapon(hand));
                    } else {
                        self.toast("Both spare weapon slots are full.");
                    }
                }
                if quiet(ui, "Remove").clicked() { *self.weapon(hand) = Weapon::default(); }
            });
        });
    }
    fn weapon_editor(&mut self, ui: &mut Ui, hand: Hand) {
        let third = (ui.available_width() - 16.0) / 3.0;
        let w = self.weapon(hand);
        let full = ui.available_width();
        field(ui, &mut w.name, "Name", full);
        ui.horizontal(|ui| {
            choice(ui, "trait", &mut w.trait_name, TRAITS, "Trait", third);
            choice(ui, "range", &mut w.range, ["Melee", "Very Close", "Close", "Far", "Very Far"], "Range", third);
            field(ui, &mut w.damage, "Damage, e.g. d8+3", third);
        });
        ui.horizontal(|ui| {
            choice(ui, "type", &mut w.kind, ["phy", "mag", "phy/mag"], "Type", third);
            label(ui, "Attack bonus");
            stepper(ui, &mut w.attack, -5..=10, true);
        });
        area(ui, &mut w.feature, "Feature", 2);
        if Dice::parse(&w.damage).is_none() { warn(ui, "Damage must look like d8+3."); }
        if primary_if(ui, true, "Done").clicked() { self.editing[hand as usize] = false; }
    }

    fn armor_panel(&mut self, ui: &mut Ui) {
        let tier = self.ch.tier();
        let a = &mut self.ch.armor;
        if a.is_empty() {
            label(ui, "Unarmored: Major is your level, Severe is twice your level.");
        } else if self.editing[2] {
            let w = ui.available_width();
            field(ui, &mut a.name, "Name", w);
            egui::Grid::new("armor").show(ui, |ui| for (name, v, max) in [("Base Major threshold", &mut a.major, 60), ("Base Severe threshold", &mut a.severe, 90), ("Base score", &mut a.score, 12)] {
                label(ui, name);
                stepper(ui, v, 0..=max, false);
                ui.end_row();
            });
            area(ui, &mut a.feature, "Feature", 2);
            if primary_if(ui, true, "Done").clicked() { self.editing[2] = false; }
            return;
        } else {
            fitted(ui, &a.name, font(BOLD, 16.0), theme().ink);
            label(ui, format!("Base thresholds {} / {}, base score {}", a.major, a.severe, a.score));
            if !a.feature.is_empty() { rich_sized(ui, &a.feature, 14.0, theme().ink); }
            if a.tier > tier { warn(ui, format!("Tier {} is above your current tier.", a.tier)); }
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            if quiet(ui, if a.is_empty() { "Choose" } else { "Change" }).clicked() { self.dialog = Some(Dialog::Armor(Filter::default())); }
            if a.is_empty() { return; }
            if quiet(ui, "Edit").clicked() { self.editing[2] = true; }
            if quiet(ui, "Take off").clicked() { *a = Armor::default(); }
        });
    }

    fn inventory_panel(&mut self, ui: &mut Ui) {
        let mut remove = None;
        for (i, item) in self.ch.items.iter_mut().enumerate() {
            ui.push_id(i, |ui| ui.horizontal(|ui| {
                let w = ui.available_width() - 172.0;
                field(ui, &mut item.name, "Item", w).tip(&item.text);
                stepper(ui, &mut item.qty, 0..=99, false);
                if quiet(ui, "Remove").clicked() { remove = Some(i); }
            }));
        }
        if let Some(i) = remove { self.ch.items.remove(i); }
        ui.horizontal(|ui| {
            if button(ui, "Add from the item list").clicked() { self.dialog = Some(Dialog::Item(Filter::default())); }
            if button(ui, "Add your own").clicked() { self.ch.items.push(Item::default()); }
        });
        let c = &mut self.ch;
        if c.spare.iter().any(|w| !w.is_empty()) {
            ui.add_space(4.0);
            small_strong(ui, "Spare weapons");
        }
        for (i, s) in c.spare.iter_mut().enumerate().filter(|(_, s)| !s.is_empty()) {
            ui.push_id(("spare", i), |ui| ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                if quiet(ui, "Drop").clicked() { *s = Weapon::default(); }
                if quiet(ui, "Secondary").clicked() { std::mem::swap(s, &mut c.secondary); }
                if quiet(ui, "Primary").clicked() { std::mem::swap(s, &mut c.primary); }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| fitted(ui, format!("{}, {}, {} {}", s.name, s.range, s.damage, s.kind), body(BODY), theme().ink).tip(&s.feature));
            }));
        }
    }
}

pub(crate) fn rest(pause: Pause) -> Dialog {
    Dialog::Rest { pause, moves: [0, 1, 3], together: true, efficient: true }
}
