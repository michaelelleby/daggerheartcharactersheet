//! Guided character creation, following the steps in the SRD.
use super::theme::{BODY, BOLD, HEAD, SMALL, body, domain_color, font, theme};
use super::widgets::*;
use crate::app::{App, Dialog, Filter, Hand, Screen};
use crate::character::{Armor, Card, Character, Experience, Item, Weapon, capitalize};
use crate::rules::{ClassDef, Feature, HeritageDef, TRAIT_VERBS, TRAITS, feature_text, find};
use egui::{Color32, CursorIcon, Rect, Response, Sense, Ui, vec2};

const STEPS: [&str; 8] = ["Class", "Subclass", "Heritage", "Traits", "Equipment", "Experiences", "Domain cards", "Story"];

/// A selectable tile: a coloured edge, a heading with a note, and rich text.
#[expect(clippy::too_many_arguments, reason = "each part of the tile is independent")]
fn option(ui: &mut Ui, tile: &Response, name: &str, note: &str, body_text: &str, selected: bool, color: Color32, extra: impl FnOnce(&mut Ui)) -> Look {
    let content = tile_content(ui, |ui| {
        ui.horizontal(|ui| {
            heading(ui, name, 20.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| label(ui, note));
        });
        rich_soft(ui, body_text);
        extra(ui);
        ui.min_rect()
    });
    let edge = Rect::from_min_max(content.min - vec2(14.0, 0.0), egui::pos2(content.min.x - 9.0, tile.rect.bottom().max(content.bottom()) - 10.0));
    ui.painter().rect_filled(edge, 2.0, color);
    let _ = tile.clone().on_hover_cursor(CursorIcon::PointingHand);
    Look::choice(tile, selected)
}
fn book(source: &str) -> &'static str {
    if source == "hf" { "Hope & Fear" } else { "" }
}

impl App {
    /// Two cards, plus one for a foundation card that says so (School of Knowledge).
    fn starting_cards(&self) -> usize {
        let extra = self.rules.subclass(&self.ch.subclass).map_or(0, |s| s.foundation.iter().filter(|f| contains(&f.text, "take an additional domain card")).count());
        2 + extra
    }
    /// What a step still needs.
    fn step_problem(&self, step: usize) -> Result<(), String> {
        let c = &self.ch;
        let need = |ok: bool, why: &str| if ok { Ok(()) } else { Err(why.to_owned()) };
        match step {
            0 => need(!c.class.is_empty(), "Choose a class."),
            1 => need(!c.subclass.is_empty(), "Choose a subclass."),
            2 => {
                need(!c.ancestry.is_empty(), "Choose an ancestry.")?;
                need(!self.mixed || !c.ancestry2.is_empty(), "Choose the second ancestry.")?;
                need(!c.community.is_empty(), "Choose a community.")
            }
            3 => {
                let mut t = c.traits;
                t.sort();
                need(t == [-1, 0, 0, 1, 1, 2], "Use each of +2, +1, +1, 0, 0 and −1 once.")
            }
            5 => need(c.experiences.iter().all(|e| !e.name.trim().is_empty()), "Name both Experiences."),
            6 => {
                let n = self.starting_cards();
                need(c.cards.len() == n, if n == 3 { "Choose three cards." } else { "Choose two cards." })
            }
            7 => need(!c.name.trim().is_empty(), "Give your character a name."),
            _ => Ok(()),
        }
    }

    pub(crate) fn view_create(&mut self, ui: &mut Ui) {
        let screen = ui.ctx().content_rect();
        let (side, foot) = screen.split_left_right_at_x(screen.left() + 210.0);
        let (main, foot) = foot.split_top_bottom_at_y(foot.bottom() - 62.0);
        ui.painter().rect_filled(side, 0.0, theme().panel);
        region(ui, "steps", side, vec2(16.0, 20.0), |ui| self.step_list(ui));
        if self.screen != Screen::Create { return; }
        scroll_region(ui, ("create", self.step), main, vec2(28.0, 22.0), |ui| match self.step {
            0 => self.step_class(ui),
            1 => self.step_subclass(ui),
            2 => self.step_heritage(ui),
            3 => self.step_traits(ui),
            4 => self.step_equipment(ui),
            5 => self.step_experiences(ui),
            6 => self.step_cards(ui),
            _ => self.step_story(ui),
        });
        region(ui, "foot", foot, vec2(28.0, 14.0), |ui| ui.horizontal(|ui| {
            if self.step > 0 && button(ui, "Back").clicked() { self.step -= 1; }
            let problem = self.step_problem(self.step);
            let last = self.step == 7;
            if primary_sized(ui, problem.is_ok(), if last { "Create character" } else { "Next" }, vec2(if last { 150.0 } else { 110.0 }, 0.0)).clicked() {
                if last { self.finish_creation(); } else { self.step += 1; }
            }
            if let Err(why) = problem { text(ui, why, body(BODY), theme().soft); }
        }));
    }

