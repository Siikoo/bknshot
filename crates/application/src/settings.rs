use std::collections::BTreeMap;
use std::path::PathBuf;

use bknshot_domain::{
    ArrowBody, ArrowStyle, ArrowTip, Backdrop, Color, LineStyle, Preset, Rect, Style, Tool,
};
use serde::{Deserialize, Serialize};

const VERSION: u32 = 3;

/// Azul violáceo del logotipo: el único color de la interfaz.
pub const BRAND: Color = Color::rgb(92, 98, 236);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImageFormat {
    #[default]
    Png,
    Jpeg,
}

impl ImageFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeChoice {
    #[default]
    Dark,
    Light,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Notifications {
    #[default]
    Windows,
    /// Aviso propio, pequeño, en la esquina.
    Discreet,
    /// Solo se avisa de los errores: un guardado fallido no puede pasar inadvertido.
    Off,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Los archivos anteriores a este campo se leen como versión 0.
    #[serde(default)]
    pub version: u32,
    pub hotkey_region: String,
    pub hotkey_full: String,
    pub hotkey_last: String,
    /// `None`: carpeta Imágenes del usuario.
    pub save_dir: Option<PathBuf>,
    pub format: ImageFormat,
    pub jpeg_quality: u8,
    /// Admite `{fecha}` y `{hora}`.
    pub file_pattern: String,
    pub copy_on_save: bool,
    /// Lupa con el color exacto junto al puntero al elegir la zona.
    pub loupe: bool,
    pub launch_at_login: bool,
    pub theme: ThemeChoice,
    /// `None`: neutro, blanco sobre oscuro o negro sobre claro.
    pub accent: Option<Color>,
    pub notifications: Notifications,
    pub palette: Vec<Color>,
    pub styles: BTreeMap<Tool, Style>,
    pub presets: Vec<Preset>,
    pub backdrop: Backdrop,
    pub last_region: Option<Rect>,
}

impl Default for Settings {
    fn default() -> Self {
        let c = Color::rgb;
        Self {
            version: VERSION,
            hotkey_region: "PrintScreen".into(),
            hotkey_full: "shift+PrintScreen".into(),
            hotkey_last: "control+PrintScreen".into(),
            save_dir: None,
            format: ImageFormat::Png,
            jpeg_quality: 90,
            file_pattern: "Captura {fecha} {hora}".into(),
            copy_on_save: true,
            loupe: false,
            launch_at_login: false,
            theme: ThemeChoice::Dark,
            accent: Some(BRAND),
            notifications: Notifications::Windows,
            palette: vec![
                c(255, 69, 58),
                c(255, 149, 0),
                c(255, 204, 0),
                c(48, 176, 84),
                c(10, 132, 255),
                c(162, 89, 230),
                Color::WHITE,
                Color::INK,
            ],
            styles: BTreeMap::new(),
            presets: default_presets(),
            backdrop: Backdrop::default(),
            last_region: None,
        }
    }
}

impl Settings {
    /// Pone al día unos ajustes guardados por una versión anterior.
    pub fn migrated(mut self) -> Self {
        if self.version < 2 {
            // Flechas rectas de bordes redondeados, conservando el color y el grosor elegidos.
            if let Some(s) = self.styles.get_mut(&Tool::Arrow) {
                s.arrow = ArrowStyle::default();
            }
            const OLD: [&str; 8] = [
                "Clásica", "Curva", "Moderna", "Redonda", "A mano", "Bloque", "Conector", "Medida",
            ];
            let new = default_presets();
            self.presets.retain(|p| {
                p.tool != Tool::Arrow || !(OLD.contains(&p.name.as_str()) || new.contains(p))
            });
            self.presets.splice(0..0, new);
        }
        if self.version < 1 {
            // El acento ámbar y la paleta de entonces, solo si nadie los cambió.
            let c = Color::rgb;
            if self.accent == Some(c(255, 178, 36)) {
                self.accent = None;
            }
            let old_palette = [
                c(255, 59, 71),
                c(255, 140, 26),
                c(255, 221, 51),
                c(34, 178, 102),
                c(38, 132, 255),
                c(146, 84, 240),
                Color::WHITE,
                c(22, 24, 29),
            ];
            if self.palette == old_palette {
                self.palette = Self::default().palette;
            }
            // Era relativa a un solo monitor; ahora lo es a todo el escritorio.
            self.last_region = None;
        }
        if self.version < 3 {
            // El acento de la marca sustituye al neutro; quien ya eligió un color lo conserva.
            self.accent = self.accent.or(Some(BRAND));
        }
        self.version = VERSION;
        self
    }

    pub fn style(&self, tool: Tool) -> Style {
        self.styles.get(&tool).copied().unwrap_or_else(|| Style::default_for(tool))
    }
}

fn default_presets() -> Vec<Preset> {
    let arrow = |name: &str, color, width, arrow, line, outline| Preset {
        name: name.into(),
        tool: Tool::Arrow,
        style: Style { color, width, arrow, line, outline, ..Style::default_for(Tool::Arrow) },
    };
    let a = ArrowStyle::default();
    use ArrowBody::*;
    let c = Color::rgb;
    let solid = LineStyle::Solid;
    vec![
        arrow("Moderna", c(255, 69, 58), 6.0, a, solid, false),
        arrow("Abierta", c(10, 132, 255), 7.0, ArrowStyle { head: ArrowTip::Open, ..a }, solid, true),
        arrow("A mano", c(255, 149, 0), 5.0, ArrowStyle { body: Sketch, ..a }, solid, false),
        arrow("Bloque", c(162, 89, 230), 8.0, ArrowStyle { body: Block, ..a }, solid, true),
        arrow(
            "Conector",
            c(48, 176, 84),
            4.0,
            ArrowStyle { tail: ArrowTip::Circle, ..a },
            LineStyle::Dashed,
            false,
        ),
        arrow(
            "Medida",
            Color::INK,
            3.0,
            ArrowStyle { head: ArrowTip::Bar, tail: ArrowTip::Bar, ..a },
            solid,
            true,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_renews_arrows_but_keeps_what_the_user_made() {
        let mine = Preset { name: "La mía".into(), ..default_presets()[0].clone() };
        let old = Preset { name: "Clásica".into(), ..mine.clone() };
        let blue = Color::rgb(0, 0, 255);
        let straight = ArrowStyle { bend: 0.2, body: ArrowBody::Tapered, ..Default::default() };
        let style = Style { color: blue, arrow: straight, ..Style::default() };
        let s = Settings {
            version: 0,
            presets: vec![old, mine.clone()],
            styles: BTreeMap::from([(Tool::Arrow, style)]),
            ..Default::default()
        }
        .migrated();
        assert_eq!((s.styles[&Tool::Arrow].color, s.styles[&Tool::Arrow].arrow), (blue, ArrowStyle::default()));
        assert!(s.presets.contains(&mine) && !s.presets.iter().any(|p| p.name == "Clásica"));
        assert_eq!(s.clone().migrated(), s);
        assert_eq!(s.accent, Some(BRAND));
        let chosen = Settings { version: 2, accent: Some(blue), ..Default::default() }.migrated();
        assert_eq!(chosen.accent, Some(blue));
    }
}
