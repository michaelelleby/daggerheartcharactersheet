//! The controls and containers the sheet is made of.
use super::theme::{BODY, BOLD, BOLD_ITALIC, HEAD, ITALIC, SMALL, body, font, mix, theme};
use egui::{
    Align2, Button, Color32, ComboBox, Context, CornerRadius, CursorIcon, FontId, Frame, Galley, Id, Margin, Modal, Pos2, Rect, Response, RichText, ScrollArea,
    Sense, Shape, Stroke, StrokeKind, TextEdit, TextFormat, Ui, UiBuilder, Vec2, pos2, text::LayoutJob, vec2,
};
use std::ops::RangeInclusive;
use std::sync::Arc;

pub fn signed(n: i32) -> String {
    if n < 0 { format!("−{}", -n) } else { format!("+{n}") }
}
pub fn contains(hay: &str, needle: &str) -> bool {
    needle.is_empty() || hay.to_lowercase().contains(&needle.to_lowercase())
}

// ---- text ---------------------------------------------------------------------
pub fn text(ui: &mut Ui, s: impl Into<String>, font: FontId, color: Color32) -> Response {
    ui.label(RichText::new(s).font(font).color(color))
}
pub fn heading(ui: &mut Ui, s: impl Into<String>, size: f32) -> Response {
    text(ui, s, font(HEAD, size), theme().ink)
}
pub fn strong(ui: &mut Ui, s: impl Into<String>) -> Response {
    text(ui, s, font(BOLD, BODY), theme().ink)
}
pub fn small_strong(ui: &mut Ui, s: impl Into<String>) -> Response {
    text(ui, s, font(BOLD, SMALL), theme().soft)
}
pub fn label(ui: &mut Ui, s: impl Into<String>) -> Response {
    text(ui, s, body(SMALL), theme().soft)
}
pub fn warn(ui: &mut Ui, s: impl Into<String>) -> Response {
    text(ui, s, body(SMALL), theme().hp)
}
/// One line, shortened with an ellipsis to fit.
pub fn fitted(ui: &mut Ui, s: impl Into<String>, font: FontId, color: Color32) -> Response {
    ui.add(egui::Label::new(RichText::new(s).font(font).color(color)).truncate())
}
pub fn paint_fitted(ui: &Ui, at: Pos2, s: &str, font: FontId, color: Color32, width: f32) {
    let mut job = LayoutJob::single_section(s.into(), TextFormat::simple(font, color));
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    ui.painter().galley(at, galley, color);
}

/// Lays out rich text: \x02 toggles bold, \x03 toggles italic, lines are paragraphs and "• " starts a list item.
fn layout_rich(ui: &Ui, s: &str, width: f32, size: f32, color: Color32) -> (Vec<(Vec2, Arc<Galley>)>, f32) {
    let (mut bold, mut italic, mut y) = (false, false, 0.0);
    let mut out = Vec::new();
    for line in s.split('\n') {
        let plain = line.trim_start_matches(['\x02', '\x03']);
        let bullet = plain.starts_with("• ");
        let indent = if bullet { size * 0.9 } else { 0.0 };
        let line = if bullet { line.replacen("• ", "", 1) } else { line.to_owned() };
        let mut job = LayoutJob::default();
        job.wrap.max_width = width - indent;
        let mut run = String::new();
        let push = |job: &mut LayoutJob, run: &mut String, bold: bool, italic: bool| {
            let f = match (bold, italic) { (true, true) => font(BOLD_ITALIC, size), (true, _) => font(BOLD, size), (_, true) => font(ITALIC, size), _ => body(size) };
            if !run.is_empty() { job.append(run, 0.0, TextFormat { line_height: Some(size * 1.32), ..TextFormat::simple(f, color) }); }
            run.clear();
        };
        for ch in line.chars() {
            match ch {
                '\x02' => { push(&mut job, &mut run, bold, italic); bold = !bold; }
                '\x03' => { push(&mut job, &mut run, bold, italic); italic = !italic; }
                _ => run.push(ch),
            }
        }
        push(&mut job, &mut run, bold, italic);
        if job.text.is_empty() { continue; }
        if y > 0.0 { y += size * 0.32; }
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        if bullet {
            let dot = LayoutJob::single_section("•".into(), TextFormat { line_height: Some(size * 1.32), ..TextFormat::simple(body(size), color) });
            out.push((vec2(2.0, y), ui.fonts_mut(|f| f.layout_job(dot))));
        }
        let h = galley.size().y;
        out.push((vec2(indent, y), galley));
        y += h;
    }
    (out, y)
}
pub fn rich_sized(ui: &mut Ui, s: &str, size: f32, color: Color32) -> Response {
    let width = ui.available_width();
    let (parts, h) = layout_rich(ui, s, width, size, color);
    let (rect, response) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
    if ui.is_rect_visible(rect) {
        for (offset, galley) in parts { ui.painter().galley(rect.min + offset, galley, color); }
    }
    response
}
pub fn rich(ui: &mut Ui, s: &str) -> Response {
    rich_sized(ui, s, BODY, theme().ink)
}
pub fn rich_soft(ui: &mut Ui, s: &str) -> Response {
    rich_sized(ui, s, BODY, theme().soft)
}
pub trait Tip {
    /// A tooltip in rich text.
    fn tip(self, s: &str) -> Self;
}
impl Tip for Response {
    fn tip(self, s: &str) -> Self {
        if s.is_empty() { return self; }
        let show = |ui: &mut Ui| {
            let (parts, _) = layout_rich(ui, s, 340.0, BODY, theme().ink);
            ui.set_max_width(parts.iter().map(|(o, g)| o.x + g.size().x).fold(0.0, f32::max).ceil() + 1.0);
            rich(ui, s);
        };
        self.on_hover_ui(show).on_disabled_hover_ui(show)
    }
}

