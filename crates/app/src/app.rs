//! Coordina captura, editor, fijaciones y avisos. La lógica vive en `application`.

use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use bknshot_application::{
    AnnotationRenderer, CaptureActions, CapturedScreen, Command, EditorSession, FromUi, Notice,
    Notifications, Notifier, PortResult, ScreenLayout, Settings, SettingsStore, ToUi,
};
use bknshot_domain::{RasterImage, Rect as ImageRect};
use bknshot_infrastructure::{desktop, keyboard};
use eframe::egui::{self, ViewportBuilder, ViewportCommand, ViewportId, pos2, vec2};

use crate::curtain::Curtain;
use crate::editor::{EditorView, Outcome, full_screen};
use crate::settings_view::{SettingsView, pretty_hotkey};
use crate::theme::{Theme, install_fonts};
use crate::toast::Toast;

pub const ROOT_TITLE: &str = "bknshot";
const SETTINGS_TITLE: &str = "Ajustes de bknshot";
const EDITOR_TITLE: &str = "bknshot · editor";

/// Resultado de un trabajo hecho fuera del hilo de la interfaz.
enum Done {
    Notify(Notice),
    Opened(RasterImage),
    /// «Guardar como» no terminó: el editor vuelve intacto, con el motivo si hubo un error.
    SaveAborted(Option<Notice>),
    SaveFinished(Notice),
    Folder(Option<PathBuf>),
    Nothing,
}

/// Lo que llega del proceso residente.
enum Incoming {
    Message(ToUi),
    /// El residente soltó la conexión: hay que cerrar en cuanto no quede nada abierto.
    Released,
}

/// Trabajo que empieza antes de que exista la interfaz: la captura debe corresponder al
/// instante en que se pulsó la tecla, no a cuando la tarjeta gráfica esté lista.
pub enum Early {
    Nothing,
    Screen(JoinHandle<PortResult<CapturedScreen>>),
    Saved(JoinHandle<Notice>),
}

impl Early {
    pub fn start(ports: &Ports, first: &ToUi) -> Self {
        let actions = ports.actions.clone();
        match first {
            ToUi::Run(Command::CaptureRegion | Command::CaptureLastRegion) => {
                Self::Screen(std::thread::spawn(move || actions.capturer.capture_desktop()))
            }
            ToUi::Run(Command::CaptureFullScreen) => {
                let settings = ports.settings.load();
                Self::Saved(std::thread::spawn(move || save_full_screen(&actions, &settings)))
            }
            _ => Self::Nothing,
        }
    }
}

/// Margen antes de cerrarse, para que varias capturas seguidas no paguen el arranque.
const LINGER: Duration = Duration::from_secs(10);
/// Cada cuánto se vuelve a mirar, con Ajustes abierto, si otro programa sigue usando `Impr Pant`.
const RECHECK: Duration = Duration::from_secs(1);

struct ActiveEditor {
    view: EditorView,
    origin: (i32, i32),
    size: (u32, u32),
    /// Oculto mientras hay un diálogo abierto, que si no quedaría debajo.
    suspended: bool,
    covered: bool,
    curtain: Curtain,
}

pub struct Ports {
    pub actions: Arc<CaptureActions>,
    pub renderer: Arc<dyn AnnotationRenderer>,
    pub settings: Arc<dyn SettingsStore>,
    pub notifier: Arc<dyn Notifier>,
}

pub struct App {
    ports: Ports,
    settings: Settings,
    theme: Theme,
    incoming: Receiver<Incoming>,
    early: Early,
    /// Trabajos en segundo plano sin terminar.
    jobs: usize,
    idle_since: Option<Instant>,
    idle_reported: bool,
    /// Fotogramas dibujados, hasta confirmar que el motor gráfico funciona.
    drawn: u8,
    released: bool,
    done_tx: Sender<Done>,
    done: Receiver<Done>,
    editor: Option<ActiveEditor>,
    settings_view: Option<SettingsView>,
    rejected_hotkeys: Vec<String>,
    toast: Option<Toast>,
    delayed: Option<Instant>,
    root_hidden: bool,
}

