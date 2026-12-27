use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use bknshot_application::{Notice, Notifier, PortError, PortResult};
use windows::Data::Xml::Dom::XmlDocument;
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW};
use windows::core::HSTRING;

use crate::desktop;

const APP_ID: &str = "bknshot";

/// Notificaciones nativas: respetan «No molestar» y el estilo del sistema.
#[derive(Default)]
pub struct WindowsNotifier {
    registered: OnceLock<()>,
}

impl Notifier for WindowsNotifier {
    fn notify(&self, notice: &Notice) -> PortResult<()> {
        // Sin este registro, Windows descarta los avisos de un programa sin instalador.
        self.registered.get_or_init(register);
        let show = || -> windows::core::Result<()> {
            let xml = XmlDocument::new()?;
            xml.LoadXml(&HSTRING::from(markup(notice)))?;
            let toast = ToastNotification::CreateToastNotification(&xml)?;
            // La misma etiqueta sustituye al aviso anterior en vez de acumularlos.
            toast.SetTag(&HSTRING::from("captura"))?;
            toast.SetExpiresOnReboot(true)?;
            ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))?.Show(&toast)
        };
        show().map_err(|e| PortError::Notification(e.message().to_string()))
    }
}

fn register() {
    let key = HSTRING::from(format!("Software\\Classes\\AppUserModelId\\{APP_ID}"));
    let set = |name: &str, value: &str| {
        let data: Vec<u16> = value.encode_utf16().chain([0]).collect();
        // SAFETY: `data` termina en nulo y su tamaño se indica en bytes.
        let _ = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &key,
                &HSTRING::from(name),
                REG_SZ.0,
                Some(data.as_ptr().cast()),
                (data.len() * 2) as u32,
            )
        };
    };
    set("DisplayName", "bknshot");
    if let Some(icon) = icon_file() {
        set("IconUri", &icon.to_string_lossy());
    }
}

fn icon_file() -> Option<PathBuf> {
    let dir = directories::ProjectDirs::from("", "", "bknshot")?.data_local_dir().to_owned();
    std::fs::create_dir_all(&dir).ok()?;
    let path = dir.join("icono.png");
    std::fs::write(&path, desktop::LOGO).ok()?;
    Some(path)
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// `file:///C:/…` con los caracteres especiales codificados.
fn file_uri(path: &Path) -> String {
    let mut out = String::from("file:///");
    for b in path.to_string_lossy().replace('\\', "/").bytes() {
        if b.is_ascii_alphanumeric() || b"/:-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn markup(n: &Notice) -> String {
    let (launch, image) = match &n.file {
        Some(f) => {
            let uri = escape(&file_uri(f));
            (
                format!(r#" activationType="protocol" launch="{uri}""#),
                format!(r#"<image src="{uri}"/>"#),
            )
        }
        None => Default::default(),
    };
    format!(
        r#"<toast{launch}><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text>{image}</binding></visual><audio silent="true"/></toast>"#,
        escape(&n.title),
        escape(&n.detail),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_is_valid_xml_with_hostile_text_and_paths() {
        let file = PathBuf::from(r"C:\Mis fotos & más\a<b>#1.png");
        let notice = Notice::info("Tom & \"Jerry\" <3", "ñandú").with_file(file);
        let text = markup(&notice);
        assert!(text.contains("file:///C:/Mis%20fotos%20%26%20m%C3%A1s/a%3Cb%3E%231.png"));
        XmlDocument::new().unwrap().LoadXml(&HSTRING::from(text)).unwrap();
    }
}