/// "As tall as it needs to be". A true infinity turns into NaN in some of egui's layouts.
pub const UNBOUNDED: f32 = 100_000.0;

// ---- containers -----------------------------------------------------------------
pub fn panel<R>(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let r = Frame::new().fill(theme().panel).corner_radius(4).inner_margin(Margin::symmetric(16, 12)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        if !title.is_empty() { heading(ui, title, 20.0); }
        add(ui)
    });
    ui.add_space(7.0);
    r.inner
}
/// Places content in a fixed rectangle of the window.
pub fn region<R>(ui: &mut Ui, salt: impl std::hash::Hash + std::fmt::Debug, rect: Rect, margin: Vec2, add: impl FnOnce(&mut Ui) -> R) -> R {
    let mut child = ui.new_child(UiBuilder::new().id_salt(salt).max_rect(rect.shrink2(margin)));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    add(&mut child)
}
/// Like [`region`], scrolling vertically. Each salt keeps its own position.
pub fn scroll_region<R>(ui: &mut Ui, salt: impl std::hash::Hash + std::fmt::Debug + Copy, rect: Rect, margin: Vec2, add: impl FnOnce(&mut Ui) -> R) -> R {
    region(ui, salt, rect, Vec2::ZERO, |ui| {
        ScrollArea::vertical().id_salt(salt).auto_shrink(false).show(ui, |ui| {
            Frame::new().inner_margin(Margin::symmetric(margin.x as i8, margin.y as i8)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let r = add(ui);
                ui.add_space(10.0);
                r
            }).inner
        }).inner
    })
}
/// A column: its width and what draws it.
pub type Column<'a, S> = (f32, &'a mut dyn FnMut(&mut Ui, &mut S));
/// Columns side by side.
pub fn columns<S>(ui: &mut Ui, state: &mut S, gap: f32, cols: &mut [Column<S>]) {
    let origin = ui.cursor().min;
    let (mut x, mut bottom) = (origin.x, origin.y);
    for (i, (w, add)) in cols.iter_mut().enumerate() {
        let rect = Rect::from_min_size(pos2(x, origin.y), vec2(*w, UNBOUNDED));
        let mut child = ui.new_child(UiBuilder::new().id_salt(("col", i)).max_rect(rect));
        add(&mut child, state);
        bottom = bottom.max(child.min_rect().bottom());
        x += *w + gap;
    }
    ui.allocate_rect(Rect::from_min_max(origin, pos2(x - gap, bottom)), Sense::hover());
}