impl App {
    pub fn new(
        ctx: &egui::Context,
        ports: Ports,
        first: ToUi,
        early: Early,
    ) -> Self {
        install_fonts(ctx);
        let settings = ports.settings.load();
        let theme = Theme::new(&settings);
        theme.apply(ctx, settings.theme);

        let (tx, incoming) = channel();
        let _ = tx.send(Incoming::Message(first));
        let waker = ctx.clone();
        std::thread::spawn(move || {
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                if let Ok(m) = line.parse() {
                    let _ = tx.send(Incoming::Message(m));
                    waker.request_repaint();
                }
            }
            let _ = tx.send(Incoming::Released);
            waker.request_repaint();
        });
        let (done_tx, done) = channel();
        Self {
            ports,
            settings,
            theme,
            incoming,
            early,
            jobs: 0,
            idle_since: None,
            idle_reported: false,
            drawn: 0,
            released: false,
            done_tx,
            done,
            editor: None,
            settings_view: None,
            rejected_hotkeys: Vec::new(),
            toast: None,
            delayed: None,
            root_hidden: false,
        }
    }

    fn hear(&mut self, ctx: &egui::Context, message: ToUi) {
        match message {
            ToUi::Run(c) => self.run(ctx, c),
            ToUi::RejectedHotkeys(keys) => {
                if let Some(v) = &mut self.settings_view {
                    v.rejected = keys.clone();
                }
                self.rejected_hotkeys = keys;
            }
            ToUi::Greet(_) if !keyboard::detect(&self.settings).is_empty() => {
                self.notify(Notice::error(
                    "Otro programa usa Impr Pant",
                    "Abre Ajustes desde el icono de la bandeja para ver cómo arreglarlo.",
                ));
            }
            ToUi::Greet(rejected) if rejected.is_empty() => {
                let key = pretty_hotkey(&self.settings.hotkey_region);
                self.notify(Notice::info("bknshot está listo", format!("Pulsa {key} para capturar.")));
            }
            ToUi::Greet(rejected) => {
                let keys: Vec<_> = rejected.iter().map(|k| pretty_hotkey(k)).collect();
                self.notify(Notice::error(
                    format!("Atajo ocupado: {}", keys.join(", ")),
                    "Lo usa otro programa. Ciérralo o elige otro en Ajustes.",
                ));
            }
        }
    }

    /// Cierra este proceso cuando no queda nada abierto: el controlador gráfico ocupa mucha
    /// memoria y no la devuelve de otra forma. Se pide permiso al residente y se espera a que
    /// suelte la conexión, así ninguna orden enviada a la vez se pierde.
    fn rest(&mut self, ctx: &egui::Context) {
        let busy = self.editor.is_some()
            || self.settings_view.is_some()
            || self.toast.is_some()
            || self.delayed.is_some()
            || self.jobs > 0;
        if busy {
            self.idle_since = None;
            self.idle_reported = false;
            return;
        }
        if self.released {
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Close);
            return;
        }
        if self.idle_reported {
            return;
        }
        let left = LINGER.saturating_sub(self.idle_since.get_or_insert_with(Instant::now).elapsed());
        if left.is_zero() {
            self.idle_reported = true;
            report(FromUi::Idle);
        } else {
            ctx.request_repaint_after(left);
        }
    }

    /// Muestra un aviso como prefiera el usuario. Los errores se ven siempre.
    fn notify(&mut self, notice: Notice) {
        let shown = match self.settings.notifications {
            Notifications::Off if !notice.error => return,
            Notifications::Discreet => false,
            Notifications::Windows | Notifications::Off => {
                self.ports.notifier.notify(&notice).is_ok()
            }
        };
        self.toast = (!shown).then(|| Toast::new(notice));
    }

    fn spawn(&mut self, ctx: &egui::Context, job: impl FnOnce() -> Done + Send + 'static) {
        self.jobs += 1;
        let (tx, ctx) = (self.done_tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            // Un fallo inesperado no debe dejar el proceso abierto para siempre.
            let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
            let _ = tx.send(done.unwrap_or_else(|_| {
                Done::SaveAborted(Some(Notice::error("Algo salió mal", "Repite la operación.")))
            }));
            ctx.request_repaint();
        });
    }

    fn save_settings(&mut self) {
        if let Err(e) = self.ports.settings.save(&self.settings) {
            self.notify(Notice::error("No se guardaron los ajustes", e.to_string()));
        }
    }

    // --- Comandos ---------------------------------------------------------

    fn run(&mut self, ctx: &egui::Context, command: Command) {
        match command {
            Command::CaptureRegion => self.capture(ctx, None),
            Command::CaptureLastRegion => self.capture(ctx, self.settings.last_region),
            Command::CaptureFullScreen => {
                let early = std::mem::replace(&mut self.early, Early::Nothing);
                let (actions, settings) = (self.ports.actions.clone(), self.settings.clone());
                self.spawn(ctx, move || {
                    Done::Notify(match early {
                        Early::Saved(job) => job.join().unwrap_or_else(|_| {
                            Notice::error("No se guardó la captura", "Repite la operación.")
                        }),
                        _ => save_full_screen(&actions, &settings),
                    })
                });
            }
            Command::CaptureDelayed(s) => {
                let wait = Duration::from_secs(s.into());
                self.delayed = Some(Instant::now() + wait);
                self.notify(Notice::info("Captura programada", format!("En {s} segundos.")));
                ctx.request_repaint_after(wait);
            }
            Command::OpenImage => {
                let store = self.ports.actions.store.clone();
                let dir = store.directory(&self.settings);
                self.spawn(ctx, move || {
                    let file = rfd::FileDialog::new()
                        .set_title("Editar una imagen")
                        .set_directory(dir)
                        .add_filter("Imágenes", &["png", "jpg", "jpeg", "webp", "bmp"])
                        .pick_file();
                    match file.map(|f| store.load(&f)) {
                        None => Done::Nothing,
                        Some(Ok(i)) => Done::Opened(i),
                        Some(Err(e)) => {
                            Done::Notify(Notice::error("No se abrió la imagen", e.to_string()))
                        }
                    }
                });
            }
            Command::PasteImage => match self.ports.actions.clipboard.image() {
                Ok(i) => self.edit_image(ctx, i),
                Err(_) => {
                    self.notify(Notice::error("No hay ninguna imagen", "Copia una imagen y repite."))
                }
            },
            Command::OpenFolder => {
                desktop::open_folder(&self.ports.actions.store.directory(&self.settings));
            }
            Command::OpenSettings => {
                if let Some(enabled) = desktop::launches_at_login() {
                    self.settings.launch_at_login = enabled;
                }
                let view = self.settings_view.get_or_insert_default();
                view.rejected = self.rejected_hotkeys.clone();
                view.conflicts = keyboard::detect(&self.settings);
                ctx.send_viewport_cmd_to(settings_viewport(), ViewportCommand::Focus);
            }
            Command::Quit => ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Close),
        }
    }

    fn capture(&mut self, ctx: &egui::Context, region: Option<ImageRect>) {
        if self.editor.is_some() {
            return;
        }
        self.toast = None;
        self.delayed = None;
        // Una textura no puede pasar del límite de la GPU: con un escritorio gigantesco se
        // captura solo el monitor activo en vez de fallar.
        let limit = ctx.input(|i| i.max_texture_side) as u32;
        let capturer = &self.ports.actions.capturer;
        let early = match std::mem::replace(&mut self.early, Early::Nothing) {
            Early::Screen(job) => job.join().ok(),
            _ => None,
        };
        let screen = early.unwrap_or_else(|| capturer.capture_desktop()).and_then(|s| {
            let fits = s.image.width.max(s.image.height) <= limit;
            if fits { Ok(s) } else { capturer.capture_active_monitor() }
        });
        match screen {
            Ok(s) => {
                let place = (s.origin, (s.image.width, s.image.height));
                self.open_editor(ctx, s.image, s.layout, region, place, false);
            }
            Err(e) => self.notify(Notice::error("No se pudo capturar", e.to_string())),
        }
    }

    fn edit_image(&mut self, ctx: &egui::Context, image: RasterImage) {
        if self.editor.is_some() {
            return;
        }
        let limit = ctx.input(|i| i.max_texture_side) as u32;
        if image.width.max(image.height) > limit || image.width.min(image.height) == 0 {
            let detail = format!("El máximo es {limit} píxeles por lado.");
            self.notify(Notice::error("Imagen demasiado grande", detail));
            return;
        }
        // Solo interesa saber qué monitor está activo y cuánto mide.
        let place = match self.ports.actions.capturer.capture_active_monitor() {
            Ok(s) => (s.origin, (s.image.width, s.image.height)),
            Err(e) => {
                self.notify(Notice::error("No se pudo abrir el editor", e.to_string()));
                return;
            }
        };
        let all = image.bounds();
        self.open_editor(ctx, image, ScreenLayout::default(), Some(all), place, true);
    }

    fn open_editor(
        &mut self,
        ctx: &egui::Context,
        image: RasterImage,
        layout: ScreenLayout,
        region: Option<ImageRect>,
        (origin, size): ((i32, i32), (u32, u32)),
        fit: bool,
    ) {
        desktop::reserve(EDITOR_TITLE, origin, size);
        let renderer = self.ports.renderer.clone();
        let mut session = EditorSession::new(image, layout, &self.settings, renderer.clone());
        if let Some(r) = region {
            session.set_selection(r);
        }
        let view = EditorView::new(session, renderer, fit);
        self.editor = Some(ActiveEditor {
            view,
            origin,
            size,
            suspended: false,
            covered: false,
            curtain: Curtain::default(),
        });
        ctx.request_repaint();
    }

    // --- Editor -----------------------------------------------------------

    fn show_editor(&mut self, ctx: &egui::Context) {
        let Some(editor) = &mut self.editor else { return };
        if editor.suspended {
            return;
        }
        let ppp = ctx.native_pixels_per_point().unwrap_or(1.0);
        let builder = ViewportBuilder::default()
            .with_title(EDITOR_TITLE)
            .with_position(pos2(editor.origin.0 as f32, editor.origin.1 as f32) / ppp)
            .with_inner_size(vec2(editor.size.0 as f32, editor.size.1 as f32) / ppp)
            .with_clamp_size_to_monitor_size(false)
            .with_decorations(false)
            .with_resizable(false)
            .with_taskbar(false)
            .with_always_on_top();
        let (theme, settings) = (self.theme, &mut self.settings);
        let id = ViewportId::from_hash_of("editor");
        let (outcome, painted) = ctx.show_viewport_immediate(id, builder, |ui, _| {
            let outcome = editor.view.ui(ui, &theme, settings);
            let closed = ui.input(|i| i.viewport().close_requested());
            let ppp = ui.ctx().pixels_per_point();
            let painted = full_screen(ui.ctx()).size() * ppp;
            (if closed { Some(Outcome::Close) } else { outcome }, painted)
        });
        let wanted = vec2(editor.size.0 as f32, editor.size.1 as f32);
        let settled = (painted - wanted).abs().max_elem() < 2.0;
        editor.curtain.after_frame(ctx, EDITOR_TITLE, settled);
        let found = desktop::hold(EDITOR_TITLE, !editor.covered);
        if !editor.covered {
            editor.covered = found;
            ctx.request_repaint();
        }
        if let Some(o) = outcome {
            self.finish(ctx, o);
        }
    }

    fn close_editor(&mut self) {
        if let Some(e) = self.editor.take() {
            let s = &e.view.session;
            self.settings.styles = s.styles().clone();
            self.settings.backdrop = s.backdrop;
            // Una imagen abierta de disco no dice nada sobre la zona de pantalla.
            if e.view.is_capture() {
                self.settings.last_region = s.selection().or(self.settings.last_region);
            }
            self.save_settings();
        }
    }

    fn finish(&mut self, ctx: &egui::Context, outcome: Outcome) {
        let Some(editor) = &mut self.editor else { return };
        let actions = self.ports.actions.clone();
        let settings = self.settings.clone();
        match outcome {
            Outcome::Close => return self.close_editor(),
            Outcome::CopyColor(c) => {
                self.close_editor();
                self.notify(match actions.clipboard.set_text(&c.hex()) {
                    Ok(()) => Notice::info(format!("Color {} copiado", c.hex()), "Listo para pegar."),
                    Err(e) => Notice::error("No se copió el color", e.to_string()),
                });
                return;
            }
            Outcome::ExtractText => {
                let Some(crop) = editor.view.session.raw_crop() else { return };
                self.close_editor();
                self.spawn(ctx, move || {
                    Done::Notify(match actions.extract_text(&crop) {
                        Ok(t) if t.trim().is_empty() => {
                            Notice::error("No se encontró texto", "Prueba con una zona más ajustada.")
                        }
                        Ok(_) => Notice::info("Texto copiado", "Listo para pegar."),
                        Err(e) => Notice::error("No se pudo leer el texto", e.to_string()),
                    })
                });
                return;
            }
            _ => {}
        }

        let Some(image) = editor.view.session.export() else { return };
        match outcome {
            Outcome::SaveAs => {
                editor.suspended = true;
                editor.covered = false;
                editor.curtain = Curtain::default();
                let dir = actions.store.directory(&settings);
                let name = actions.store.suggested_name(&settings, settings.format);
                self.spawn(ctx, move || {
                    let _ = std::fs::create_dir_all(&dir);
                    let file = rfd::FileDialog::new()
                        .set_title("Guardar captura")
                        .set_directory(dir)
                        .set_file_name(name)
                        .add_filter("PNG", &["png"])
                        .add_filter("JPEG", &["jpg", "jpeg"])
                        .save_file();
                    let Some(path) = file else { return Done::SaveAborted(None) };
                    match actions.save_as(&image, &path, &settings) {
                        Ok(()) => Done::SaveFinished(saved(path)),
                        // El editor vuelve a abrirse: no se pierde el trabajo por un disco lleno.
                        Err(e) => Done::SaveAborted(Some(Notice::error(
                            "No se guardó la captura",
                            e.to_string(),
                        ))),
                    }
                });
            }
            Outcome::Copy => {
                self.close_editor();
                self.spawn(ctx, move || {
                    Done::Notify(match actions.copy(&image) {
                        Ok(()) => copied(&image),
                        Err(e) => Notice::error("No se copió la captura", e.to_string()),
                    })
                });
            }
            Outcome::Save => {
                self.close_editor();
                self.spawn(ctx, move || {
                    Done::Notify(match actions.quick_save(&image, &settings) {
                        Ok(p) => saved(p),
                        Err(e) => Notice::error("No se guardó la captura", e.to_string()),
                    })
                });
            }
            Outcome::Print => {
                self.close_editor();
                self.spawn(ctx, move || {
                    Done::Notify(match actions.print(&image) {
                        Ok(()) => Notice::info("Enviado a imprimir", "Elige la impresora."),
                        Err(e) => Notice::error("No se pudo imprimir", e.to_string()),
                    })
                });
            }
            Outcome::Close | Outcome::CopyColor(_) | Outcome::ExtractText => {}
        }
    }

    fn receive(&mut self, ctx: &egui::Context, done: Done) {
        self.jobs -= 1;
        match done {
            Done::Notify(t) => self.notify(t),
            Done::Opened(image) => self.edit_image(ctx, image),
            Done::SaveAborted(problem) => {
                if let Some(n) = problem {
                    self.notify(n);
                }
                if let Some(e) = &mut self.editor {
                    e.suspended = false;
                }
            }
            Done::SaveFinished(t) => {
                self.close_editor();
                self.notify(t);
            }
            Done::Folder(Some(dir)) => {
                self.settings.save_dir = Some(dir);
                self.save_settings();
            }
            Done::Folder(None) | Done::Nothing => {}
        }
    }

    // --- Otras ventanas ---------------------------------------------------

    fn show_settings(&mut self, ctx: &egui::Context) {
        let Some(view) = &mut self.settings_view else { return };
        let icon = desktop::app_icon(64);
        let builder = ViewportBuilder::default()
            .with_title(SETTINGS_TITLE)
            .with_icon(egui::IconData { rgba: icon, width: 64, height: 64 })
            .with_inner_size([600.0, 760.0])
            .with_min_inner_size([520.0, 400.0]);
        let before = self.settings.clone();
        let folder = self.ports.actions.store.directory(&self.settings).display().to_string();
        let (theme, settings) = (self.theme, &mut self.settings);
        let (request, closed) = ctx.show_viewport_immediate(settings_viewport(), builder, |ui, _| {
            let request = view.ui(ui, &theme, settings, &folder);
            (request, ui.input(|i| i.viewport().close_requested()))
        });

        let new = view.curtain.is_new();
        view.curtain.after_frame(ctx, SETTINGS_TITLE, !new);
        if new {
            desktop::center(SETTINGS_TITLE);
        }
        // Tras el cambio se vuelve a mirar ya, y el residente registra la tecla de nuevo.
        let claimed = request.claim_print_screen.then(keyboard::claim_print_screen);
        if claimed.is_some() {
            view.checked = None;
        }
        let s = &self.settings;
        let keys = |s: &Settings| [&s.hotkey_region, &s.hotkey_full, &s.hotkey_last].map(String::clone);
        // Los atajos son del residente: los lee del archivo y contesta cuáles fallaron.
        let mut changed_keys = keys(&before) != keys(s);
        // El arreglo se hace fuera del programa: se vuelve a mirar mientras la ventana está abierta.
        if changed_keys || view.checked.is_none_or(|at| at.elapsed() >= RECHECK) {
            let found = keyboard::detect(s);
            // Si alguien suelta la tecla, hay que registrarla de nuevo.
            changed_keys |= found != view.conflicts;
            view.conflicts = found;
            view.others = keyboard::other_capture_apps();
            view.checked = Some(Instant::now());
        }
        ctx.request_repaint_after(RECHECK);
        if (before.theme, before.accent) != (s.theme, s.accent) {
            self.theme = Theme::new(s);
            self.theme.apply(ctx, s.theme);
        }
        if before.launch_at_login != s.launch_at_login
            && let Err(e) = desktop::set_launch_at_login(s.launch_at_login)
        {
            self.settings.launch_at_login = before.launch_at_login;
            self.notify(Notice::error("No se cambió el inicio automático", e));
        }
        match claimed {
            Some(Ok(())) => self.notify(Notice::info(
                "Impr Pant es de bknshot",
                "Si Recortes se sigue abriendo, cierra sesión y vuelve a entrar.",
            )),
            Some(Err(e)) => self.notify(Notice::error("No se pudo liberar Impr Pant", e.to_string())),
            None => {}
        }
        if changed_keys {
            self.save_settings();
            report(FromUi::HotkeysChanged);
        }
        if request.choose_folder {
            self.spawn(ctx, || Done::Folder(rfd::FileDialog::new().pick_folder()));
        }
        if closed {
            self.settings_view = None;
            self.save_settings();
        }
    }
}

