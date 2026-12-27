//! Fuentes del sistema para el texto, con reserva incluida en el binario.

use std::borrow::Cow;
use std::path::PathBuf;

use bknshot_domain::FontChoice;

/// Bytes de la fuente. La interfaz usa los mismos para que escribir y exportar coincidan.
pub fn bytes(font: FontChoice) -> Cow<'static, [u8]> {
    let (file, fallback): (_, &'static [u8]) = match font {
        FontChoice::Sans => ("seguisb.ttf", epaint_default_fonts::UBUNTU_LIGHT),
        FontChoice::Mono => ("consola.ttf", epaint_default_fonts::HACK_REGULAR),
        FontChoice::Hand => ("segoeprb.ttf", epaint_default_fonts::UBUNTU_LIGHT),
    };
    system(file).unwrap_or(Cow::Borrowed(fallback))
}

/// Fuente de la interfaz.
pub fn ui_bytes() -> Cow<'static, [u8]> {
    system("segoeui.ttf").unwrap_or(Cow::Borrowed(epaint_default_fonts::UBUNTU_LIGHT))
}

fn system(file: &str) -> Option<Cow<'static, [u8]>> {
    let root = std::env::var_os("WINDIR").map(PathBuf::from)?;
    std::fs::read(root.join("Fonts").join(file)).ok().map(Cow::Owned)
}