/// How a tile looks once its content is known.
pub struct Look {
    pub fill: Color32,
    pub outline: Option<Color32>,
}
impl Look {
    pub fn plain() -> Self {
        Self { fill: theme().panel, outline: None }
    }
    pub fn choice(response: &Response, selected: bool) -> Self {
        let t = theme();
        let hot = response.hovered() || response.has_focus();
        Self { fill: if hot { mix(t.panel, t.raised, 0.6) } else { t.panel }, outline: if selected { Some(t.hope) } else if response.has_focus() { Some(t.stress) } else { None } }
    }
}

/// Tiles of equal width, each placed in the shortest column, or in even rows when `aligned`.
/// `tile` gets the response of the whole tile; controls drawn inside it take clicks first.
pub fn masonry(ui: &mut Ui, salt: &str, n: usize, min_width: f32, aligned: bool, mut tile: impl FnMut(&mut Ui, usize, &Response) -> Look) {
    const GAP: f32 = 12.0;
    let width = ui.available_width();
    let cols = (((width + GAP) / (min_width + GAP)) as usize).max(1);
    let w = ((width - (cols - 1) as f32 * GAP) / cols as f32).floor();
    let id = ui.scope_id().with(salt);
    // Heights are measured while drawing and remembered for the next pass.
    let mut heights: Vec<f32> = ui.data(|d| d.get_temp(id)).filter(|h: &Vec<f32>| h.len() == n).unwrap_or_else(|| vec![0.0; n]);
    let known = heights.clone();
    let origin = ui.cursor().min;
    let mut bottoms = vec![origin.y; cols];
    let mut changed = false;
    for i in 0..n {
        let col = if aligned { i % cols } else { (0..cols).min_by(|a, b| bottoms[*a].total_cmp(&bottoms[*b])).unwrap_or(0) };
        if aligned && col == 0 { let y = bottoms.iter().copied().fold(origin.y, f32::max); bottoms.fill(y); }
        let row_height = if aligned { let s = i - col; known[s..(s + cols).min(n)].iter().copied().fold(0.0, f32::max) } else { known[i] };
        let min = pos2(origin.x + col as f32 * (w + GAP), bottoms[col]);
        let mut rect = Rect::from_min_size(min, vec2(w, row_height.max(1.0)));
        let response = ui.interact(rect, id.with(i), Sense::click());
        if known[i] == 0.0 || ui.is_rect_visible(rect) {
            let background = ui.painter().add(Shape::Noop);
            let mut child = ui.new_child(UiBuilder::new().id_salt((salt, i)).max_rect(Rect::from_min_size(min, vec2(w, UNBOUNDED))));
            let look = tile(&mut child, i, &response);
            let h = child.min_rect().height().ceil();
            changed |= (h - known[i]).abs() > 0.5;
            heights[i] = h;
            rect.set_height(row_height.max(h));
            let radius = CornerRadius::same(4);
            ui.painter().set(background, Shape::rect_filled(rect, radius, look.fill));
            if let Some(c) = look.outline { ui.painter().rect_stroke(rect, radius, Stroke::new(2.5, c), StrokeKind::Inside); }
        }
        bottoms[col] = rect.bottom() + GAP;
    }
    let bottom = bottoms.iter().copied().fold(origin.y, f32::max) - if n > 0 { GAP } else { 0.0 };
    ui.allocate_rect(Rect::from_min_max(origin, pos2(origin.x + width, bottom.max(origin.y))), Sense::hover());
    if changed {
        ui.data_mut(|d| d.insert_temp(id, heights));
        ui.ctx().request_discard("tile heights changed");
    }
}
pub fn tile_content<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new().inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| { ui.set_width(ui.available_width()); add(ui) }).inner
}

/// A centred modal. Returns true when it should close (Escape or a click outside).
pub fn dialog(ctx: &Context, title: &str, width: f32, add: impl FnOnce(&mut Ui)) -> bool {
    let frame = Frame::new().fill(theme().panel).corner_radius(5).inner_margin(Margin::symmetric(22, 18));
    let screen = ctx.content_rect().size();
    let r = Modal::new(Id::unique(("dialog", title))).frame(frame).backdrop_color(Color32::from_rgba_unmultiplied(8, 16, 22, 150)).show(ctx, |ui| {
        ui.set_width(width.min(screen.x - 80.0));
        heading(ui, title, 25.0);
        add(ui);
    });
    r.should_close()
}
/// Height left for a list inside a tall dialog.
pub fn dialog_list_height(ctx: &Context) -> f32 {
    (ctx.content_rect().height() - 230.0).clamp(160.0, 620.0)
}