    fn step_list(&mut self, ui: &mut Ui) {
        let t = theme();
        heading(ui, "New character", 24.0);
        ui.add_space(8.0);
        let reach = (0..7).take_while(|s| self.step_problem(*s).is_ok()).count();
        for (i, name) in STEPS.iter().enumerate() {
            let sense = if i <= reach { Sense::click() } else { Sense::hover() };
            let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), sense);
            let here = i == self.step;
            if here { ui.painter().rect_filled(rect, 3.0, t.accent); } else if r.hovered() && i <= reach { ui.painter().rect_filled(rect, 3.0, t.raised); }
            let color = if here { Color32::WHITE } else if i <= reach { t.ink } else { t.faint };
            let f = if here || i < reach { font(BOLD, 15.5) } else { body(15.5) };
            ui.painter().text(rect.left_center() + vec2(12.0, 0.0), egui::Align2::LEFT_CENTER, *name, f, color);
            if i <= reach && r.on_hover_cursor(CursorIcon::PointingHand).clicked() { self.step = i; }
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| if button(ui, "Cancel").clicked() {
            self.screen = Screen::Library;
            self.ch = Character::default();
        });
    }

    fn step_class(&mut self, ui: &mut Ui) {
        heading(ui, "Choose a class", 28.0);
        let mut chosen = None;
        masonry(ui, "classes", self.rules.classes.len(), 290.0, true, |ui, i, tile| {
            let d = &self.rules.classes[i];
            if tile.clicked() { chosen = Some(d); }
            option(ui, tile, &d.name, book(&d.source), &d.text, self.ch.class == d.name, domain_color(&d.domains[0]), |ui| {
                small_strong(ui, format!("{} and {}, Evasion {}, HP {}", capitalize(&d.domains[0]), capitalize(&d.domains[1]), d.evasion, d.hp));
            })
        });
        if let Some(d) = chosen && self.ch.class != d.name {
            // Keep what doesn't depend on the class.
            self.ch = Character {
                class: d.name.clone(), name: self.ch.name.clone(), pronouns: self.ch.pronouns.clone(), look: self.ch.look.clone(), experiences: self.ch.experiences.clone(),
                ancestry: self.ch.ancestry.clone(), ancestry2: self.ch.ancestry2.clone(), community: self.ch.community.clone(), ..Character::default()
            };
            self.gear = [0; 2];
        }
    }

    fn step_subclass(&mut self, ui: &mut Ui) {
        heading(ui, "Choose a subclass", 28.0);
        let subs: Vec<_> = self.rules.subclasses.iter().filter(|s| s.class == self.ch.class).collect();
        let mut chosen = None;
        masonry(ui, "subclasses", subs.len(), 370.0, false, |ui, i, tile| {
            let s = subs[i];
            if tile.clicked() { chosen = Some(s.name.clone()); }
            let spell = s.spellcast().map_or("none", |t| TRAITS[t]);
            let body = format!("{}\n\x02Spellcast trait:\x02 {spell}\n{}", s.text, feature_text(&s.foundation));
            option(ui, tile, &s.name, "", &body, self.ch.subclass == s.name, theme().accent, |_| {})
        });
        if let Some(name) = chosen {
            self.ch.subclass = name;
            self.ch.cards.truncate(self.starting_cards());
        }
        if let Some(d) = self.class_def() {
            ui.add_space(14.0);
            heading(ui, format!("{} features", d.name), 22.0);
            ui.set_max_width(820.0);
            rich(ui, &format!("{}\n\x02{} (Hope feature):\x02 {}", feature_text(&d.features), d.hope.name, d.hope.text));
        }
    }
    pub(crate) fn class_def(&self) -> Option<&'static ClassDef> {
        self.rules.class(&self.ch.class)
    }

    fn step_heritage(&mut self, ui: &mut Ui) {
        heading(ui, "Choose your heritage", 28.0);
        ui.horizontal(|ui| {
            if chip(ui, "One ancestry", !self.mixed).clicked() {
                self.mixed = false;
                self.ch.ancestry2.clear();
            }
            if chip(ui, "Mixed ancestry", self.mixed).clicked() { self.mixed = true; }
        });
        if self.mixed { label(ui, "The first ancestry gives its first feature, the second ancestry gives its second feature."); }
        // `only` limits the shown features to one, for mixed ancestry.
        let grid = |ui: &mut Ui, salt: &str, list: &[HeritageDef], value: &mut String, only: Option<usize>| {
            masonry(ui, salt, list.len(), 320.0, false, |ui, i, tile| {
                let h = &list[i];
                if tile.clicked() { value.clone_from(&h.name); }
                let shown: Vec<&Feature> = h.features.iter().enumerate().filter(|(i, _)| only.is_none_or(|o| o == *i)).map(|(_, f)| f).collect();
                option(ui, tile, &h.name, book(&h.source), &feature_text(shown), *value == h.name, theme().accent, |_| {})
            });
            ui.add_space(14.0);
        };
        heading(ui, if self.mixed { "First ancestry" } else { "Ancestry" }, 22.0);
        grid(ui, "ancestry", &self.rules.ancestries, &mut self.ch.ancestry, self.mixed.then_some(0));
        if self.mixed {
            heading(ui, "Second ancestry", 22.0);
            grid(ui, "ancestry2", &self.rules.ancestries, &mut self.ch.ancestry2, Some(1));
        }
        heading(ui, "Community", 22.0);
        grid(ui, "community", &self.rules.communities, &mut self.ch.community, None);
    }

    fn step_traits(&mut self, ui: &mut Ui) {
        let Some(class) = self.class_def() else { return };
        heading(ui, "Assign your traits", 28.0);
        label(ui, "Give each trait one of these values: +2, +1, +1, 0, 0, −1.");
        if button(ui, format!("Use the suggested spread for {}", class.name)).clicked() { self.ch.traits = class.suggested.trait_values(); }
        ui.add_space(8.0);
        let spell = self.rules.subclass(&self.ch.subclass).and_then(|s| s.spellcast());
        egui::Grid::new("traits").spacing([24.0, 12.0]).show(ui, |ui| for i in 0..6 {
            heading(ui, TRAITS[i], 20.0);
            label(ui, TRAIT_VERBS[i].join(", "));
            ui.horizontal(|ui| for n in [2, 1, 0, -1] {
                if chip(ui, if n == 0 { "0".into() } else { signed(n) }, self.ch.traits[i] == n).clicked() { self.ch.traits[i] = n; }
            });
            if spell == Some(i) { text(ui, "Spellcast trait", body(SMALL), theme().stress); }
            ui.end_row();
        });
    }

    fn step_equipment(&mut self, ui: &mut Ui) {
        let Some(class) = self.class_def() else { return };
        ui.set_max_width(760.0);
        heading(ui, "Choose your equipment", 28.0);
        if button(ui, format!("Use the suggested set for {}", class.name)).clicked() {
            let weapon = |n: &str| find(&self.rules.weapons, n).map(Weapon::from).unwrap_or_default();
            self.ch.primary = weapon(&class.suggested.primary);
            self.ch.secondary = weapon(&class.suggested.secondary);
            self.ch.armor = find(&self.rules.armors, &class.suggested.armor).map(Armor::from).unwrap_or_default();
        }
        ui.add_space(4.0);
        for (hand, title) in [(Hand::Primary, "Primary weapon"), (Hand::Secondary, "Secondary weapon")] {
            if hand == Hand::Secondary && !self.ch.primary.is_empty() && self.ch.primary.hands == 2 {
                label(ui, "A two-handed primary weapon leaves no hand for a secondary weapon.");
                continue;
            }
            let w = self.weapon(hand).clone();
            let facts = format!("{}, {}, {} {}, {}", w.trait_name, w.range, w.damage, w.kind, if w.hands == 2 { "two-handed" } else { "one-handed" });
            match panel(ui, title, |ui| gear_slot(ui, &w.name, &facts, &w.feature)) {
                Some(true) => self.dialog = Some(Dialog::Weapon(hand, Filter::default())),
                Some(false) => *self.weapon(hand) = Weapon::default(),
                None => {}
            }
        }
        let a = self.ch.armor.clone();
        match panel(ui, "Armor", |ui| gear_slot(ui, &a.name, &format!("Thresholds {} / {}, score {}", a.major, a.severe, a.score), &a.feature)) {
            Some(true) => self.dialog = Some(Dialog::Armor(Filter::default())),
            Some(false) => self.ch.armor = Armor::default(),
            None => {}
        }
        panel(ui, "Inventory", |ui| {
            text(ui, format!("{}, and a handful of gold", class.take.join(", ")), body(BODY), theme().ink);
            for (slot, (title, list)) in [("Also take one of these", &class.choice_a), ("And one of these", &class.choice_b)].into_iter().enumerate() {
                label(ui, title);
                ui.horizontal_wrapped(|ui| for (i, name) in list.iter().enumerate() {
                    if chip(ui, name, self.gear[slot] == i).clicked() { self.gear[slot] = i; }
                });
            }
        });
    }

    fn step_experiences(&mut self, ui: &mut Ui) {
        ui.set_max_width(700.0);
        heading(ui, "Name two Experiences", 28.0);
        rich_soft(ui, "A word or phrase for something your character has lived through or trained in, such as \x03Royal Archivist\x03, \x03Raised by Smugglers\x03 or \
                       \x03This Is Not a Negotiation\x03. Spend a Hope to add its bonus to a roll where it fits.");
        ui.add_space(6.0);
        let clank = self.has_feature("Purposeful Design");
        for i in 0..2 {
            ui.horizontal(|ui| {
                field(ui, &mut self.ch.experiences[i].name, ["First Experience", "Second Experience"][i], 420.0);
                strong(ui, if clank && self.purpose == i { "+3" } else { "+2" });
                if clank && chip(ui, "Purposeful Design", self.purpose == i).tip("The Experience that fits what you were made for gets +1.").clicked() { self.purpose = i; }
            });
        }
    }
    pub(crate) fn has_feature(&self, name: &str) -> bool {
        crate::stats::active_features(self.rules, &self.ch).iter().any(|(f, _)| f.name == name)
    }

    fn step_cards(&mut self, ui: &mut Ui) {
        let n = self.starting_cards();
        heading(ui, if n == 3 { "Choose three domain cards" } else { "Choose two domain cards" }, 28.0);
        if n == 3 { label(ui, "Your subclass grants an additional card."); }
        let Some(class) = self.class_def() else { return };
        let cards: Vec<_> = self.rules.cards.iter().filter(|k| k.level == 1 && class.domains.contains(&k.domain)).collect();
        masonry(ui, "cards", cards.len(), 300.0, false, |ui, i, tile| {
            let at = self.ch.cards.iter().position(|k| k.name == cards[i].name);
            card_face(ui, cards[i], false, |_| {});
            if tile.clone().on_hover_cursor(CursorIcon::PointingHand).clicked() {
                if let Some(at) = at {
                    self.ch.cards.remove(at);
                } else {
                    if self.ch.cards.len() >= n { self.ch.cards.remove(0); }
                    self.ch.cards.push(Card::new(&cards[i].name));
                }
            }
            Look::choice(tile, at.is_some())
        });
    }

    fn step_story(&mut self, ui: &mut Ui) {
        let Some(class) = self.class_def() else { return };
        ui.set_max_width(760.0);
        heading(ui, "Tell their story", 28.0);
        ui.horizontal(|ui| {
            field(ui, &mut self.ch.name, "Name", 470.0);
            let w = ui.available_width();
            field(ui, &mut self.ch.pronouns, "Pronouns", w);
        });
        area(ui, &mut self.ch.look, "Clothes, eyes, body, skin, attitude", 3);
        for (title, hint, questions, answers) in [
            ("Background", "Answer any of these, or leave them for later.", &class.questions, &mut self.ch.answers),
            ("Connections", "Questions to ask the other players.", &class.connections, &mut self.ch.bonds),
        ] {
            ui.add_space(6.0);
            heading(ui, title, 20.0);
            label(ui, hint);
            for (q, a) in questions.iter().zip(answers) {
                rich(ui, q);
                area(ui, a, "", 2);
            }
        }
    }

    fn finish_creation(&mut self) {
        let Some(class) = self.class_def() else { return };
        let give = |n: &str| Item { name: n.into(), text: find(&self.rules.items, n).map(|d| d.text.clone()).unwrap_or_default(), qty: 1 };
        let mut items: Vec<_> = class.take.iter().map(|n| give(n)).collect();
        items.extend([class.choice_a.get(self.gear[0]), class.choice_b.get(self.gear[1])].into_iter().flatten().map(|n| give(n)));
        if self.ch.community == "Wanderborne" { items.push(give("Nomadic Pack")); }
        self.ch.items = items;
        let clank = self.has_feature("Purposeful Design");
        for (i, e) in self.ch.experiences.iter_mut().enumerate() {
            *e = Experience { bonus: if clank && self.purpose == i { 3 } else { 2 }, ..e.clone() };
        }
        self.ch.name = self.ch.name.trim().into();
        // Fills cards such as Inspirational Words, which start charged after a rest.
        self.refresh();
        for moment in [crate::trackers::Moment::LongRest, crate::trackers::Moment::SessionStart] {
            crate::trackers::pass(self.rules, &mut self.ch, &self.stats, moment);
        }
        let path = self.save_new();
        self.open(&path);
    }
}

