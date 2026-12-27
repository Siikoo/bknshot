use bknshot_application::{ImageFormat, PortError, PortResult, Printer};
use bknshot_domain::RasterImage;

use crate::{desktop, store};

/// Abre el diálogo de impresión de imágenes de Windows.
pub struct ShellPrinter;

impl Printer for ShellPrinter {
    fn print(&self, image: &RasterImage) -> PortResult<()> {
        let err = |e: String| PortError::Print(e);
        // Un único archivo que se reutiliza: el diálogo lo lee después de volver de aquí,
        // así que no se puede borrar al terminar.
        let path = std::env::temp_dir().join("bknshot-imprimir.png");
        let mut bytes = Vec::new();
        store::encode(image, ImageFormat::Png, 100, &mut bytes)?;
        std::fs::write(&path, bytes).map_err(|e| err(e.to_string()))?;
        if desktop::shell_open("print", &path) {
            Ok(())
        } else {
            Err(err("Windows no tiene un programa asociado para imprimir imágenes".into()))
        }
    }
}