// ---- controls ---------------------------------------------------------------------
pub fn button(ui: &mut Ui, s: impl Into<String>) -> Response {
    button_if(ui, true, s)
}
pub fn button_if(ui: &mut Ui, enabled: bool, s: impl Into<String>) -> Response {
    ui.add_enabled(enabled, Button::new(RichText::new(s).color(theme().ink))).on_hover_cursor(CursorIcon::PointingHand)
}
pub fn primary_if(ui: &mut Ui, enabled: bool, s: impl Into<String>) -> Response {
    primary_sized(ui, enabled, s, Vec2::ZERO)
}
pub fn primary_sized(ui: &mut Ui, enabled: bool, s: impl Into<String>, size: Vec2) -> Response {
    let b = Button::new(RichText::new(s).font(font(BOLD, BODY)).color(Color32::WHITE)).fill(theme().accent).min_size(size);
    if size.x == 0.0 { return ui.add_enabled(enabled, b).on_hover_cursor(CursorIcon::PointingHand); }
    // Wide buttons centre their text.
    let size = size.max(vec2(size.x, ui.spacing().interact_size.y));
    ui.allocate_ui_with_layout(size, egui::Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| ui.add_enabled(enabled, b)).inner.on_hover_cursor(CursorIcon::PointingHand)
}
/// A text-only button for secondary actions.
pub fn quiet(ui: &mut Ui, s: impl Into<String>) -> Response {
    quiet_if(ui, true, s)
}
pub fn quiet_if(ui: &mut Ui, enabled: bool, s: impl Into<String>) -> Response {
    ui.scope(|ui| {
        ui.spacing_mut().button_padding.x = 5.0;
        ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        ui.add_enabled(enabled, Button::new(RichText::new(s).color(theme().soft))).on_hover_cursor(CursorIcon::PointingHand)
    }).inner
}
pub fn chip(ui: &mut Ui, s: impl Into<String>, on: bool) -> Response {
    chip_colored(ui, s, on, theme().accent)
}
pub fn chip_colored(ui: &mut Ui, s: impl Into<String>, on: bool, color: Color32) -> Response {
    // White text on a filled chip; darken light fills until it is readable.
    let fill = if on { readable(color) } else { theme().raised };
    let text = RichText::new(s).color(if on { Color32::WHITE } else { theme().ink });
    ui.add(Button::new(text).fill(fill).corner_radius(13)).on_hover_cursor(CursorIcon::PointingHand)
}
/// Darkens a colour until white text on it is easy to read.
pub fn readable(mut c: Color32) -> Color32 {
    let light = |c: Color32| 0.299 * f32::from(c.r()) + 0.587 * f32::from(c.g()) + 0.114 * f32::from(c.b());
    while light(c) > 118.0 { c = mix(c, Color32::BLACK, 0.08); }
    c
}
pub fn field(ui: &mut Ui, v: &mut String, hint: &str, width: f32) -> Response {
    ui.add(TextEdit::singleline(v).hint_text(hint).desired_width(width - 14.0).margin(Margin::symmetric(7, 5)))
}
pub fn area(ui: &mut Ui, v: &mut String, hint: &str, rows: usize) -> Response {
    let w = ui.available_width();
    ui.add(TextEdit::multiline(v).hint_text(hint).desired_width(w - 14.0).desired_rows(rows).margin(Margin::symmetric(7, 5)))
}
pub fn stepper(ui: &mut Ui, v: &mut i32, range: RangeInclusive<i32>, plus: bool) -> bool {
    let old = *v;
    let size = vec2(92.0, 26.0);
    ui.allocate_ui_with_layout(size, egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_size(size);
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.spacing_mut().button_padding.x = 0.0;
        if ui.add_enabled(*v > *range.start(), Button::new("−").min_size(vec2(26.0, 26.0))).on_hover_cursor(CursorIcon::PointingHand).clicked() { *v -= 1; }
        let (rect, _) = ui.allocate_exact_size(vec2(40.0, 26.0), Sense::hover());
        let s = if plus { signed(*v) } else { v.to_string() };
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, s, font(BOLD, 15.5), theme().ink);
        if ui.add_enabled(*v < *range.end(), Button::new("+").min_size(vec2(26.0, 26.0))).on_hover_cursor(CursorIcon::PointingHand).clicked() { *v += 1; }
    });
    *v != old
}
/// A drop-down. An empty option shows as the hint.
pub fn choice<S: AsRef<str>>(ui: &mut Ui, salt: &str, v: &mut String, options: impl IntoIterator<Item = S>, hint: &str, width: f32) -> bool {
    let mut changed = false;
    let shown = if v.is_empty() { RichText::new(hint).color(theme().faint) } else { RichText::new(v.as_str()).color(theme().ink) };
    ComboBox::from_id_salt(salt).width(width).height(420.0).truncate().selected_text(shown).show_ui(ui, |ui| {
        for o in options {
            let o = o.as_ref();
            if ui.selectable_label(o == v, if o.is_empty() { hint } else { o }).clicked() && o != v {
                *v = o.to_owned();
                changed = true;
            }
        }
    });
    changed
}

