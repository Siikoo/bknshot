use std::fmt;
use std::str::FromStr;

/// Lo que el usuario puede pedir desde fuera del editor (atajo, bandeja u otra instancia).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    CaptureRegion,
    CaptureFullScreen,
    CaptureLastRegion,
    CaptureDelayed(u8),
    OpenImage,
    PasteImage,
    OpenFolder,
    OpenSettings,
    Quit,
}

/// Mensaje de una línea del proceso residente al de la interfaz.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToUi {
    Run(Command),
    /// Saludo inicial, con los atajos que no se pudieron registrar.
    Greet(Vec<String>),
    RejectedHotkeys(Vec<String>),
}

/// Mensaje de una línea del proceso de la interfaz al residente.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FromUi {
    /// Ya se ha dibujado algo: el motor gráfico funciona en este equipo.
    Ready,
    /// No queda nada abierto: se puede cerrar para liberar la memoria.
    Idle,
    HotkeysChanged,
}

impl fmt::Display for ToUi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let list = |f: &mut fmt::Formatter<'_>, name: &str, keys: &[String]| {
            write!(f, "{name}")?;
            keys.iter().try_for_each(|k| write!(f, " {k}"))
        };
        match self {
            Self::Greet(keys) => list(f, "greet", keys),
            Self::RejectedHotkeys(keys) => list(f, "rejected", keys),
            Self::Run(c) => match c {
                Command::CaptureRegion => write!(f, "region"),
                Command::CaptureFullScreen => write!(f, "full"),
                Command::CaptureLastRegion => write!(f, "last"),
                Command::CaptureDelayed(s) => write!(f, "delayed {s}"),
                Command::OpenImage => write!(f, "open"),
                Command::PasteImage => write!(f, "paste"),
                Command::OpenFolder => write!(f, "folder"),
                Command::OpenSettings => write!(f, "settings"),
                Command::Quit => write!(f, "quit"),
            },
        }
    }
}

impl FromStr for ToUi {
    type Err = ();

    fn from_str(line: &str) -> Result<Self, ()> {
        let mut words = line.split_whitespace();
        let name = words.next().ok_or(())?;
        let rest: Vec<String> = words.map(str::to_owned).collect();
        Ok(Self::Run(match name {
            "greet" => return Ok(Self::Greet(rest)),
            "rejected" => return Ok(Self::RejectedHotkeys(rest)),
            "region" => Command::CaptureRegion,
            "full" => Command::CaptureFullScreen,
            "last" => Command::CaptureLastRegion,
            "delayed" => {
                Command::CaptureDelayed(rest.first().and_then(|s| s.parse().ok()).ok_or(())?)
            }
            "open" => Command::OpenImage,
            "paste" => Command::PasteImage,
            "folder" => Command::OpenFolder,
            "settings" => Command::OpenSettings,
            "quit" => Command::Quit,
            _ => return Err(()),
        }))
    }
}

impl fmt::Display for FromUi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Ready => "ready",
            Self::Idle => "idle",
            Self::HotkeysChanged => "hotkeys",
        })
    }
}

impl FromStr for FromUi {
    type Err = ();

    fn from_str(line: &str) -> Result<Self, ()> {
        match line.trim() {
            "ready" => Ok(Self::Ready),
            "idle" => Ok(Self::Idle),
            "hotkeys" => Ok(Self::HotkeysChanged),
            _ => Err(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_survive_the_trip_between_processes() {
        use Command::*;
        let commands = [
            CaptureRegion, CaptureFullScreen, CaptureLastRegion, CaptureDelayed(5), OpenImage,
            PasteImage, OpenFolder, OpenSettings, Quit,
        ];
        let keys = vec!["PrintScreen".to_owned(), "control+PrintScreen".to_owned()];
        let mut all: Vec<ToUi> = commands.into_iter().map(ToUi::Run).collect();
        all.extend([ToUi::Greet(vec![]), ToUi::Greet(keys.clone()), ToUi::RejectedHotkeys(keys)]);
        for m in all {
            assert_eq!(m.to_string().parse(), Ok(m));
        }
        for m in [FromUi::Ready, FromUi::Idle, FromUi::HotkeysChanged] {
            assert_eq!(m.to_string().parse(), Ok(m));
        }
        assert!("delayed".parse::<ToUi>().is_err() && "".parse::<ToUi>().is_err());
    }
}
