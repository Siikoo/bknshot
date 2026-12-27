use std::sync::{Arc, Mutex};

use bknshot_application::{Command, Settings};
use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

type Bindings = Arc<Mutex<Vec<(HotKey, Command)>>>;

/// Atajos globales. Debe crearse y usarse en el hilo de la interfaz.
pub struct Hotkeys {
    manager: Option<GlobalHotKeyManager>,
    bindings: Bindings,
}

impl Hotkeys {
    pub fn new(on_command: impl Fn(Command) + Send + Sync + 'static) -> Self {
        let bindings = Bindings::default();
        let shared = bindings.clone();
        GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
            if e.state() != HotKeyState::Pressed {
                return;
            }
            let command = shared
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .iter()
                .find(|(k, _)| k.id() == e.id())
                .map(|(_, c)| *c);
            if let Some(c) = command {
                on_command(c);
            }
        }));
        Self { manager: GlobalHotKeyManager::new().ok(), bindings }
    }

    /// Sustituye los atajos activos. Devuelve los que no se pudieron registrar.
    pub fn apply(&mut self, s: &Settings) -> Vec<String> {
        let mut bindings = self.bindings.lock().unwrap_or_else(|p| p.into_inner());
        let wanted = [
            (&s.hotkey_region, Command::CaptureRegion),
            (&s.hotkey_full, Command::CaptureFullScreen),
            (&s.hotkey_last, Command::CaptureLastRegion),
        ];
        let Some(manager) = &self.manager else {
            return wanted.iter().map(|(k, _)| k.to_string()).collect();
        };
        for (key, _) in bindings.drain(..) {
            let _ = manager.unregister(key);
        }
        let mut failed = Vec::new();
        for (text, command) in wanted.into_iter().filter(|(t, _)| !t.trim().is_empty()) {
            match text.parse::<HotKey>() {
                Ok(key) if manager.register(key).is_ok() => bindings.push((key, command)),
                _ => failed.push(text.clone()),
            }
        }
        failed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_hotkeys_parse() {
        let s = Settings::default();
        for k in [s.hotkey_region, s.hotkey_full, s.hotkey_last] {
            assert!(k.parse::<HotKey>().is_ok(), "{k}");
        }
    }
}
