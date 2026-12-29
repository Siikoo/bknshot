//! Adaptadores: aquí vive todo lo que toca el sistema operativo o el disco.
//! Ningún módulo abre conexiones de red.

pub mod capture;
pub mod clipboard;
pub mod desktop;
pub mod fonts;
pub mod hotkeys;
pub mod icons;
pub mod keyboard;
pub mod notifier;
pub mod ocr;
pub mod printer;
pub mod render;
pub mod settings_store;
pub mod store;

pub use capture::SystemCapturer;
pub use clipboard::SystemClipboard;
pub use hotkeys::Hotkeys;
pub use notifier::WindowsNotifier;
pub use ocr::WindowsRecognizer;
pub use printer::ShellPrinter;
pub use render::SkiaRenderer;
pub use settings_store::JsonSettingsStore;
pub use store::DiskImageStore;
