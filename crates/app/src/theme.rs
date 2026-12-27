use std::sync::Arc;

use bknshot_application::{Settings, ThemeChoice};
use bknshot_domain::{Color, FontChoice, RasterImage};
use bknshot_infrastructure::fonts;
use eframe::egui::{self, Color32, CornerRadius, FontData, FontFamily, FontId, Shadow, Stroke, vec2};

/// Colores y medidas de la interfaz. Los componentes nunca usan valores sueltos.
#[derive(Clone, Copy)]
pub struct Theme {
    pub accent: Color32,
    pub on_accent: Color32,
    pub panel: Color32,
    pub raised: Color32,
    pub line: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub danger: Color32,
}

pub fn c32(c: Color) -> Color32 {
    Color32::from_rgb(c.r, c.g, c.b)
}

pub fn color_image(i: &RasterImage) -> egui::ColorImage {
    egui::ColorImage::from_rgba_premultiplied([i.width as usize, i.height as usize], &i.pixels)
}

pub fn text_family(font: FontChoice) -> FontFamily {
    FontFamily::Name(format!("text-{font:?}").into())
}

pub fn sticker_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("sticker".into()))
}

pub fn strong(size: f32) -> FontId {
    FontId::new(size, text_family(FontChoice::Sans))
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut defs = egui::FontDefinitions::default();
    let mut add = |name: String, data: FontData| {
        defs.font_data.insert(name.clone(), Arc::new(data));
        name
    };
    let ui = add("ui".into(), FontData::from_owned(fonts::ui_bytes().into_owned()));
    let texts: Vec<_> = FontChoice::ALL
        .iter()
        .map(|&f| (f, add(format!("text-{f:?}"), FontData::from_owned(fonts::bytes(f).into_owned()))))
        .collect();
    let sticker = add(
        "sticker".into(),
        FontData::from_static(egui_phosphor::Variant::Fill.font_bytes()),
    );
    let fallback = defs.families[&FontFamily::Proportional].clone();
    defs.families.insert(FontFamily::Name("sticker".into()), vec![sticker]);
    for (font, name) in texts {
        let chain = std::iter::once(name).chain(fallback.iter().cloned()).collect();
        defs.families.insert(text_family(font), chain);
    }
    defs.families.get_mut(&FontFamily::Proportional).expect("familia base").insert(0, ui);
    egui_phosphor::add_to_fonts(&mut defs, egui_phosphor::Variant::Regular);
    ctx.set_fonts(defs);
}

impl Theme {
    pub fn new(s: &Settings) -> Self {
        let grey = Color32::from_gray;
        // Superficies en gris puro: el único color de la interfaz es el que elija el usuario.
        let neutral = match s.theme {
            ThemeChoice::Dark => Color::rgb(242, 242, 242),
            ThemeChoice::Light => Color::INK,
        };
        let accent = s.accent.unwrap_or(neutral);
        let (accent, on_accent) = (c32(accent), c32(accent.contrast()));
        match s.theme {
            ThemeChoice::Dark => Self {
                accent,
                on_accent,
                panel: grey(31),
                raised: grey(46),
                line: grey(61),
                text: grey(240),
                muted: grey(165),
                danger: Color32::from_rgb(255, 115, 105),
            },
            ThemeChoice::Light => Self {
                accent,
                on_accent,
                panel: grey(252),
                raised: grey(240),
                line: grey(219),
                text: grey(28),
                muted: grey(98),
                danger: Color32::from_rgb(190, 40, 35),
            },
        }
    }

    pub fn apply(&self, ctx: &egui::Context, choice: ThemeChoice) {
        let theme = match choice {
            ThemeChoice::Dark => egui::Theme::Dark,
            ThemeChoice::Light => egui::Theme::Light,
        };
        ctx.set_theme(theme);
        let t = *self;
        ctx.style_mut_of(theme, move |s| {
            let v = &mut s.visuals;
            v.panel_fill = t.panel;
            v.window_fill = t.panel;
            v.window_stroke = Stroke::new(1.0, t.line);
            v.window_corner_radius = CornerRadius::same(10);
            v.menu_corner_radius = CornerRadius::same(10);
            v.popup_shadow = Shadow {
                offset: [0, 6],
                blur: 20,
                spread: 0,
                color: Color32::from_black_alpha(90),
            };
            v.extreme_bg_color = t.raised;
            v.selection.bg_fill = t.accent;
            v.selection.stroke = Stroke::new(1.0, t.on_accent);
            v.hyperlink_color = t.accent;
            v.slider_trailing_fill = true;
            let w = &mut v.widgets;
            for state in
                [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open]
            {
                state.corner_radius = CornerRadius::same(8);
                state.fg_stroke = Stroke::new(1.0, t.text);
                state.bg_fill = t.raised;
                state.weak_bg_fill = t.raised;
                state.bg_stroke = Stroke::NONE;
                state.expansion = 0.0;
            }
            w.noninteractive.bg_stroke = Stroke::new(1.0, t.line);
            w.hovered.weak_bg_fill = t.line;
            w.hovered.bg_fill = t.line;
            w.active.weak_bg_fill = t.line;
            s.spacing.item_spacing = vec2(8.0, 8.0);
            s.spacing.button_padding = vec2(12.0, 6.0);
            s.spacing.interact_size.y = 28.0;
            s.interaction.tooltip_delay = 0.35;
        });
    }

    /// Superficie flotante de barras y avisos.
    pub fn floating(&self) -> egui::Frame {
        egui::Frame::new()
            .fill(self.panel)
            .stroke(Stroke::new(1.0, self.line))
            .corner_radius(10)
            .inner_margin(5)
            .shadow(Shadow {
                offset: [0, 4],
                blur: 16,
                spread: 0,
                color: Color32::from_black_alpha(80),
            })
    }
}
