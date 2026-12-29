use bknshot_application::{BRAND, ImageFormat, KeyConflict, Notifications, Settings, ThemeChoice};
use bknshot_infrastructure::desktop;
use bknshot_domain::Color;
use eframe::egui::{self, Key, Popup, PopupCloseBehavior, RichText, Ui, vec2};
use egui_phosphor::regular as i;

use crate::editor::color_editor;
use crate::theme::{Theme, strong};
use crate::widgets::{segmented, swatch};

const ACCENTS: [Color; 6] = [
    BRAND,
    Color::rgb(10, 132, 255),
    Color::rgb(48, 176, 84),
    Color::rgb(162, 89, 230),
    Color::rgb(235, 75, 120),
    Color::rgb(255, 69, 58),
];

#[derive(Default)]
pub struct SettingsView {
    /// Atajo que está esperando una combinación.
    recording: Option<usize>,
    /// Atajos que el sistema rechazó.
    pub rejected: Vec<String>,
    /// Otros programas de captura abiertos.
    pub others: Vec<&'static str>,
    /// Programas que se quedan con `Impr Pant`.
    pub conflicts: Vec<KeyConflict>,
    /// Cuándo se miraron por última vez.
    pub checked: Option<std::time::Instant>,
    pub curtain: crate::curtain::Curtain,
    logo: Option<egui::TextureHandle>,
}

/// Acciones que la ventana no puede hacer por sí misma.
#[derive(Default)]
pub struct SettingsRequest {
    pub choose_folder: bool,
    pub claim_print_screen: bool,
}

