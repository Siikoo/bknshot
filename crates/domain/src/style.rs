use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    pub const WHITE: Self = Self::rgb(255, 255, 255);
    pub const INK: Self = Self::rgb(28, 28, 30);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
    pub fn hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }
    pub fn from_hex(s: &str) -> Option<Self> {
        let s = s.trim().trim_start_matches('#');
        if s.len() != 6 || !s.is_ascii() {
            return None;
        }
        let v = u32::from_str_radix(s, 16).ok()?;
        Some(Self::rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
    }
    /// Blanco o tinta: el que mejor se lee encima de este color.
    pub fn contrast(self) -> Self {
        let luma = 0.299 * self.r as f32 + 0.587 * self.g as f32 + 0.114 * self.b as f32;
        if luma > 165.0 { Self::INK } else { Self::WHITE }
    }
}

/// Declara un enum sin datos con su lista completa y su nombre visible.
macro_rules! choices {
    ($(#[$m:meta])* $name:ident { $first:ident => $fl:literal $(, $v:ident => $l:literal)* $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        pub enum $name { #[default] $first $(, $v)* }
        impl $name {
            pub const ALL: &'static [$name] = &[$name::$first $(, $name::$v)*];
            pub fn label(self) -> &'static str {
                match self { $name::$first => $fl $(, $name::$v => $l)* }
            }
        }
    };
}

choices!(Tool {
    Select => "Seleccionar y mover",
    Pen => "Lápiz",
    Line => "Línea",
    Arrow => "Flecha",
    Rect => "Rectángulo",
    Ellipse => "Elipse",
    Marker => "Marcador",
    Text => "Texto",
    Step => "Pasos numerados",
    Icon => "Iconos",
    Blur => "Desenfocar",
    Pixelate => "Pixelar",
    Spotlight => "Foco",
});
choices!(LineStyle { Solid => "Continua", Dashed => "Discontinua", Dotted => "Punteada" });
choices!(ArrowBody {
    Uniform => "Uniforme",
    Tapered => "Afilada",
    Block => "Bloque",
    Sketch => "A mano",
});
choices!(ArrowTip {
    Round => "Redondeada",
    Open => "Abierta",
    Swept => "Estilizada",
    Triangle => "Triángulo",
    Circle => "Círculo",
    Diamond => "Rombo",
    Bar => "Tope",
    None => "Ninguna",
});
choices!(Fill { None => "Sin relleno", Tint => "Translúcido", Solid => "Sólido" });
choices!(FontChoice { Sans => "Moderna", Mono => "Código", Hand => "Manuscrita" });
choices!(StepShape { Circle => "Círculo", Square => "Cuadrado", Ring => "Anillo" });
choices!(IconFrame { None => "Suelto", Circle => "En círculo", Square => "En cuadrado" });
choices!(
    /// Iconos disponibles como pegatinas.
    Icon {
        Check => "Correcto", Cross => "Error", Warning => "Aviso", Info => "Información",
        Question => "Pregunta", Star => "Estrella", Heart => "Corazón", ThumbsUp => "Me gusta",
        ThumbsDown => "No me gusta", Fire => "Fuego", Lightning => "Rayo", Bug => "Error de código",
        Cursor => "Cursor", Hand => "Mano", Eye => "Ojo", Lock => "Candado", Key => "Llave",
        Pin => "Chincheta", Flag => "Bandera", Target => "Diana", Bulb => "Idea", Rocket => "Cohete",
        Trophy => "Trofeo", Crown => "Corona", Smile => "Contento", Sad => "Triste", Clock => "Reloj",
        Bell => "Campana", Chat => "Comentario", Search => "Lupa", Gear => "Ajustes", Code => "Código",
        User => "Persona", Trash => "Papelera", Link => "Enlace", Sparkle => "Destello",
    }
);

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArrowStyle {
    pub body: ArrowBody,
    pub head: ArrowTip,
    pub tail: ArrowTip,
    /// Multiplicador del tamaño de la punta.
    pub head_scale: f32,
    /// Curvatura inicial: fracción de la longitud, con signo.
    pub bend: f32,
}

impl Default for ArrowStyle {
    fn default() -> Self {
        Self {
            body: ArrowBody::Uniform,
            head: ArrowTip::Round,
            tail: ArrowTip::None,
            head_scale: 1.0,
            bend: 0.0,
        }
    }
}