/// Escribe al residente. Si ya no está, no hay a quién avisar.
fn report(message: FromUi) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{message}").and_then(|()| out.flush());
}

fn save_full_screen(actions: &CaptureActions, settings: &Settings) -> Notice {
    match actions.save_full_screen(settings) {
        Ok(p) => saved(p),
        Err(e) => Notice::error("No se guardó la captura", e.to_string()),
    }
}

fn settings_viewport() -> ViewportId {
    ViewportId::from_hash_of("settings")
}

fn copied(image: &RasterImage) -> Notice {
    Notice::info("Captura copiada", format!("{} × {} píxeles", image.width, image.height))
}

fn saved(path: PathBuf) -> Notice {
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    Notice::info("Captura guardada", format!("{name} · pulsa para abrirla")).with_file(path)
}

impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        while let Ok(d) = self.done.try_recv() {
            self.receive(ctx, d);
        }
        while let Ok(m) = self.incoming.try_recv() {
            match m {
                Incoming::Message(m) => self.hear(ctx, m),
                Incoming::Released => self.released = true,
            }
        }
        if self.delayed.is_some_and(|at| Instant::now() >= at) {
            self.capture(ctx, None);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if !self.root_hidden {
            self.root_hidden = desktop::hide_from_switcher(ROOT_TITLE);
        }
        self.show_settings(&ctx);
        self.show_editor(&ctx);
        let theme = self.theme;
        if self.toast.as_mut().is_some_and(|t| !t.show(&ctx, &theme)) {
            self.toast = None;
        }
        self.rest(&ctx);
        // El segundo fotograma demuestra que el primero llegó a pintarse sin fallar.
        if self.drawn < 2 {
            self.drawn += 1;
            if self.drawn == 2 {
                report(FromUi::Ready);
            }
            ctx.request_repaint();
        }
    }
}
