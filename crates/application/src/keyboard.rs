//! Programas que se quedan con `Impr Pant` aunque el atajo se registre sin errores.

use crate::settings::Settings;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyConflict {
    /// Windows abre Recortes con `Impr Pant`.
    SnippingTool,
    Lightshot,
}

/// Cuáles afectan a los atajos elegidos, según lo que hay activo en el equipo.
pub fn key_conflicts(s: &Settings, snipping: bool, lightshot: bool) -> Vec<KeyConflict> {
    let keys = [&s.hotkey_region, &s.hotkey_full, &s.hotkey_last];
    // Windows solo se queda la tecla sola; Lightshot, también con modificadores.
    let alone = keys.iter().any(|k| *k == "PrintScreen");
    let any = keys.iter().any(|k| k.ends_with("PrintScreen"));
    [(snipping && alone, KeyConflict::SnippingTool), (lightshot && any, KeyConflict::Lightshot)]
        .into_iter()
        .filter_map(|(on, c)| on.then_some(c))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warns_only_about_keys_in_use() {
        let mut s = Settings::default();
        assert_eq!(key_conflicts(&s, false, false), []);
        assert_eq!(
            key_conflicts(&s, true, true),
            [KeyConflict::SnippingTool, KeyConflict::Lightshot]
        );
        s.hotkey_region = "control+alt+S".into();
        assert_eq!(key_conflicts(&s, true, true), [KeyConflict::Lightshot]);
        s.hotkey_full = String::new();
        s.hotkey_last = String::new();
        assert_eq!(key_conflicts(&s, true, true), []);
    }
}
