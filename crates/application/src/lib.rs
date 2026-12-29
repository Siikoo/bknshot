//! Casos de uso. Solo depende del dominio; el sistema operativo entra por los puertos.

pub mod actions;
pub mod command;
pub mod keyboard;
pub mod layers;
pub mod ports;
pub mod session;
pub mod settings;

pub use actions::CaptureActions;
pub use command::{Command, FromUi, ToUi};
pub use keyboard::KeyConflict;
pub use layers::{Layer, LayerKey};
pub use ports::*;
pub use session::{EditorSession, HoverTarget, TextDraft};
pub use settings::{BRAND, ImageFormat, Notifications, Settings, ThemeChoice};