/// `Some(true)` to choose, `Some(false)` to remove.
fn gear_slot(ui: &mut Ui, name: &str, facts: &str, feature: &str) -> Option<bool> {
    if name.is_empty() {
        label(ui, "Nothing chosen");
    } else {
        text(ui, name, font(BOLD, 16.0), theme().ink);
        label(ui, facts);
        if !feature.is_empty() { rich_soft(ui, feature); }
    }
    ui.horizontal(|ui| {
        if button(ui, if name.is_empty() { "Choose" } else { "Change" }).clicked() { return Some(true); }
        if !name.is_empty() && button(ui, "Remove").clicked() { return Some(false); }
        None
    }).inner
}

/// A domain card. `extra` is drawn under the rules text.
pub(crate) fn card_face(ui: &mut Ui, d: &crate::rules::CardDef, dim: bool, extra: impl FnOnce(&mut Ui)) -> Response {
    use egui::{Align2, CornerRadius, Shape, Stroke};
    let t = theme();
    let mut color = domain_color(&d.domain);
    if dim { color = super::theme::mix(color, t.panel, 0.55); }
    let (rect, title) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click());
    ui.painter().rect_filled(rect, CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 }, color);
    let (a, w) = (rect.min, rect.width());
    let mut x = 14.0;
    if d.level > 0 {
        // Level on a flag at the left, recall cost in a circle at the right.
        let flag = [(12.0, 0.0), (42.0, 0.0), (42.0, 41.0), (27.0, 49.0), (12.0, 41.0)].map(|(x, y)| a + vec2(x, y));
        ui.painter().add(Shape::convex_polygon(flag.to_vec(), Color32::from_rgba_unmultiplied(14, 24, 30, 115), Stroke::NONE));
        ui.painter().text(a + vec2(27.0, 21.0), Align2::CENTER_CENTER, d.level.to_string(), font(HEAD, 21.0), Color32::WHITE);
        let c = a + vec2(w - 22.0, 22.0);
        ui.painter().circle_stroke(c, 12.0, Stroke::new(1.5, Color32::from_white_alpha(200)));
        ui.painter().text(c, Align2::CENTER_CENTER, d.recall.to_string(), font(BOLD, 14.0), Color32::WHITE);
        x = 54.0;
    }
    paint_fitted(ui, a + vec2(x, 8.0), &d.name, font(HEAD, 18.0), Color32::WHITE, w - x - 40.0);
    paint_fitted(ui, a + vec2(x, 32.0), format!("{} {}", capitalize(&d.domain), d.kind).trim(), body(12.5), Color32::from_white_alpha(220), w - x - 40.0);
    ui.add_space(-4.0);
    tile_content(ui, |ui| {
        rich_sized(ui, &d.text, 14.0, if dim { t.soft } else { t.ink });
        extra(ui);
    });
    title
}
