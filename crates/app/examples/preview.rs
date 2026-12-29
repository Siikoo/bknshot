//! Dibuja la interfaz en archivos PNG sin abrir ninguna ventana.
//! Uso: cargo run --example preview -- <carpeta> [captura.png]
//! Con una captura de 1920×1080 genera las imágenes del README sobre ella, a escala 150 %.

use std::path::PathBuf;
use std::sync::Arc;

use bknshot_application::*;
use bknshot_domain::*;
use bknshot_infrastructure::SkiaRenderer;
use bknshot_ui::editor::EditorView;
use bknshot_ui::settings_view::SettingsView;
use bknshot_ui::theme::{Theme, install_fonts};
use eframe::egui::{self, Pos2, pos2, vec2};
use egui_kittest::Harness;

/// Escritorio de mentira: ventanas y texto para juzgar la legibilidad.
fn desktop(r: &SkiaRenderer, w: u32, h: u32) -> RasterImage {
    let base = RasterImage::new(w, h, [206, 214, 224, 255].repeat((w * h) as usize));
    let mut sprites = Vec::new();
    let mut add = |shape, style| {
        let a = Annotation { id: AnnotationId(0), shape, style };
        sprites.extend(r.render(&a, &base).map(Arc::new));
    };
    let solid = |c| Style { color: c, fill: Fill::Solid, corner: 10.0, width: 1.0, ..Style::default() };
    let ink = |c, size| Style { color: c, font_size: size, shadow: false, ..Style::default() };
    add(Shape::Rect(Rect::from_xywh(140.0, 90.0, 900.0, 560.0)), solid(Color::WHITE));
    add(Shape::Rect(Rect::from_xywh(140.0, 90.0, 900.0, 46.0)), solid(Color::rgb(44, 62, 92)));
    let text = |x: f32, y: f32, t: &str| Shape::Text { at: Point::new(x, y), text: t.into() };
    add(text(164.0, 98.0, "Panel de ventas"), ink(Color::WHITE, 20.0));
    add(text(180.0, 160.0, "Resumen de octubre"), ink(Color::INK, 30.0));
    for n in 0..6 {
        let y = 226.0 + n as f32 * 44.0;
        add(text(180.0, y, &format!("Cliente {}   ·   cuenta 4402 118{n} 77", n + 1)), ink(Color::rgb(80, 88, 104), 18.0));
        let bar = Rect::from_xywh(620.0, y + 4.0, 90.0 + n as f32 * 48.0, 20.0);
        add(Shape::Rect(bar), solid(Color::rgb(96, 150, 220)));
    }
    add(Shape::Rect(Rect::from_xywh(180.0, 560.0, 170.0, 48.0)), solid(Color::rgb(34, 150, 100)));
    add(text(206.0, 568.0, "Exportar"), ink(Color::WHITE, 22.0));
    r.compose(&base, &base.bounds(), &sprites, &Backdrop::default()).unwrap()
}

type Script = fn(&mut Stage);

struct Stage<'a> {
    h: Harness<'a, (EditorView, Settings)>,
}

