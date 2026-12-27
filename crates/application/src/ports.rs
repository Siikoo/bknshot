//! Contratos que implementa la infraestructura.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use bknshot_domain::{Annotation, Backdrop, RasterImage, Rect};

use crate::settings::{ImageFormat, Settings};

#[derive(Debug, thiserror::Error)]
pub enum PortError {
    #[error("No se pudo capturar la pantalla: {0}")]
    Capture(String),
    #[error("No se pudo usar el portapapeles: {0}")]
    Clipboard(String),
    #[error("No se pudo acceder al archivo: {0}")]
    Storage(String),
    #[error("No se pudo leer el texto: {0}")]
    Recognition(String),
    #[error("No se pudo mostrar el aviso: {0}")]
    Notification(String),
    #[error("No se pudo imprimir: {0}")]
    Print(String),
}

pub type PortResult<T> = Result<T, PortError>;

/// Qué hay en la captura, en coordenadas de la imagen.
#[derive(Clone, Debug, Default)]
pub struct ScreenLayout {
    pub monitors: Vec<Rect>,
    /// Ventanas visibles, de delante hacia atrás.
    pub windows: Vec<Rect>,
}

/// Imagen congelada de uno o varios monitores.
pub struct CapturedScreen {
    pub image: RasterImage,
    /// Esquina superior izquierda en el escritorio virtual, en píxeles físicos.
    pub origin: (i32, i32),
    pub layout: ScreenLayout,
}

pub trait ScreenCapturer: Send + Sync {
    /// Captura todos los monitores en una sola imagen, cada uno en su sitio.
    fn capture_desktop(&self) -> PortResult<CapturedScreen>;
    /// Captura el monitor donde está el cursor.
    fn capture_active_monitor(&self) -> PortResult<CapturedScreen>;
}

pub trait Clipboard: Send + Sync {
    fn set_image(&self, image: &RasterImage) -> PortResult<()>;
    fn set_text(&self, text: &str) -> PortResult<()>;
    fn image(&self) -> PortResult<RasterImage>;
}

pub trait ImageStore: Send + Sync {
    /// Guarda con nombre automático sin sobrescribir nunca un archivo existente.
    fn save_auto(&self, image: &RasterImage, settings: &Settings) -> PortResult<PathBuf>;
    fn save_to(&self, image: &RasterImage, path: &Path, quality: u8) -> PortResult<()>;
    fn load(&self, path: &Path) -> PortResult<RasterImage>;
    fn directory(&self, settings: &Settings) -> PathBuf;
    fn suggested_name(&self, settings: &Settings, format: ImageFormat) -> String;
}

pub trait TextRecognizer: Send + Sync {
    fn recognize(&self, image: &RasterImage) -> PortResult<String>;
}

pub trait Printer: Send + Sync {
    fn print(&self, image: &RasterImage) -> PortResult<()>;
}

/// Aviso breve para el usuario.
#[derive(Clone, Debug)]
pub struct Notice {
    pub title: String,
    pub detail: String,
    pub error: bool,
    /// Al pulsar el aviso se abre este archivo.
    pub file: Option<PathBuf>,
}

impl Notice {
    pub fn info(title: impl Into<String>, detail: impl Into<String>) -> Self {
        Self { title: title.into(), detail: detail.into(), error: false, file: None }
    }
    pub fn error(title: impl Into<String>, detail: impl Into<String>) -> Self {
        Self { error: true, ..Self::info(title, detail) }
    }
    pub fn with_file(self, file: PathBuf) -> Self {
        Self { file: Some(file), ..self }
    }
}

pub trait Notifier: Send + Sync {
    fn notify(&self, notice: &Notice) -> PortResult<()>;
}

pub trait SettingsStore: Send + Sync {
    fn load(&self) -> Settings;
    fn save(&self, settings: &Settings) -> PortResult<()>;
}

/// Anotación ya dibujada, colocada en coordenadas de la imagen base.
#[derive(Clone, Debug)]
pub struct Sprite {
    pub x: i32,
    pub y: i32,
    pub image: RasterImage,
}

/// Único motor de dibujo: lo que se ve al editar es exactamente lo que se exporta.
pub trait AnnotationRenderer: Send + Sync {
    /// `None` si la anotación no ocupa ningún píxel visible.
    fn render(&self, annotation: &Annotation, base: &RasterImage) -> Option<Sprite>;
    /// Oscurece `area` salvo los `holes`.
    fn render_spotlight(&self, holes: &[(Rect, f32)], area: &Rect, strength: f32) -> Option<Sprite>;
    fn compose(
        &self,
        base: &RasterImage,
        region: &Rect,
        sprites: &[Arc<Sprite>],
        backdrop: &Backdrop,
    ) -> Option<RasterImage>;
}
