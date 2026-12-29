//! Proceso residente: bandeja, atajos y nada más. No carga la interfaz ni el controlador
//! gráfico, que ocupan más de 100 MB; los abre otro proceso y solo mientras hacen falta.

use std::io::{BufRead, BufReader, Write};
use std::process::{ChildStdin, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};

use bknshot_application::{Command, FromUi, ImageStore, SettingsStore, ToUi};
use bknshot_infrastructure::{Hotkeys, desktop, keyboard};

use crate::graphics::Graphics;

pub const UI_FLAG: &str = "--ui";

enum Event {
    Command(Command),
    /// Mensaje del proceso de interfaz con ese número. `None`: ha terminado.
    Ui(u32, Option<FromUi>),
}

struct Ui {
    pid: u32,
    /// Al soltarlo, el otro proceso se cierra en cuanto no tenga nada abierto.
    orders: ChildStdin,
    /// Mensajes enviados antes de saber si el motor gráfico funciona, por si hay que repetirlos.
    /// `None`: ya ha dibujado.
    unconfirmed: Option<Vec<ToUi>>,
}

#[derive(Clone)]
struct Mailbox(Sender<Event>, desktop::Waker);

impl Mailbox {
    fn post(&self, e: Event) {
        let _ = self.0.send(e);
        self.1.wake();
    }
}

struct Resident {
    settings: Arc<dyn SettingsStore>,
    store: Arc<dyn ImageStore>,
    hotkeys: Hotkeys,
    rejected: Vec<String>,
    mailbox: Mailbox,
    ui: Option<Ui>,
    graphics: Graphics,
}

pub fn run(
    settings: Arc<dyn SettingsStore>,
    store: Arc<dyn ImageStore>,
    instance: desktop::SingleInstance,
    greet: bool,
) {
    let (tx, events) = channel();
    let mailbox = Mailbox(tx, desktop::Waker::current_thread());
    let sender = || {
        let m = mailbox.clone();
        move |c| m.post(Event::Command(c))
    };
    let mut hotkeys = Hotkeys::new(sender());
    let rejected = hotkeys.apply(&settings.load());
    let _tray = desktop::Tray::new(sender());
    let on_request = sender();
    instance.listen(move || on_request(Command::CaptureRegion));

    let mut this = Resident { settings, store, hotkeys, rejected, mailbox, ui: None, graphics: Graphics::OpenGl };
    let taken = !keyboard::detect(&this.settings.load()).is_empty();
    if greet || taken || !this.rejected.is_empty() {
        this.send(ToUi::Greet(this.rejected.clone()));
    }
    // Al abrirlo a mano se enseña cómo liberar la tecla; al iniciar sesión basta el aviso.
    if greet && taken {
        this.handle(Event::Command(Command::OpenSettings));
    }
    desktop::message_loop(|| events.try_iter().all(|e| this.handle(e)));
}

impl Resident {
    /// Devuelve `false` para terminar.
    fn handle(&mut self, event: Event) -> bool {
        match event {
            Event::Command(Command::Quit) => {
                if let Some(ui) = &mut self.ui {
                    let _ = writeln!(ui.orders, "{}", ToUi::Run(Command::Quit));
                }
                return false;
            }
            Event::Command(Command::OpenFolder) => {
                desktop::open_folder(&self.store.directory(&self.settings.load()));
            }
            Event::Command(c) => {
                self.send(ToUi::Run(c));
                if c == Command::OpenSettings {
                    self.send(ToUi::RejectedHotkeys(self.rejected.clone()));
                }
            }
            Event::Ui(_, Some(FromUi::HotkeysChanged)) => {
                self.rejected = self.hotkeys.apply(&self.settings.load());
                self.send(ToUi::RejectedHotkeys(self.rejected.clone()));
            }
            Event::Ui(pid, answer) => {
                let Some(ui) = self.ui.as_mut().filter(|ui| ui.pid == pid) else { return true };
                match answer {
                    Some(FromUi::Ready) => ui.unconfirmed = None,
                    Some(_) => self.ui = None,
                    None => {
                        let lost = ui.unconfirmed.take();
                        self.ui = None;
                        if let Some(messages) = lost {
                            self.try_next_graphics(messages);
                        }
                    }
                }
            }
        }
        true
    }

    /// El proceso terminó sin dibujar nada: este equipo no admite ese motor. Se recuerda el
    /// que funcione hasta cerrar el programa.
    fn try_next_graphics(&mut self, messages: Vec<ToUi>) {
        match self.graphics.next() {
            Some(next) => {
                self.graphics = next;
                messages.into_iter().for_each(|m| self.send(m));
            }
            None => {
                self.graphics = Graphics::OpenGl;
                // En otro hilo: los atajos deben seguir atendidos con el mensaje abierto.
                std::thread::spawn(|| {
                    desktop::alert(
                        "No se pudo abrir la ventana de captura. Actualiza el controlador de tu \
                         tarjeta gráfica y vuelve a intentarlo.",
                    )
                });
            }
        }
    }

    /// Entrega el mensaje al proceso de interfaz y lo arranca si no está.
    fn send(&mut self, message: ToUi) {
        if let Some(ui) = &mut self.ui {
            desktop::allow_foreground(ui.pid);
            let sent = writeln!(ui.orders, "{message}").is_ok();
            if let Some(pending) = &mut ui.unconfirmed {
                // Si ya ha muerto, se repetirá todo cuando llegue el aviso de su cierre.
                pending.push(message);
                return;
            }
            if sent {
                return;
            }
        }
        self.ui = self.launch(&message).ok();
    }

    fn launch(&self, first: &ToUi) -> std::io::Result<Ui> {
        let mut child = std::process::Command::new(std::env::current_exe()?)
            .args([UI_FLAG, &first.to_string(), self.graphics.name()])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let pid = child.id();
        desktop::allow_foreground(pid);
        let missing = || std::io::Error::other("sin conexión");
        let orders = child.stdin.take().ok_or_else(missing)?;
        let answers = child.stdout.take().ok_or_else(missing)?;
        let mailbox = self.mailbox.clone();
        std::thread::Builder::new().stack_size(64 * 1024).spawn(move || {
            for line in BufReader::with_capacity(256, answers).lines().map_while(Result::ok) {
                if let Ok(m) = line.parse() {
                    mailbox.post(Event::Ui(pid, Some(m)));
                }
            }
            mailbox.post(Event::Ui(pid, None));
        })?;
        Ok(Ui { pid, orders, unconfirmed: Some(vec![first.clone()]) })
    }
}