#[derive(Clone, Copy, PartialEq)]
pub enum Pip { Slot, Diamond, Shield, Coin, Dot }

fn shield(rect: Rect) -> Vec<Pos2> {
    let (a, b, w, h) = (rect.min, rect.max, rect.width(), rect.height());
    let mut p = vec![a, pos2(b.x, a.y)];
    let mut curve = |p0: Pos2, p1: Pos2, p2: Pos2| {
        for i in 0..=10 {
            let t = i as f32 / 10.0;
            let u = 1.0 - t;
            p.push(pos2(u * u * p0.x + 2.0 * u * t * p1.x + t * t * p2.x, u * u * p0.y + 2.0 * u * t * p1.y + t * t * p2.y));
        }
    };
    let tip = pos2(a.x + w / 2.0, b.y);
    curve(pos2(b.x, a.y + h * 0.55), pos2(b.x - w * 0.06, a.y + h * 0.82), tip);
    curve(tip, pos2(a.x + w * 0.06, a.y + h * 0.82), pos2(a.x, a.y + h * 0.55));
    p
}

/// A row of markable slots. Clicking one marks up to it; clicking the last marked one clears it.
pub struct Pips {
    pub available: i32,
    pub shown: i32,
    pub shape: Pip,
    pub color: Color32,
    pub per_row: i32,
    pub size: f32,
}
impl Pips {
    pub fn new(available: i32, shape: Pip, color: Color32) -> Self {
        Self { available, shown: available, shape, color, per_row: 12, size: 18.0 }
    }
    pub fn shown(self, shown: i32) -> Self { Self { shown, ..self } }
    pub fn per_row(self, per_row: i32) -> Self { Self { per_row, ..self } }
    pub fn size(self, size: f32) -> Self { Self { size, ..self } }

