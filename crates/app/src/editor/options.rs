//! Barra contextual: solo muestra lo que afecta a la herramienta actual.

use bknshot_application::{EditorSession, Settings};
use bknshot_domain::*;
use bknshot_infrastructure::icons::glyph;
use eframe::egui::{self, Popup, PopupCloseBehavior, RichText, Ui, vec2};
use egui_phosphor::regular as i;

use super::thumbs::Thumbs;
use crate::theme::{Theme, sticker_font, strong};
use crate::widgets::{icon_button, segmented, separator, swatch, thumb};

const TILE: egui::Vec2 = vec2(74.0, 40.0);

pub fn has_options(tool: Tool) -> bool {
    tool != Tool::Select
}

/// Tinta que solo se distingue sobre un fondo claro.
fn is_dark(c: Color) -> bool {
    c.r as u32 + c.g as u32 + c.b as u32 <= 200
}

pub fn show(ui: &mut Ui, t: &Theme, s: &mut EditorSession, settings: &mut Settings, th: &mut Thumbs) {
    let tool = s.styled_tool();
    let mut st = s.style();
    // La fila nace con la altura de su elemento mayor; si no, los primeros quedan descentrados.
    let line = std::mem::replace(&mut ui.spacing_mut().interact_size.y, 34.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = line;
        ui.spacing_mut().item_spacing.x = 4.0;
        if !matches!(tool, Tool::Blur | Tool::Pixelate | Tool::Spotlight) {
            colors(ui, t, &mut st.color, settings);
            separator(ui, t, true);
        }
        measure(ui, tool, &mut st);
        match tool {
            Tool::Arrow => {
                separator(ui, t, true);
                arrow_menu(ui, t, &mut st, th);
            }
            Tool::Icon => {
                separator(ui, t, true);
                icon_menu(ui, t, &mut st);
            }
            Tool::Step => {
                separator(ui, t, true);
                segmented(ui, t, &mut st.step, StepShape::ALL, StepShape::label);
            }
            Tool::Text => {
                separator(ui, t, true);
                segmented(ui, t, &mut st.font, FontChoice::ALL, FontChoice::label);
            }
            _ => {}
        }
        if !matches!(tool, Tool::Blur | Tool::Pixelate) {
            more_menu(ui, t, tool, &mut st);
        }
        if !matches!(tool, Tool::Blur | Tool::Pixelate | Tool::Spotlight) {
            presets_menu(ui, t, s, tool, &mut st, settings, th);
        }
    });
    s.set_style(st);
}

fn colors(ui: &mut Ui, t: &Theme, color: &mut Color, settings: &mut Settings) {
    ui.spacing_mut().item_spacing.x = 1.0;
    for &c in &settings.palette {
        if swatch(ui, t, c, c == *color, 24.0).clicked() {
            *color = c;
        }
    }
    let custom = icon_button(ui, t, i::EYEDROPPER, "Otro color", "", false, true);
    Popup::menu(&custom).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_width(230.0);
        color_editor(ui, color);
        let known = settings.palette.contains(color);
        if ui.add_enabled(!known, egui::Button::new("Añadir a mi paleta")).clicked() {
            // La paleta ocupa una fila: el más antiguo de los propios deja su sitio.
            if settings.palette.len() >= 10 {
                settings.palette.remove(0);
            }
            settings.palette.push(*color);
        }
    });
    ui.spacing_mut().item_spacing.x = 4.0;
}

pub fn color_editor(ui: &mut Ui, color: &mut Color) {
    let mut c = crate::theme::c32(*color);
    ui.spacing_mut().slider_width = 200.0;
    if egui::color_picker::color_picker_color32(ui, &mut c, egui::color_picker::Alpha::Opaque) {
        *color = Color::rgb(c.r(), c.g(), c.b());
    }
}

/// La medida principal de la herramienta, la misma que cambia la rueda del ratón.
fn measure(ui: &mut Ui, tool: Tool, st: &mut Style) {
    let (value, range, name) = match tool {
        Tool::Text => (&mut st.font_size, 10.0..=160.0, "Tamaño"),
        Tool::Step | Tool::Icon => (&mut st.size, 16.0..=320.0, "Tamaño"),
        Tool::Blur | Tool::Pixelate => (&mut st.intensity, 4.0..=40.0, "Intensidad"),
        Tool::Spotlight => (&mut st.intensity, 4.0..=40.0, "Oscuridad"),
        _ => (&mut st.width, 1.0..=60.0, "Grosor"),
    };
    ui.spacing_mut().slider_width = 92.0;
    ui.add(egui::Slider::new(value, range).logarithmic(true).max_decimals(0))
        .on_hover_text(format!("{name} · también con la rueda del ratón"));
}

