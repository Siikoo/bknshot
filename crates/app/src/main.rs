#![windows_subsystem = "windows"]
//! Punto de entrada: aquí, y solo aquí, se conectan los puertos con sus adaptadores.

use std::sync::Arc;

use bknshot_application::{CaptureActions, ToUi};
use bknshot_infrastructure::*;
use bknshot_ui::app::{App, Early, Ports, ROOT_TITLE};
use bknshot_ui::graphics::Graphics;
use bknshot_ui::resident;
use eframe::egui::ViewportBuilder;

fn main() -> eframe::Result {
    desktop::use_physical_pixels();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == resident::UI_FLAG) {
        let Some(first) = args.get(1).and_then(|m| m.parse().ok()) else { return Ok(()) };
        let graphics = args.get(2).and_then(|g| Graphics::from_name(g));
        return interface(first, graphics.unwrap_or(Graphics::OpenGl));
    }
    // Un segundo arranque solo pide una captura al que ya está abierto.
    if let Some(instance) = desktop::SingleInstance::acquire() {
        let greet = !args.iter().any(|a| a == "--background");
        let settings = Arc::new(JsonSettingsStore::default_location());
        resident::run(settings, Arc::new(DiskImageStore), instance, greet);
    }
    Ok(())
}

/// Proceso de interfaz: editor, ajustes y avisos.
fn interface(first: ToUi, graphics: Graphics) -> eframe::Result {
    if graphics.skipped() {
        return Ok(());
    }
    let ports = Ports {
        actions: Arc::new(CaptureActions {
            capturer: Arc::new(SystemCapturer),
            clipboard: Arc::new(SystemClipboard),
            store: Arc::new(DiskImageStore),
            recognizer: Arc::new(WindowsRecognizer),
            printer: Arc::new(ShellPrinter),
        }),
        renderer: Arc::new(SkiaRenderer::default()),
        notifier: Arc::new(WindowsNotifier::default()),
        settings: Arc::new(JsonSettingsStore::default_location()),
    };
    desktop::cloak_new_windows(ROOT_TITLE);
    let early = Early::start(&ports, &first);
    let mut options = eframe::NativeOptions {
        // La ventana raíz solo da vida al resto: 1×1, transparente y fuera de la pantalla.
        viewport: ViewportBuilder::default()
            .with_title(ROOT_TITLE)
            .with_inner_size([1.0, 1.0])
            .with_position([-20000.0, -20000.0])
            .with_decorations(false)
            .with_transparent(true)
            .with_taskbar(false)
            .with_active(false),
        // El tramado alteraría en ±1 los colores de la captura mostrada.
        dithering: false,
        ..Default::default()
    };
    graphics.configure(&mut options);
    eframe::run_native(
        "bknshot",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(&cc.egui_ctx, ports, first, early)))),
    )
}
