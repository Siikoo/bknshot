//! Averigua quién más usa `Impr Pant` en este equipo. Solo cambia Windows si la persona lo pide.

use bknshot_application::keyboard::{KeyConflict, key_conflicts};
use bknshot_application::Settings;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, REG_DWORD, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW,
    RegSetKeyValueW,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{PCWSTR, w};

/// Desde esta compilación de Windows 11, `Impr Pant` abre Recortes si nadie ha elegido lo contrario.
const SNIPPING_BY_DEFAULT: u32 = 22621;

pub fn detect(s: &Settings) -> Vec<KeyConflict> {
    key_conflicts(s, snipping_enabled(snipping_choice(), windows_build()), running("lightshot.exe"))
}

/// Otros programas de captura abiertos, para nombrarlos cuando un atajo está ocupado.
pub fn other_capture_apps() -> Vec<&'static str> {
    [("sharex.exe", "ShareX"), ("greenshot.exe", "Greenshot"), ("flameshot.exe", "Flameshot")]
        .into_iter()
        .filter_map(|(file, name)| running(file).then_some(name))
        .collect()
}

/// Abre la lista de Windows desde la que se desinstala un programa.
pub fn open_installed_apps() {
    // SAFETY: cadenas constantes terminadas en cero.
    unsafe {
        ShellExecuteW(None, w!("open"), w!("ms-settings:appsfeatures"), None, None, SW_SHOWNORMAL)
    };
}

/// Quita a Recortes la tecla `Impr Pant`. Es el mismo valor que cambia el interruptor de Windows.
pub fn claim_print_screen() -> windows::core::Result<()> {
    let off = 0u32;
    // SAFETY: el origen mide los bytes que se indican.
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            w!("Control Panel\\Keyboard"),
            w!("PrintScreenKeyForSnippingEnabled"),
            REG_DWORD.0,
            Some((&raw const off).cast()),
            size_of::<u32>() as u32,
        )
    }
    .ok()
}

fn snipping_enabled(choice: Option<u32>, build: u32) -> bool {
    choice.map_or(build >= SNIPPING_BY_DEFAULT, |v| v != 0)
}

fn snipping_choice() -> Option<u32> {
    let mut value = 0u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: el destino mide exactamente `size` bytes.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Control Panel\\Keyboard"),
            w!("PrintScreenKeyForSnippingEnabled"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&mut size),
        )
    }
    .ok()
    .ok()?;
    Some(value)
}

fn windows_build() -> u32 {
    let mut text = [0u16; 16];
    let mut size = size_of_val(&text) as u32;
    // SAFETY: el destino mide exactamente `size` bytes.
    let read = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
            PCWSTR(w!("CurrentBuildNumber").as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(text.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if read.is_err() {
        return 0;
    }
    String::from_utf16_lossy(&text).trim_end_matches('\0').parse().unwrap_or(0)
}

/// Si hay un proceso con ese nombre de archivo (en minúsculas).
fn running(name: &str) -> bool {
    // SAFETY: la instantánea se cierra al terminar y `entry` declara su propio tamaño.
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return false };
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut found = false;
        let mut next = Process32FirstW(snapshot, &mut entry);
        while next.is_ok() && !found {
            let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
            found = String::from_utf16_lossy(&entry.szExeFile[..len]).to_lowercase() == name;
            next = Process32NextW(snapshot, &mut entry);
        }
        let _ = CloseHandle(snapshot);
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unset_choice_follows_the_windows_version() {
        assert!(snipping_enabled(None, 26100));
        assert!(!snipping_enabled(None, 19045));
        assert!(!snipping_enabled(Some(0), 26100));
        assert!(snipping_enabled(Some(1), 19045));
    }

    #[test]
    fn reads_this_machine() {
        assert!(windows_build() > 10000);
        let own = std::env::current_exe().unwrap().file_name().unwrap().to_string_lossy().to_lowercase();
        assert!(running(&own));
    }
}