fn heading(ui: &mut Ui, t: &Theme, text: &str) {
    ui.add_space(2.0);
    ui.label(RichText::new(text).color(t.muted).size(12.0));
}

fn menu_button(ui: &mut Ui, label: &str) -> egui::Response {
    ui.add(egui::Button::new(format!("{label}  {}", i::CARET_DOWN)).min_size(vec2(0.0, 30.0)))
}

/// Fila de miniaturas, una por variante.
fn variants<T: Copy + PartialEq>(
    ui: &mut Ui,
    t: &Theme,
    th: &mut Thumbs,
    st: &mut Style,
    all: &[T],
    label: impl Fn(T) -> &'static str,
    field: impl Fn(&mut Style) -> &mut T,
) {
    let ctx = ui.ctx().clone();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        for &v in all {
            let mut sample = Style { width: 4.0, ..*st };
            *field(&mut sample) = v;
            let tex = th.get(&ctx, Tool::Arrow, &sample, TILE);
            let on = *field(st) == v;
            if thumb(ui, t, &tex, TILE, is_dark(st.color), on, label(v)).clicked() {
                *field(st) = v;
            }
        }
    });
}

fn arrow_menu(ui: &mut Ui, t: &Theme, st: &mut Style, th: &mut Thumbs) {
    let b = menu_button(ui, "Forma");
    Popup::menu(&b).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        heading(ui, t, "Cuerpo");
        variants(ui, t, th, st, ArrowBody::ALL, ArrowBody::label, |s| &mut s.arrow.body);
        heading(ui, t, "Punta");
        variants(ui, t, th, st, ArrowTip::ALL, ArrowTip::label, |s| &mut s.arrow.head);
        // Las flechas de bloque son de una pieza: no tienen cola aparte.
        ui.add_enabled_ui(st.arrow.body != ArrowBody::Block, |ui| {
            heading(ui, t, "Cola");
            variants(ui, t, th, st, ArrowTip::ALL, ArrowTip::label, |s| &mut s.arrow.tail);
        });
        ui.add_space(4.0);
        egui::Grid::new("arrow-sliders").num_columns(4).spacing([12.0, 6.0]).show(ui, |ui| {
            ui.spacing_mut().slider_width = 110.0;
            ui.label("Tamaño de punta");
            ui.add(egui::Slider::new(&mut st.arrow.head_scale, 0.5..=2.5).max_decimals(1));
            ui.label("Curvatura");
            ui.add(egui::Slider::new(&mut st.arrow.bend, -0.6..=0.6).max_decimals(2));
        });
    });
}

fn icon_menu(ui: &mut Ui, t: &Theme, st: &mut Style) {
    let text = RichText::new(glyph(st.icon)).font(sticker_font(20.0));
    let b = ui.add(egui::Button::new(text).min_size(vec2(38.0, 30.0))).on_hover_text("Elegir icono");
    Popup::menu(&b).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        egui::Grid::new("icons").spacing([4.0, 4.0]).show(ui, |ui| {
            for (n, &icon) in Icon::ALL.iter().enumerate() {
                let on = icon == st.icon;
                let ink = if on { t.on_accent } else { t.text };
                let text = RichText::new(glyph(icon)).font(sticker_font(24.0)).color(ink);
                let fill = if on { t.accent } else { egui::Color32::TRANSPARENT };
                let b = egui::Button::new(text).fill(fill).min_size(vec2(40.0, 40.0));
                if ui.add(b).on_hover_text(icon.label()).clicked() {
                    st.icon = icon;
                }
                if n % 9 == 8 {
                    ui.end_row();
                }
            }
        });
    });
    segmented(ui, t, &mut st.icon_frame, IconFrame::ALL, IconFrame::label);
}