impl Stage<'_> {
    fn drag(&mut self, a: (f32, f32), b: (f32, f32)) {
        self.h.hover_at(pos2(a.0, a.1));
        self.h.step();
        self.h.drag_at(pos2(a.0, a.1));
        self.h.step();
        for n in 1..=8 {
            let t = n as f32 / 8.0;
            self.h.hover_at(pos2(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
            self.h.step();
        }
        self.h.drop_at(pos2(b.0, b.1));
        self.h.run_steps(3);
    }
    fn click(&mut self, x: f32, y: f32) {
        self.drag((x, y), (x, y));
    }
    fn key(&mut self, k: egui::Key) {
        self.h.key_press(k);
        self.h.run_steps(2);
    }
    fn session(&mut self) -> &mut EditorSession {
        &mut self.h.state_mut().0.session
    }
    fn click_label(&mut self, label: &str) {
        use egui_kittest::kittest::Queryable;
        self.h.get_by_label_contains(label).click();
        self.h.run_steps(4);
    }
    fn tweak(&mut self, f: impl FnOnce(&mut Style)) {
        let mut st = self.session().style();
        f(&mut st);
        self.session().set_style(st);
        self.session().end_style_edit();
    }
}

fn annotate(s: &mut Stage) {
    s.drag((170.0, 120.0), (1000.0, 600.0));
    s.key(egui::Key::X);
    s.drag((335.0, 226.0), (480.0, 300.0));
    s.key(egui::Key::R);
    s.drag((172.0, 548.0), (362.0, 594.0));
    s.key(egui::Key::A);
    s.drag((560.0, 500.0), (378.0, 575.0));
    s.key(egui::Key::T);
    s.click(570.0, 470.0);
    s.h.event(egui::Event::Text("Pulsa aquí".into()));
    s.h.run_steps(3);
    s.key(egui::Key::Escape);
    s.key(egui::Key::N);
    s.click(610.0, 240.0);
    s.click(610.0, 284.0);
    s.key(egui::Key::I);
    s.click(960.0, 170.0);
}

fn write(s: &mut Stage, at: (f32, f32), text: &str) {
    s.key(egui::Key::T);
    s.click(at.0, at.1);
    s.h.event(egui::Event::Text(text.into()));
    s.h.run_steps(3);
    s.key(egui::Key::Escape);
}

const README: &[(&str, ThemeChoice, Script)] = &[
    ("editor", ThemeChoice::Dark, |s| {
        s.drag((120.0, 50.0), (1100.0, 590.0));
        s.key(egui::Key::X);
        s.drag((985.0, 75.0), (1090.0, 160.0));
        s.key(egui::Key::R);
        s.drag((490.0, 128.0), (625.0, 262.0));
        s.key(egui::Key::A);
        s.drag((800.0, 330.0), (642.0, 215.0));
        write(s, (742.0, 338.0), "Mira esto");
        s.key(egui::Key::N);
        s.click(300.0, 95.0);
        s.click(560.0, 560.0);
        s.key(egui::Key::I);
        s.click(900.0, 270.0);
        s.h.hover_at(pos2(1180.0, 640.0));
        s.h.run_steps(3);
    }),
    ("flechas", ThemeChoice::Dark, |s| {
        s.drag((120.0, 50.0), (1100.0, 590.0));
        s.key(egui::Key::A);
        s.drag((960.0, 150.0), (640.0, 190.0));
        s.click_label("Forma");
    }),
    ("inicio", ThemeChoice::Dark, |s| {
        s.h.hover_at(pos2(760.0, 300.0));
        s.h.run_steps(3);
    }),
];

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("indica la carpeta de salida"));
    std::fs::create_dir_all(&out).unwrap();
    let renderer = Arc::new(SkiaRenderer::default());
    let photo = std::env::args().nth(2).map(|p| {
        let i = ::image::open(p).expect("no se pudo leer la captura").into_rgba8();
        RasterImage::new(i.width(), i.height(), i.into_raw())
    });
    let ppp = if photo.is_some() { 1.5 } else { 1.0 };
    let size = photo.as_ref().map_or(vec2(1280.0, 760.0), |i| vec2(i.width as f32, i.height as f32) / ppp);

    let scenes: &[(&str, ThemeChoice, Script)] = &[
        ("1-inicio", ThemeChoice::Dark, |s| {
            s.h.hover_at(pos2(700.0, 300.0));
            s.h.run_steps(3);
        }),
        ("2-anotada", ThemeChoice::Dark, annotate),
        ("3-flechas", ThemeChoice::Dark, |s| {
            s.drag((170.0, 120.0), (1000.0, 420.0));
            s.key(egui::Key::A);
            s.drag((250.0, 380.0), (520.0, 200.0));
            s.drag((960.0, 390.0), (640.0, 190.0));
            s.click_label("Forma");
        }),
        ("4-estilos-claro", ThemeChoice::Light, |s| {
            s.drag((170.0, 120.0), (1000.0, 420.0));
            s.key(egui::Key::A);
            s.click_label("Mis estilos");
        }),
        ("5-iconos", ThemeChoice::Dark, |s| {
            s.drag((170.0, 100.0), (1000.0, 360.0));
            s.key(egui::Key::I);
            s.h.hover_at(pos2(0.0, 0.0));
            s.h.run_steps(3);
        }),
        ("6-marco", ThemeChoice::Dark, |s| {
            annotate(s);
            s.session().backdrop.enabled = true;
            s.key(egui::Key::V);
        }),
        ("7-foco", ThemeChoice::Dark, |s| {
            s.key(egui::Key::Escape);
            s.session().select_all();
            s.key(egui::Key::F);
            s.drag((170.0, 540.0), (370.0, 620.0));
            s.drag((600.0, 210.0), (980.0, 480.0));
        }),
        ("10-galeria", ThemeChoice::Dark, |s| {
            s.session().select_all();
            s.key(egui::Key::A);
            let (mut x, mut y) = (60.0, 130.0);
            for &body in ArrowBody::ALL {
                for &head in &ArrowTip::ALL[..4] {
                    s.tweak(|st| {
                        st.arrow = ArrowStyle { body, head, ..Default::default() };
                        st.width = 6.0;
                    });
                    s.drag((x, y), (x + 200.0, y - 60.0));
                    s.session().cancel();
                    s.session().set_tool(Tool::Arrow);
                    x += 280.0;
                }
                (x, y) = (60.0, y + 150.0);
            }
        }),
        ("8-escribiendo", ThemeChoice::Dark, |s| {
            s.drag((170.0, 120.0), (1000.0, 600.0));
            s.key(egui::Key::T);
            s.click(500.0, 480.0);
            s.h.event(egui::Event::Text("Texto en vivo ñá".into()));
            s.h.run_steps(3);
        }),
    ];
    let scenes = if photo.is_some() { README } else { scenes };
    for (name, theme, script) in scenes {
        let settings = Settings { theme: *theme, ..Settings::default() };
        let windows = vec![Rect::from_xywh(140.0, 90.0, 900.0, 560.0)];
        let shot =
            photo.clone().unwrap_or_else(|| desktop(&renderer, size.x as u32, size.y as u32));
        let session = EditorSession::new(shot, ScreenLayout { windows, ..Default::default() }, &settings, renderer.clone());
        let state = (EditorView::new(session, renderer.clone(), false), settings);
        let mut ready = false;
        let h = Harness::builder().with_size(size).with_pixels_per_point(ppp).build_ui_state(
            move |ui, state: &mut (EditorView, Settings)| {
                let t = Theme::new(&state.1);
                if !ready {
                    install_fonts(ui.ctx());
                    t.apply(ui.ctx(), state.1.theme);
                    ready = true;
                    return;
                }
                let ui_full = egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(Pos2::ZERO, size));
                ui.scope_builder(ui_full, |ui| state.0.ui(ui, &t, &mut state.1));
            },
            state,
        );
        let mut stage = Stage { h };
        stage.h.run_steps(3);
        script(&mut stage);
        stage.h.render().unwrap().save(out.join(format!("{name}.png"))).unwrap();
        if *name == "6-marco" || *name == "2-anotada" {
            let e = stage.session().export().unwrap();
            ::image::RgbaImage::from_raw(e.width, e.height, e.pixels)
                .unwrap()
                .save(out.join(format!("{name}-exportada.png")))
                .unwrap();
        }
    }

    let mut ready = false;
    let mut settings = Settings::default();
    let mut view = SettingsView::default();
    if photo.is_none() {
        view.rejected.push("PrintScreen".into());
    }
    let mut h = Harness::builder().with_size(vec2(600.0, 680.0)).with_pixels_per_point(ppp).build_ui(move |ui| {
        let t = Theme::new(&settings);
        if !ready {
            install_fonts(ui.ctx());
            t.apply(ui.ctx(), settings.theme);
            ready = true;
            return;
        }
        view.ui(ui, &t, &mut settings, r"C:\Users\ana\Pictures\bknshot");
    });
    h.run_steps(4);
    h.render().unwrap().save(out.join("9-ajustes.png")).unwrap();

    help(&out);
}

/// Las instrucciones para liberar `Impr Pant`, tal como se ven en Ajustes.
fn help(out: &std::path::Path) {
    let cases = [
        ("ayuda-recortes", KeyConflict::SnippingTool, 190.0),
        ("ayuda-lightshot", KeyConflict::Lightshot, 520.0),
    ];
    for (name, conflict, height) in cases {
        let mut ready = false;
        let mut h = Harness::builder()
            .with_size(vec2(600.0, height))
            .with_pixels_per_point(1.5)
            .build_ui(move |ui| {
                let t = Theme::new(&Settings::default());
                if !ready {
                    install_fonts(ui.ctx());
                    t.apply(ui.ctx(), ThemeChoice::Dark);
                    ready = true;
                    return;
                }
                egui::Frame::new().fill(t.panel).inner_margin(24).show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    bknshot_ui::key_help::card(ui, &t, conflict);
                });
            });
        h.run_steps(4);
        h.render().unwrap().save(out.join(format!("{name}.png"))).unwrap();
    }
}
