use std::fs;
use std::path::PathBuf;

use bknshot_application::{PortError, PortResult, Settings, SettingsStore};

pub struct JsonSettingsStore {
    path: PathBuf,
}

impl JsonSettingsStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
    /// `%APPDATA%\bknshot\config\settings.json`
    pub fn default_location() -> Self {
        let dir = directories::ProjectDirs::from("", "", "bknshot")
            .map(|d| d.config_dir().to_owned())
            .unwrap_or_default();
        // Una instancia de prueba no debe tocar los ajustes de la que se usa a diario.
        let suffix = std::env::var("BKNSHOT_INSTANCE").unwrap_or_default();
        Self::new(dir.join(format!("settings{suffix}.json")))
    }
}

impl SettingsStore for JsonSettingsStore {
    fn load(&self) -> Settings {
        let Ok(text) = fs::read_to_string(&self.path) else { return Settings::default() };
        serde_json::from_str(&text).map(Settings::migrated).unwrap_or_else(|_| {
            // No se pierde un archivo editado a mano con un error: queda una copia.
            let _ = fs::copy(&self.path, self.path.with_extension("json.bak"));
            Settings::default()
        })
    }

    fn save(&self, settings: &Settings) -> PortResult<()> {
        let err = |e: std::io::Error| PortError::Storage(e.to_string());
        let text = serde_json::to_string_pretty(settings)
            .map_err(|e| PortError::Storage(e.to_string()))?;
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir).map_err(err)?;
        }
        let tmp = self.path.with_extension("json.tmp");
        fs::write(&tmp, text).map_err(err)?;
        fs::rename(&tmp, &self.path).map_err(err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bknshot_domain::{Style, Tool};

    #[test]
    fn roundtrip_and_recovers_from_corruption() {
        let dir = std::env::temp_dir().join(format!("bknshot-settings-{}", std::process::id()));
        let store = JsonSettingsStore::new(dir.join("settings.json"));
        let mut s = Settings::default();
        s.styles.insert(Tool::Arrow, Style { width: 17.0, ..Style::default() });
        store.save(&s).unwrap();
        assert_eq!(store.load(), s);
        // Los campos que falten toman su valor por defecto.
        fs::write(dir.join("settings.json"), r#"{"jpeg_quality": 50}"#).unwrap();
        assert_eq!(store.load(), Settings { jpeg_quality: 50, ..Default::default() });
        fs::write(dir.join("settings.json"), "{roto").unwrap();
        assert_eq!(store.load(), Settings::default());
        assert!(dir.join("settings.json.bak").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
