//! The level-up screen.
use super::create::card_face;
use super::theme::{BODY, body, theme};
use super::widgets::*;
use crate::app::{App, CardTarget, Dialog, Filter, Screen, Tab};
use crate::character::capitalize;
use crate::level::{self, Advance, Pick, Plan};
use crate::rules::{TRAITS, feature_text};
use egui::{Color32, CursorIcon, Rect, Sense, Stroke, StrokeKind, Ui, vec2};

/// Advancement slots as small boxes, right-aligned in 54 points. Boxed pairs use both choices.
pub(crate) fn paint_slots(ui: &Ui, at: egui::Pos2, slots: i32, marked: i32, planned: i32, boxed: bool) {
    let (t, s) = (theme(), 13.0);
    for i in 0..slots {
        let r = Rect::from_min_size(at + vec2((3 - slots + i) as f32 * (s + 4.0), 0.0), vec2(s, s));
        let (fill, line) = if i < marked { (t.soft, t.soft) } else if i < marked + planned { (t.hope, t.hope) } else { (Color32::TRANSPARENT, t.soft) };
        ui.painter().rect(r, 2.0, fill, Stroke::new(1.5, line), StrokeKind::Middle);
    }
    if boxed { ui.painter().rect_stroke(Rect::from_min_size(at + vec2(13.0, -4.0), vec2(38.0, 21.0)), 2.0, Stroke::new(1.5, t.soft), StrokeKind::Middle); }
}

impl App {
    pub(crate) fn view_level_up(&mut self, ui: &mut Ui) {
        let screen = ui.ctx().content_rect();
        let (main, foot) = screen.split_top_bottom_at_y(screen.bottom() - 62.0);
        let (left, right) = main.split_left_right_at_x(main.left() + (main.width() * 0.42).min(460.0));
        ui.painter().rect_filled(left, 0.0, theme().panel);
        scroll_region(ui, "advancements", left, vec2(24.0, 20.0), |ui| self.advancement_list(ui));
        scroll_region(ui, "plan", right, vec2(26.0, 20.0), |ui| self.plan_details(ui));
        let next = self.ch.level + 1;
        region(ui, "foot", foot, vec2(24.0, 14.0), |ui| ui.horizontal(|ui| {
            if button(ui, "Cancel").clicked() { self.screen = Screen::Sheet; }
            let problem = level::validate(self.rules, &self.ch, &self.plan);
            if primary_if(ui, problem.is_ok(), format!("Reach level {next}")).clicked() {
                level::apply(self.rules, &mut self.ch, &self.plan);
                self.plan = Plan::default();
                self.screen = Screen::Sheet;
                self.tab = Tab::Sheet;
                self.toast(format!("Level {next} reached. Damage thresholds went up by 1."));
            }
            if let Err(why) = problem { text(ui, why, body(BODY), theme().soft); }
        }));
    }