fn more_menu(ui: &mut Ui, t: &Theme, tool: Tool, st: &mut Style) {
    let b = menu_button(ui, "Estilo");
    Popup::menu(&b).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_min_width(260.0);
        let stroked =
            matches!(tool, Tool::Pen | Tool::Marker | Tool::Line | Tool::Arrow | Tool::Rect | Tool::Ellipse);
        if stroked {
            heading(ui, t, "Trazo");
            segmented(ui, t, &mut st.line, LineStyle::ALL, LineStyle::label);
        }
        if matches!(tool, Tool::Rect | Tool::Ellipse) {
            heading(ui, t, "Relleno");
            segmented(ui, t, &mut st.fill, Fill::ALL, Fill::label);
        }
        ui.spacing_mut().slider_width = 150.0;
        if matches!(tool, Tool::Rect | Tool::Spotlight) {
            heading(ui, t, "Esquinas");
            ui.add(egui::Slider::new(&mut st.corner, 0.0..=60.0).max_decimals(0));
        }
        if tool == Tool::Text {
            ui.checkbox(&mut st.text_background, "Fondo de color");
        }
        if tool != Tool::Spotlight {
            heading(ui, t, "Opacidad");
            let mut percent = st.opacity * 100.0;
            if ui.add(egui::Slider::new(&mut percent, 10.0..=100.0).suffix(" %").max_decimals(0)).changed() {
                st.opacity = percent / 100.0;
            }
            ui.checkbox(&mut st.shadow, "Sombra");
            ui.checkbox(&mut st.outline, "Contorno de contraste")
                .on_hover_text("Para que se lea sobre cualquier fondo");
        }
    });
}

fn presets_menu(
    ui: &mut Ui,
    t: &Theme,
    s: &mut EditorSession,
    tool: Tool,
    st: &mut Style,
    settings: &mut Settings,
    th: &mut Thumbs,
) {
    let b = menu_button(ui, "Mis estilos");
    let ctx = ui.ctx().clone();
    Popup::menu(&b).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        let mine: Vec<usize> =
            (0..settings.presets.len()).filter(|&n| settings.presets[n].tool == tool).collect();
        if mine.is_empty() {
            ui.colored_label(t.muted, "Guarda el estilo actual para reutilizarlo con un clic.");
        }
        let mut remove = None;
        egui::Grid::new("presets").spacing([8.0, 8.0]).show(ui, |ui| {
            for (col, &n) in mine.iter().enumerate() {
                let p = &mut settings.presets[n];
                ui.vertical(|ui| {
                    let size = vec2(104.0, 54.0);
                    let tex = th.get(&ctx, tool, &p.style, size);
                    let r = thumb(ui, t, &tex, size, is_dark(p.style.color), p.style == *st, &p.name);
                    if r.clicked() {
                        *st = p.style;
                        s.end_style_edit();
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.spacing_mut().interact_size.y = 20.0;
                        ui.add(
                            egui::TextEdit::singleline(&mut p.name)
                                .char_limit(18)
                                .desired_width(76.0)
                                .font(strong(12.5))
                                .margin(vec2(2.0, 2.0))
                                .frame(egui::Frame::NONE),
                        );
                        let del = egui::Button::new(i::X).small().frame(false);
                        if ui.add(del).on_hover_text("Eliminar estilo").clicked() {
                            remove = Some(n);
                        }
                    });
                });
                if col % 3 == 2 {
                    ui.end_row();
                }
            }
        });
        if let Some(n) = remove {
            settings.presets.remove(n);
        }
        ui.add_space(2.0);
        if ui.button(format!("{}  Guardar estilo actual", i::PLUS)).clicked() {
            let name = format!("{} {}", tool.label(), mine.len() + 1);
            settings.presets.push(Preset { name, tool, style: *st });
        }
    });
}

pub fn backdrop_menu(ui: &mut Ui, t: &Theme, b: &mut Backdrop) {
    let on = b.enabled;
    let button = icon_button(ui, t, i::IMAGE_SQUARE, "Marco con fondo", "", on, true);
    Popup::menu(&button).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.checkbox(&mut b.enabled, "Añadir un fondo a la captura");
        ui.add_enabled_ui(b.enabled, |ui| {
            ui.horizontal(|ui| {
                for &f in BackdropFill::ALL {
                    let (rect, r) = ui.allocate_exact_size(vec2(38.0, 38.0), egui::Sense::click());
                    super::canvas::gradient(ui.painter(), rect, f);
                    if f == b.fill {
                        let edge = egui::Stroke::new(2.0, t.accent);
                        ui.painter().rect_stroke(rect.expand(2.0), 3, edge, egui::StrokeKind::Outside);
                    }
                    if r.on_hover_text(f.label()).clicked() {
                        b.fill = f;
                    }
                }
            });
            egui::Grid::new("backdrop").num_columns(2).show(ui, |ui| {
                ui.spacing_mut().slider_width = 140.0;
                ui.label("Margen");
                ui.add(egui::Slider::new(&mut b.padding, 8.0..=200.0).max_decimals(0));
                ui.end_row();
                ui.label("Esquinas");
                ui.add(egui::Slider::new(&mut b.corner, 0.0..=60.0).max_decimals(0));
                ui.end_row();
            });
            ui.checkbox(&mut b.shadow, "Sombra");
        });
    });
}
