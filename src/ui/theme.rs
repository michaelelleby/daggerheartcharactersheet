//! Colours and type.
use egui::{Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, Vec2, Visuals};
use std::cell::Cell;
use std::sync::Arc;

#[derive(Clone, Copy)]
pub struct Theme {
    pub dark: bool,
    pub bg: Color32,
    pub panel: Color32,
    pub raised: Color32,
    pub line: Color32,
    pub ink: Color32,
    pub soft: Color32,
    pub faint: Color32,
    pub hope: Color32,
    pub fear: Color32,
    pub hp: Color32,
    pub stress: Color32,
    pub armor: Color32,
    pub good: Color32,
    /// The current class's colour.
    pub accent: Color32,
}
const fn hex(h: u32) -> Color32 {
    Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)
}
impl Theme {
    pub const fn dark() -> Self {
        Self {
            dark: true, bg: hex(0x14212A), panel: hex(0x1D2D37), raised: hex(0x2A3D48), line: hex(0x3B515D), ink: hex(0xE9EEEC), soft: hex(0xA9BAC0),
            faint: hex(0x7A919B), hope: hex(0xE3AC45), fear: hex(0x9C80DA), hp: hex(0xD95B55), stress: hex(0x5AABC4), armor: hex(0x9DB2BC),
            good: hex(0x5DB58A), accent: hex(0x2F6DB0),
        }
    }
    pub const fn light() -> Self {
        Self {
            dark: false, bg: hex(0xD9E1E2), panel: hex(0xF7F9F9), raised: hex(0xE0E8EA), line: hex(0xB9C6CA), ink: hex(0x1A2A32), soft: hex(0x4C616A),
            faint: hex(0x74878F), hope: hex(0xC4861A), fear: hex(0x6E4FB5), hp: hex(0xC03F3A), stress: hex(0x2E86A1), armor: hex(0x5C7580),
            good: hex(0x2B8A5E), accent: hex(0x2F6DB0),
        }
    }
}

thread_local!(static CURRENT: Cell<Theme> = const { Cell::new(Theme::dark()) });
/// The theme of the frame being drawn.
pub fn theme() -> Theme {
    CURRENT.get()
}

pub fn domain_color(domain: &str) -> Color32 {
    hex(match domain {
        "arcana" => 0x7B52AB, "blade" => 0xB23A3A, "bone" => 0x66746F, "codex" => 0x2F6DB0, "dread" => 0x4A6B3A,
        "grace" => 0xB5427C, "midnight" => 0x4B5479, "sage" => 0x2E8357, "splendor" => 0x926C10, "valor" => 0xB9591A,
        _ => 0x5F6E74,
    })
}
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Applies the theme for this frame.
pub fn apply(ctx: &Context, theme: Theme) {
    CURRENT.set(theme);
    let t = theme;
    let mut v = if t.dark { Visuals::dark() } else { Visuals::light() };
    v.override_text_color = None;
    v.panel_fill = t.bg;
    v.window_fill = t.panel;
    v.window_stroke = Stroke::new(1.0, t.line);
    v.extreme_bg_color = t.raised;
    v.text_edit_bg_color = Some(t.raised);
    v.weak_text_color = Some(t.faint);
    v.selection.bg_fill = mix(t.panel, t.stress, 0.5);
    v.selection.stroke = Stroke::new(1.0, t.ink);
    for (w, fill, line) in [
        (&mut v.widgets.noninteractive, t.panel, t.line),
        (&mut v.widgets.inactive, t.raised, Color32::TRANSPARENT),
        (&mut v.widgets.hovered, t.line, Color32::TRANSPARENT),
        (&mut v.widgets.active, mix(t.line, t.ink, 0.15), Color32::TRANSPARENT),
        (&mut v.widgets.open, t.line, Color32::TRANSPARENT),
    ] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = Stroke::new(1.0, line);
        w.fg_stroke = Stroke::new(1.5, t.ink);
        w.corner_radius = CornerRadius::same(3);
        w.expansion = 0.0;
    }
    ctx.set_visuals(v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = Vec2::new(8.0, 7.0);
        s.spacing.button_padding = Vec2::new(9.0, 4.0);
        s.spacing.interact_size.y = 26.0;
        s.spacing.icon_width = 18.0;
        s.spacing.icon_width_inner = 11.0;
        s.spacing.scroll = egui::style::ScrollStyle::solid();
        s.spacing.scroll.bar_width = 9.0;
        s.interaction.selectable_labels = false;
        s.interaction.tooltip_delay = 0.25;
        for f in s.text_styles.values_mut() { *f = FontId::new(BODY, FontFamily::Proportional); }
    });
}

pub const BODY: f32 = 14.5;
pub const SMALL: f32 = 13.0;
pub const BOLD: &str = "bold";
pub const ITALIC: &str = "italic";
pub const BOLD_ITALIC: &str = "bold-italic";
pub const HEAD: &str = "head";
pub fn font(family: &'static str, size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(family.into()))
}
pub fn body(size: f32) -> FontId {
    FontId::proportional(size)
}

/// Installs the bundled fonts. `fallback` covers names in other alphabets, if the system has such a font.
pub fn install_fonts(ctx: &Context, fallback: Option<Vec<u8>>) {
    let mut defs = FontDefinitions::empty();
    let files: [(&str, &'static [u8]); 5] = [
        ("body", include_bytes!("../../assets/fonts/SourceSans3-Regular.ttf")),
        (BOLD, include_bytes!("../../assets/fonts/SourceSans3-Bold.ttf")),
        (ITALIC, include_bytes!("../../assets/fonts/SourceSans3-Italic.ttf")),
        (BOLD_ITALIC, include_bytes!("../../assets/fonts/SourceSans3-BoldItalic.ttf")),
        (HEAD, include_bytes!("../../assets/fonts/Grenze-SemiBold.ttf")),
    ];
    if let Some(data) = &fallback {
        defs.font_data.insert("fallback".into(), Arc::new(FontData::from_owned(data.clone())));
    }
    for (name, bytes) in files {
        defs.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes)));
        // Source Sans also backs up the heading font, which has fewer symbols.
        let mut chain = vec![name.to_owned()];
        if name == HEAD { chain.push(BOLD.into()); }
        if fallback.is_some() { chain.push("fallback".into()); }
        let family = if name == "body" { FontFamily::Proportional } else { FontFamily::Name(name.into()) };
        if name == "body" { defs.families.insert(FontFamily::Monospace, chain.clone()); }
        defs.families.insert(family, chain);
    }
    ctx.set_fonts(defs);
}