    fn advancement_list(&mut self, ui: &mut Ui) {
        let (c, next, t) = (&self.ch, self.ch.level + 1, theme());
        heading(ui, format!("Level {next}"), 32.0);
        label(ui, "Choose two advancements. Boxed pairs use both choices.");
        for tier in (2..=crate::character::tier_of(next)).rev() {
            ui.add_space(8.0);
            heading(ui, format!("Tier {tier}"), 20.0);
            ui.spacing_mut().item_spacing.y = 2.0;
            for kind in Advance::ALL {
                let slots = kind.slots(c, tier);
                if slots == 0 { continue; }
                let here = |p: &Pick| p.tier == tier && p.kind == kind;
                let picked = self.plan.picks.iter().filter(|p| here(p)).count() as i32;
                let open = level::check(c, next, tier, kind, &self.plan.picks);
                let usable = open.is_ok() || picked > 0;
                let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 29.0), if usable { Sense::click() } else { Sense::hover() });
                if usable && (r.hovered() || r.has_focus()) { ui.painter().rect_filled(rect, 3.0, t.raised); }
                paint_slots(ui, rect.min + vec2(6.0, 8.0), slots, c.advances[tier as usize - 2][kind as usize], picked * kind.cost(), kind.cost() == 2);
                paint_fitted(ui, rect.min + vec2(68.0, 5.0), kind.text(), body(BODY), if usable { t.ink } else { t.faint }, rect.width() - 72.0);
                let r = if usable { r.on_hover_cursor(CursorIcon::PointingHand) } else { r.tip(open.err().unwrap_or("")) };
                if r.clicked() {
                    // A second click takes the pick back, unless the row has room for another.
                    if open.is_ok() && (picked == 0 || slots > kind.cost()) {
                        self.plan.picks.push(Pick::new(tier, kind));
                    } else if let Some(i) = self.plan.picks.iter().rposition(here) {
                        self.plan.picks.remove(i);
                    }
                }
            }
        }
    }

    fn plan_details(&mut self, ui: &mut Ui) {
        let next = self.ch.level + 1;
        if level::is_achievement(next) {
            heading(ui, "New tier", 24.0);
            let clears = if level::clears_traits(next) { " Marks on your traits are cleared." } else { "" };
            rich_soft(ui, &format!("Your Proficiency increases by 1 and you gain a new Experience at +2.{clears}"));
            field(ui, &mut self.plan.new_experience, "Name the new Experience", 420.0);
            ui.add_space(14.0);
        }
        if self.plan.picks.is_empty() {
            heading(ui, "Advancements", 24.0);
            label(ui, "Pick two from the list on the left.");
            ui.add_space(14.0);
        }
        let mut remove = None;
        for i in 0..self.plan.picks.len() {
            ui.push_id(i, |ui| {
                ui.horizontal(|ui| {
                    strong(ui, self.plan.picks[i].kind.text());
                    if quiet(ui, "Undo").clicked() { remove = Some(i); }
                });
                self.pick_details(ui, i);
            });
            ui.add_space(14.0);
        }
        if let Some(i) = remove { self.plan.picks.remove(i); }

        heading(ui, "New domain card", 24.0);
        label(ui, "Every level grants a card at your level or lower.");
        self.card_slot(ui, CardTarget::PlanMain);
        ui.add_space(14.0);
        heading(ui, "Exchange a card", 24.0);
        label(ui, "Optional: swap one card you have for another of the same level or lower.");
        let mine: Vec<String> = std::iter::once(String::new()).chain(self.ch.cards.iter().filter(|k| self.rules.card(&k.name).is_some()).map(|k| k.name.clone())).collect();
        if choice(ui, "swap", &mut self.plan.swap_out, mine, "Keep all cards", 280.0) { self.plan.swap_in.clear(); }
        if !self.plan.swap_out.is_empty() { self.card_slot(ui, CardTarget::PlanSwap); }
        for (sub, what) in [("Beastbound", "pick a training option on the Companion tab"), ("Martial Artist", "learn a new stance on the Features tab")] {
            if self.ch.has_sub(sub) { ui.add_space(12.0); label(ui, format!("Remember to {what} afterwards.")); }
        }
    }

    fn pick_details(&mut self, ui: &mut Ui, i: usize) {
        let resets = level::clears_traits(self.ch.level + 1);
        let taken: Vec<usize> = self.plan.picks.iter().enumerate().filter(|(j, p)| *j != i && p.kind == Advance::Traits).flat_map(|(_, p)| p.pair).flatten().collect();
        let c = &self.ch;
        let pick = &mut self.plan.picks[i];
        match pick.kind {
            Advance::Traits => { ui.horizontal_wrapped(|ui| for t in 0..6 {
                let on = pick.pair.contains(&Some(t));
                let open = on || (!taken.contains(&t) && (resets || !c.trait_marked[t]));
                ui.add_enabled_ui(open, |ui| if chip(ui, format!("{} {}", TRAITS[t], signed(c.traits[t])), on).clicked() { pick.toggle(t); });
            }); }
            Advance::Experience => { ui.horizontal_wrapped(|ui| for (e, exp) in c.experiences.iter().enumerate() {
                let name = if exp.name.is_empty() { "Experience" } else { &exp.name };
                if chip(ui, format!("{name} {}", signed(exp.bonus)), pick.pair.contains(&Some(e))).clicked() { pick.toggle(e); }
            }); }
            Advance::Card => self.card_slot(ui, CardTarget::PlanExtra(i)),
            Advance::Subclass => if let Some(s) = self.rules.subclass(&c.subclass) && let Some((_, f)) = s.stages().get(c.subclass_stage) { rich_soft(ui, &feature_text(*f)); },
            Advance::Multiclass => {
                let own = self.rules.class(&c.class);
                let mut changed = false;
                ui.horizontal(|ui| {
                    let classes = self.rules.classes.iter().map(|k| &k.name).filter(|n| **n != c.class);
                    if choice(ui, "class", &mut pick.class, classes, "Class", 190.0) {
                        pick.domain.clear();
                        pick.sub.clear();
                        changed = true;
                    }
                    if let Some(k) = self.rules.class(&pick.class) {
                        let domains = k.domains.iter().filter(|d| own.is_none_or(|o| !o.domains.contains(d)));
                        let mut shown = capitalize(&pick.domain);
                        if choice(ui, "domain", &mut shown, domains.map(|d| capitalize(d)), "Domain", 150.0) {
                            pick.domain = shown.to_lowercase();
                            changed = true;
                        }
                        let subs = self.rules.subclasses.iter().filter(|s| s.class == k.name).map(|s| &s.name);
                        choice(ui, "sub", &mut pick.sub, subs, "Foundation card", 230.0);
                    }
                });
                if let Some(k) = self.rules.class(&pick.class) {
                    let sub = self.rules.subclass(&pick.sub).map_or(&[][..], |s| &s.foundation);
                    rich_soft(ui, &feature_text(k.features.iter().chain(sub)));
                }
                // Cards chosen from the old domain may no longer be allowed.
                if changed { self.plan.card.clear(); }
            }
            _ => {}
        }
    }

    fn card_slot(&mut self, ui: &mut Ui, target: CardTarget) {
        let name = match target {
            CardTarget::PlanMain => self.plan.card.as_str(),
            CardTarget::PlanExtra(i) => self.plan.picks[i].card.as_str(),
            CardTarget::PlanSwap => self.plan.swap_in.as_str(),
            CardTarget::Add => "",
        };
        if let Some(d) = self.rules.card(name) {
            ui.allocate_ui(vec2(ui.available_width().min(330.0), 0.0), |ui| egui::Frame::new().fill(theme().panel).corner_radius(4).show(ui, |ui| card_face(ui, d, false, |_| {})));
        }
        if button(ui, if name.is_empty() { "Choose a card" } else { "Change card" }).clicked() { self.dialog = Some(Dialog::Card(target, Filter::default())); }
       
    }
}