pub fn pretty_hotkey(k: &str) -> String {
    if k.is_empty() {
        return "Sin atajo".into();
    }
    k.split('+')
        .map(|p| match p {
            "control" => "Ctrl",
            "shift" => "Mayús",
            "alt" => "Alt",
            "PrintScreen" => "Impr Pant",
            other => other,
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

/// Combinación pulsada. Una letra sola no vale: bloquearía esa tecla en todo el sistema.
fn pressed_hotkey(ui: &Ui) -> Option<String> {
    ui.input(|i| {
        i.events.iter().find_map(|e| {
            let egui::Event::Key { key, pressed: true, modifiers: m, .. } = e else { return None };
            let name = key.name();
            let function = name.starts_with('F') && name.len() > 1 && *key != Key::F;
            let simple = name.len() == 1 && name.chars().all(|c| c.is_ascii_alphanumeric());
            if !(function || simple && (m.ctrl || m.alt)) {
                return None;
            }
            let mut parts = Vec::new();
            if m.ctrl {
                parts.push("control");
            }
            if m.alt {
                parts.push("alt");
            }
            if m.shift {
                parts.push("shift");
            }
            parts.push(name);
            Some(parts.join("+"))
        })
    })
}

impl SettingsView {
    pub fn ui(&mut self, ui: &mut Ui, t: &Theme, s: &mut Settings, folder: &str) -> SettingsRequest {
        let mut request = SettingsRequest::default();
        egui::Frame::new().fill(t.panel).inner_margin(24).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let logo = self.logo.get_or_insert_with(|| {
                        let side = 128;
                        let rgba = desktop::app_icon(side as u32);
                        let image = egui::ColorImage::from_rgba_unmultiplied([side, side], &rgba);
                        ui.ctx().load_texture("logo", image, egui::TextureOptions::LINEAR)
                    });
                    ui.add(egui::Image::new(&*logo).fit_to_exact_size(vec2(56.0, 56.0)));
                    ui.label(RichText::new("bknshot").font(strong(22.0)));
                });
                section(ui, t, i::KEYBOARD, "Atajos");
                for &conflict in &self.conflicts {
                    request.claim_print_screen |= crate::key_help::card(ui, t, conflict);
                }
                self.hotkeys(ui, t, s);

                section(ui, t, i::FOLDER_OPEN, "Guardado");
                row(ui, "Carpeta", |ui| {
                    if ui.button("Cambiar…").clicked() {
                        request.choose_folder = true;
                    }
                    ui.add(egui::Label::new(RichText::new(folder).color(t.muted)).truncate());
                });
                row(ui, "Formato", |ui| {
                    segmented(ui, t, &mut s.format, &[ImageFormat::Png, ImageFormat::Jpeg], |f| match f {
                        ImageFormat::Png => "PNG",
                        ImageFormat::Jpeg => "JPEG",
                    });
                    if s.format == ImageFormat::Jpeg {
                        ui.spacing_mut().slider_width = 110.0;
                        ui.add(egui::Slider::new(&mut s.jpeg_quality, 30..=100).suffix(" %"))
                            .on_hover_text("Calidad");
                    }
                });
                row(ui, "Nombre", |ui| {
                    ui.add(egui::TextEdit::singleline(&mut s.file_pattern).desired_width(250.0))
                        .on_hover_text("{fecha} y {hora} se sustituyen al guardar");
                });
                row(ui, "Al guardar", |ui| {
                    ui.checkbox(&mut s.copy_on_save, "Copiar también al portapapeles");
                });

                section(ui, t, i::PALETTE, "Aspecto");
                row(ui, "Tema", |ui| {
                    segmented(ui, t, &mut s.theme, &[ThemeChoice::Dark, ThemeChoice::Light], |c| match c {
                        ThemeChoice::Dark => "Oscuro",
                        ThemeChoice::Light => "Claro",
                    });
                });
                row(ui, "Acento", |ui| {
                    let mut neutral = s.accent.is_none();
                    if ui.checkbox(&mut neutral, "Neutro").changed() {
                        s.accent = if neutral { None } else { Some(ACCENTS[0]) };
                    }
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for c in ACCENTS {
                        if swatch(ui, t, c, Some(c) == s.accent, 28.0).clicked() {
                            s.accent = Some(c);
                        }
                    }
                    let b = ui.button(i::EYEDROPPER).on_hover_text("Otro color");
                    Popup::menu(&b).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                        let mut c = s.accent.unwrap_or(ACCENTS[0]);
                        let before = c;
                        color_editor(ui, &mut c);
                        if c != before {
                            s.accent = Some(c);
                        }
                    });
                });
                row(ui, "Al elegir", |ui| {
                    ui.checkbox(&mut s.loupe, "Mostrar lupa y color junto al puntero");
                });
                row(ui, "Mi paleta", |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let mut remove = None;
                    for (n, c) in s.palette.iter_mut().enumerate() {
                        let b = swatch(ui, t, *c, false, 28.0);
                        Popup::menu(&b).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(
                            |ui| {
                                color_editor(ui, c);
                                if ui.button("Quitar de la paleta").clicked() {
                                    remove = Some(n);
                                }
                            },
                        );
                    }
                    if let Some(n) = remove
                        && s.palette.len() > 1
                    {
                        s.palette.remove(n);
                    }
                    if s.palette.len() < 10
                        && ui.button(i::PLUS).on_hover_text("Añadir color").clicked()
                    {
                        s.palette.push(s.accent.unwrap_or(ACCENTS[0]));
                    }
                });

                section(ui, t, i::GEAR_SIX, "Sistema");
                row(ui, "Avisos", |ui| {
                    let all = [Notifications::Windows, Notifications::Discreet, Notifications::Off];
                    segmented(ui, t, &mut s.notifications, &all, |n| match n {
                        Notifications::Windows => "De Windows",
                        Notifications::Discreet => "Discretos",
                        Notifications::Off => "Desactivados",
                    });
                    if s.notifications == Notifications::Off {
                        ui.colored_label(t.muted, "Solo verás los errores.");
                    }
                });
                row(ui, "Inicio", |ui| {
                    ui.checkbox(&mut s.launch_at_login, "Abrir bknshot al iniciar sesión");
                });
                ui.add_space(16.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(i::SHIELD_CHECK).size(18.0).color(t.muted));
                    ui.colored_label(
                        t.muted,
                        "Todo se queda en este equipo: sin subidas, sin cuentas y sin telemetría.",
                    );
                });
            });
        });
        request
    }

    fn hotkeys(&mut self, ui: &mut Ui, t: &Theme, s: &mut Settings) {
        if self.recording.is_some() && ui.input(|i| i.key_pressed(Key::Escape)) {
            self.recording = None;
        }
        let rows = [
            ("Capturar zona", &mut s.hotkey_region, "PrintScreen"),
            ("Pantalla completa", &mut s.hotkey_full, "shift+PrintScreen"),
            ("Repetir última zona", &mut s.hotkey_last, "control+PrintScreen"),
        ];
        for (n, (label, key, default)) in rows.into_iter().enumerate() {
            row(ui, label, |ui| {
                let on = self.recording == Some(n);
                let text = if on { "Pulsa la combinación…".into() } else { pretty_hotkey(key) };
                let b = ui
                    .add(egui::Button::new(text).selected(on).min_size(vec2(190.0, 30.0)))
                    .on_hover_text("Pulsa para cambiarlo. Ctrl o Alt con una letra, o una tecla F.");
                if b.clicked() {
                    self.recording = if on { None } else { Some(n) };
                }
                if on && let Some(k) = pressed_hotkey(ui) {
                    *key = k;
                    self.recording = None;
                }
                if key != default && ui.button("Restablecer").clicked() {
                    *key = default.into();
                    self.recording = None;
                }
                if self.rejected.contains(key) {
                    let culprit = match self.others.as_slice() {
                        [] => "Lo usa otro programa".to_owned(),
                        names => format!("Ocupado: ¿{}?", names.join(" o ")),
                    };
                    ui.colored_label(t.danger, culprit);
                }
            });
        }
    }
}

fn section(ui: &mut Ui, t: &Theme, icon: &str, title: &str) {
    if ui.cursor().top() > ui.max_rect().top() + 30.0 {
        ui.add_space(18.0);
    }
    ui.horizontal(|ui| {
        ui.label(RichText::new(icon).size(20.0).color(t.muted));
        ui.label(RichText::new(title).font(strong(17.0)));
    });
    ui.add_space(4.0);
}

fn row(ui: &mut Ui, label: &str, content: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            vec2(140.0, 30.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_width(140.0);
                ui.label(label);
            },
        );
        content(ui);
    });
}