    pub fn show(self, ui: &mut Ui, marked: &mut i32) -> Response {
        let t = theme();
        let slot = self.shape == Pip::Slot;
        let cell = vec2(self.size * if slot { 1.25 } else { 1.0 }, self.size * if slot { 0.72 } else { 1.0 });
        let gap = 5.0;
        let (cols, rows) = (self.shown.min(self.per_row), (self.shown + self.per_row - 1) / self.per_row);
        let total = vec2(cols as f32 * (cell.x + gap) - gap, rows as f32 * (cell.y + gap) - gap).max(Vec2::ZERO);
        let (area, whole) = ui.allocate_exact_size(total, Sense::hover());
        let now = (*marked).clamp(0, self.available);
        for i in 0..self.shown {
            let min = area.min + vec2((i % self.per_row) as f32 * (cell.x + gap), (i / self.per_row) as f32 * (cell.y + gap));
            let rect = Rect::from_min_size(min, cell);
            let usable = i < self.available;
            let mut hot = false;
            if usable {
                let r = ui.interact(rect.expand(gap / 2.0), whole.id.with(i), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                hot = r.hovered() || r.has_focus();
                if r.clicked() { *marked = if i + 1 == now { i } else { i + 1 }; }
            }
            let on = i < now;
            let edge = if !usable { t.faint.gamma_multiply(0.4) } else if hot || on { self.color } else { t.soft };
            let fill = if on { self.color } else if hot { self.color.gamma_multiply(0.3) } else if usable { t.bg.gamma_multiply(0.55) } else { Color32::TRANSPARENT };
            let stroke = Stroke::new(if usable { 1.5 } else { 1.0 }, edge);
            let p = ui.painter();
            let c = rect.center();
            match self.shape {
                Pip::Slot => { p.rect(rect, 2.0, fill, stroke, StrokeKind::Middle); }
                Pip::Diamond => { p.add(Shape::convex_polygon(vec![rect.center_top(), rect.right_center(), rect.center_bottom(), rect.left_center()], fill, stroke)); }
                Pip::Shield => { p.add(Shape::convex_polygon(shield(rect.shrink2(vec2(cell.x * 0.08, 0.0))), fill, stroke)); }
                Pip::Dot | Pip::Coin => {
                    p.circle(c, cell.x * 0.46, fill, stroke);
                    if self.shape == Pip::Coin && usable { p.circle_stroke(c, cell.x * 0.24, Stroke::new(1.0, if on { t.panel.gamma_multiply(0.7) } else { edge.gamma_multiply(0.5) })); }
                }
            }
        }
        whole
    }
}

pub fn stat_shield(ui: &mut Ui, name: &str, value: i32) -> Response {
    let t = theme();
    let (rect, response) = ui.allocate_exact_size(vec2(82.0, 88.0), Sense::click());
    let p = ui.painter();
    p.add(Shape::convex_polygon(shield(rect), t.panel, Stroke::new(2.0, t.soft)));
    let bar = Rect::from_min_size(rect.min, vec2(rect.width(), 22.0));
    p.rect_filled(bar, 0.0, t.soft);
    p.text(bar.center(), Align2::CENTER_CENTER, name, font(BOLD, 13.0), t.panel);
    p.text(rect.min + vec2(41.0, 48.0), Align2::CENTER_CENTER, value.to_string(), font(HEAD, 34.0), t.ink);
    response
}
pub struct TraitShield<'a> {
    pub name: &'a str,
    pub verbs: &'a [&'a str],
    pub value: i32,
    pub marked: bool,
    pub selected: bool,
    pub spell: bool,
}
impl TraitShield<'_> {
    pub fn show(self, ui: &mut Ui, width: f32) -> Response {
        let t = theme();
        let (top, height) = (25.0, 62.0);
        let (rect, response) = ui.allocate_exact_size(vec2(width, top + height + 54.0), Sense::click());
        let hot = response.hovered() || response.has_focus();
        let p = ui.painter();
        let cx = rect.center().x;
        let w = (width * 0.72).min(74.0);
        let body_rect = Rect::from_min_size(pos2(cx - w / 2.0, rect.top() + top - 1.0), vec2(w, height));
        let fill = if self.selected { mix(t.panel, t.accent, 0.28) } else if hot { t.raised } else { t.panel };
        p.add(Shape::convex_polygon(shield(body_rect), fill, Stroke::new(2.0, if self.selected { t.accent } else { t.line })));
        let bar = Rect::from_min_size(rect.min + vec2(4.0, 0.0), vec2(width - 8.0, top));
        p.rect_filled(bar, 3.0, if self.selected { t.accent } else { t.raised });
        p.text(bar.center(), Align2::CENTER_CENTER, self.name, font(BOLD, 13.0), if self.selected { Color32::WHITE } else { t.ink });
        p.text(pos2(cx, body_rect.top() + height * 0.43), Align2::CENTER_CENTER, signed(self.value), font(HEAD, 28.0), t.ink);
        if self.marked { p.circle_filled(bar.right_bottom() + vec2(-4.0, 11.0), 5.0, t.accent); }
        if self.spell { p.text(pos2(cx, body_rect.top() + height * 0.8), Align2::CENTER_CENTER, "SPELL", font(BOLD, 10.0), t.stress); }
        for (i, v) in self.verbs.iter().enumerate() {
            p.text(pos2(cx, body_rect.bottom() + 12.0 + 16.0 * i as f32), Align2::CENTER_CENTER, *v, body(12.5), t.soft);
        }
        response.on_hover_cursor(CursorIcon::PointingHand)
    }
}