/// Todo lo que el usuario puede personalizar de una anotación.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    pub color: Color,
    pub width: f32,
    pub opacity: f32,
    pub line: LineStyle,
    pub fill: Fill,
    pub shadow: bool,
    /// Contorno blanco para que se lea sobre cualquier fondo.
    pub outline: bool,
    pub corner: f32,
    pub arrow: ArrowStyle,
    pub font: FontChoice,
    pub font_size: f32,
    /// Fondo de color detrás del texto.
    pub text_background: bool,
    pub step: StepShape,
    pub icon: Icon,
    pub icon_frame: IconFrame,
    /// Tamaño de iconos y pasos.
    pub size: f32,
    /// Fuerza de desenfoque, pixelado o foco.
    pub intensity: f32,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            color: Color::rgb(255, 69, 58),
            width: 4.0,
            opacity: 1.0,
            line: LineStyle::Solid,
            fill: Fill::None,
            shadow: true,
            outline: false,
            corner: 8.0,
            arrow: ArrowStyle::default(),
            font: FontChoice::Sans,
            font_size: 26.0,
            text_background: false,
            step: StepShape::Circle,
            icon: Icon::Check,
            icon_frame: IconFrame::None,
            size: 44.0,
            intensity: 12.0,
        }
    }
}

impl Style {
    pub fn default_for(tool: Tool) -> Self {
        let base = Self::default();
        match tool {
            Tool::Marker => Self {
                color: Color::rgb(255, 221, 51),
                width: 22.0,
                opacity: 0.45,
                shadow: false,
                ..base
            },
            Tool::Arrow => Self { width: 6.0, ..base },
            Tool::Step => Self { size: 38.0, ..base },
            Tool::Icon => Self { color: Color::rgb(34, 178, 102), ..base },
            Tool::Pen => Self { shadow: false, ..base },
            _ => base,
        }
    }

    /// Ajuste rápido (rueda del ratón) sobre la medida principal de cada herramienta.
    pub fn nudge_size(&mut self, tool: Tool, steps: f32) {
        match tool {
            Tool::Text => self.font_size = (self.font_size + steps * 2.0).clamp(10.0, 160.0),
            Tool::Step | Tool::Icon => self.size = (self.size + steps * 3.0).clamp(16.0, 320.0),
            Tool::Blur | Tool::Pixelate | Tool::Spotlight => {
                self.intensity = (self.intensity + steps).clamp(4.0, 40.0)
            }
            _ => self.width = (self.width + steps).clamp(1.0, 60.0),
        }
    }
}

/// Estilo guardado con nombre para reutilizarlo.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    pub name: String,
    pub tool: Tool,
    pub style: Style,
}

choices!(BackdropFill {
    Sunset => "Atardecer", Ocean => "Océano", Forest => "Bosque", Grape => "Uva",
    Graphite => "Grafito", Paper => "Papel",
});

impl BackdropFill {
    /// Colores inicial y final del degradado.
    pub fn stops(self) -> (Color, Color) {
        let c = Color::rgb;
        match self {
            Self::Sunset => (c(255, 153, 102), c(226, 62, 110)),
            Self::Ocean => (c(86, 204, 242), c(37, 99, 205)),
            Self::Forest => (c(150, 214, 128), c(18, 122, 104)),
            Self::Grape => (c(205, 147, 245), c(94, 58, 190)),
            Self::Graphite => (c(78, 84, 96), c(27, 30, 37)),
            Self::Paper => (c(250, 249, 246), c(226, 224, 218)),
        }
    }
}

/// Marco decorativo alrededor de la captura exportada.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Backdrop {
    pub enabled: bool,
    pub fill: BackdropFill,
    pub padding: f32,
    pub corner: f32,
    pub shadow: bool,
}

impl Default for Backdrop {
    fn default() -> Self {
        Self { enabled: false, fill: BackdropFill::Sunset, padding: 56.0, corner: 14.0, shadow: true }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_roundtrip_and_rejects_garbage() {
        let c = Color::rgb(1, 171, 255);
        assert_eq!(Color::from_hex(&c.hex()), Some(c));
        for bad in ["", "#12", "zzzzzz", "ñññ"] {
            assert_eq!(Color::from_hex(bad), None);
        }
    }

    #[test]
    fn contrast_is_readable() {
        assert_eq!(Color::rgb(255, 221, 51).contrast(), Color::INK);
        assert_eq!(Color::rgb(200, 30, 40).contrast(), Color::WHITE);
    }
}
