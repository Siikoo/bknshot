//! Integración con el escritorio: bandeja, instancia única, inicio de sesión y Explorador.

use std::cell::{Cell, RefCell};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use bknshot_application::Command;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon as TrayImage, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAK, DWMWA_TRANSITIONS_FORCEDISABLED, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::System::Threading::{
    CreateEventW, GetCurrentThreadId, INFINITE, SetEvent, WaitForSingleObject,
};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_MOUSE, SendInput};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::{
    CWPSTRUCT, CallNextHookEx, MB_ICONERROR, MessageBoxW, SetWindowsHookExW, WH_CALLWNDPROC, WM_SHOWWINDOW,
    AllowSetForegroundWindow, DispatchMessageW, GetCursorPos, GetForegroundWindow, GetMessageW, MSG, PostThreadMessageW,
    TranslateMessage, WM_APP, EnumThreadWindows, GWL_EXSTYLE, GetWindowLongPtrW, GetWindowRect, GetWindowTextW, HTCLIENT, HWND_TOPMOST, SC_CLOSE,
    SW_SHOWNORMAL, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetForegroundWindow, SetWindowDisplayAffinity, SetWindowLongPtrW, SetWindowPos,
    WDA_EXCLUDEFROMCAPTURE, WINDOWPOS, WM_NCCALCSIZE, WM_NCHITTEST, WM_SYSCOMMAND, WM_WINDOWPOSCHANGING,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};
use windows::core::{BOOL, HSTRING, PCWSTR};

/// Logotipo cuadrado con fondo transparente. Lo genera `cargo run --example icon`.
pub const LOGO: &[u8] = include_bytes!("../assets/logo.png");

/// Logotipo a `size` píxeles por lado, en RGBA con alfa sin premultiplicar.
pub fn app_icon(size: u32) -> Vec<u8> {
    use ::image::imageops::{FilterType, resize};
    let logo = ::image::load_from_memory(LOGO).expect("el logotipo va incluido").into_rgba8();
    resize(&logo, size, size, FilterType::Lanczos3).into_raw()
}

/// El icono incrustado en el ejecutable: evita cargar el motor de dibujo solo para la bandeja.
fn tray_image() -> Option<TrayImage> {
    TrayImage::from_resource(1, Some((32, 32))).ok().or_else(|| {
        TrayImage::from_rgba(app_icon(32), 32, 32).ok()
    })
}

/// Mantiene vivo el icono de la bandeja; al soltarlo, desaparece.
pub struct Tray(#[allow(dead_code)] TrayIcon);

impl Tray {
    pub fn new(on_command: impl Fn(Command) + Clone + Send + Sync + 'static) -> Option<Self> {
        let entries: &[(&str, Command)] = &[
            ("Capturar zona", Command::CaptureRegion),
            ("Guardar pantalla completa", Command::CaptureFullScreen),
            ("Repetir última zona", Command::CaptureLastRegion),
        ];
        let delays = [("3 segundos", 3u8), ("5 segundos", 5), ("10 segundos", 10)];
        let more: &[(&str, Command)] = &[
            ("Editar una imagen…", Command::OpenImage),
            ("Editar imagen del portapapeles", Command::PasteImage),
            ("Abrir carpeta de capturas", Command::OpenFolder),
        ];
        let last: &[(&str, Command)] =
            &[("Ajustes", Command::OpenSettings), ("Salir", Command::Quit)];

        let mut commands = Vec::new();
        let mut item = |label: &str, c: Command| {
            let i = MenuItem::new(label, true, None);
            commands.push((i.id().clone(), c));
            i
        };
        let menu = Menu::new();
        for (l, c) in entries {
            menu.append(&item(l, *c)).ok()?;
        }
        let sub = Submenu::new("Capturar con retraso", true);
        for (l, s) in delays {
            sub.append(&item(l, Command::CaptureDelayed(s))).ok()?;
        }
        menu.append(&sub).ok()?;
        menu.append(&PredefinedMenuItem::separator()).ok()?;
        for (l, c) in more {
            menu.append(&item(l, *c)).ok()?;
        }
        menu.append(&PredefinedMenuItem::separator()).ok()?;
        for (l, c) in last {
            menu.append(&item(l, *c)).ok()?;
        }

        let click = on_command.clone();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            if let Some((_, c)) = commands.iter().find(|(id, _)| *id == e.id) {
                on_command(*c);
            }
        })));
        TrayIconEvent::set_event_handler(Some(move |e| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left, button_state: MouseButtonState::Up, ..
            } = e
            {
                click(Command::CaptureRegion);
            }
        }));
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip("bknshot · clic para capturar")
            .with_icon(tray_image()?)
            .build()
            .ok()?;
        Some(Self(tray))
    }
}

/// Garantiza un solo proceso. Un segundo arranque pide una captura al primero.
pub struct SingleInstance(HANDLE);

// SAFETY: un HANDLE de evento puede usarse desde cualquier hilo.
unsafe impl Send for SingleInstance {}

impl SingleInstance {
    /// `None` si ya había una instancia: queda avisada y este proceso debe terminar.
    pub fn acquire() -> Option<Self> {
        // Permite probar una compilación nueva sin cerrar la que está en uso.
        let suffix = std::env::var("BKNSHOT_INSTANCE").unwrap_or_default();
        let name = HSTRING::from(format!("Local\\bknshot-capture{suffix}"));
        // SAFETY: `name` vive durante la llamada; GetLastError se lee justo después.
        unsafe {
            let event = CreateEventW(None, false, false, &name).ok()?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = SetEvent(event);
                return None;
            }
            Some(Self(event))
        }
    }

    /// Avisa cada vez que otro arranque pide una captura.
    pub fn listen(self, on_request: impl Fn() + Send + 'static) {
        std::thread::spawn(move || {
            let this = self;
            // SAFETY: el evento vive lo mismo que este hilo, que posee `this`.
            while unsafe { WaitForSingleObject(this.0, INFINITE) }.0 == 0 {
                on_request();
            }
        });
    }
}

/// Busca por título entre las ventanas de este hilo: nunca toca las de otros programas.
fn own_window(title: &str) -> Option<HWND> {
    struct Search<'a>(&'a str, Option<HWND>);
    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> BOOL {
        // SAFETY: `data` apunta al Search de abajo, vivo durante la enumeración síncrona.
        let search = unsafe { &mut *(data.0 as *mut Search) };
        if window_title(hwnd) == search.0 {
            search.1 = Some(hwnd);
            return false.into();
        }
        true.into()
    }
    let mut search = Search(title, None);
    // SAFETY: ver `visit`. Devuelve FALSE al parar antes de tiempo, que aquí es el éxito.
    let _ = unsafe {
        EnumThreadWindows(GetCurrentThreadId(), Some(visit), LPARAM(&raw mut search as isize))
    };
    search.1
}

thread_local! {
    static UNCOVERED: RefCell<String> = RefCell::default();
    static RESERVED: RefCell<String> = RefCell::default();
}

/// Tapa las ventanas de este hilo justo antes de que se vean por primera vez. winit las enseña
/// sin colocar ni pintar: durante un instante aparecía un recuadro blanco. Quien las cree debe
/// destaparlas con [`cloak`]. `except` es el título de la única que no se tapa.
pub fn cloak_new_windows(except: &str) {
    unsafe extern "system" fn before_message(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
        if code >= 0 {
            // SAFETY: con código no negativo, `l` apunta a un CWPSTRUCT válido.
            let m = unsafe { &*(l.0 as *const CWPSTRUCT) };
            if m.message == WM_SHOWWINDOW && m.wParam.0 != 0 {
                let title = window_title(m.hwnd);
                if !title.is_empty() && UNCOVERED.with_borrow(|t| *t != title) {
                    set_cloak(m.hwnd, true);
                    if RESERVED.with_borrow(|t| *t == title) {
                        pin(m.hwnd);
                    }
                }
            }
        }
        // SAFETY: se pasa el mensaje al siguiente gancho tal como llegó.
        unsafe { CallNextHookEx(None, code, w, l) }
    }
    UNCOVERED.set(except.to_owned());
    // SAFETY: el gancho se limita a este hilo y dura lo mismo que él.
    let _ = unsafe {
        SetWindowsHookExW(WH_CALLWNDPROC, Some(before_message), None, GetCurrentThreadId())
    };
}

fn window_title(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    // SAFETY: el búfer es válido y la función respeta su longitud.
    let len = unsafe { GetWindowTextW(hwnd, &mut buf) }.max(0) as usize;
    String::from_utf16_lossy(&buf[..len])
}

/// Oculta o muestra una ventana propia sin que deje de dibujarse: al mostrarla ya está pintada.
pub fn cloak(title: &str, hidden: bool) -> bool {
    own_window(title).is_some_and(|hwnd| set_cloak(hwnd, hidden))
}

fn set_cloak(hwnd: HWND, hidden: bool) -> bool {
    let hidden = BOOL::from(hidden);
    // SAFETY: `hwnd` es una ventana propia y viva; el valor se copia durante la llamada.
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_CLOAK,
            (&raw const hidden).cast(),
            size_of::<BOOL>() as u32,
        )
    }
    .is_ok()
}

/// Saca la ventana auxiliar de Alt+Tab y evita que robe el foco.
pub fn hide_from_switcher(title: &str) -> bool {
    let Some(hwnd) = own_window(title) else { return false };
    // SAFETY: `hwnd` es una ventana propia y viva.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let extra = (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) as isize;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | extra);
    }
    true
}

pub fn exclude_from_capture(title: &str) {
    if let Some(hwnd) = own_window(title) {
        // SAFETY: `hwnd` es una ventana propia y viva.
        let _ = unsafe { SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE) };
    }
}

thread_local! {
    /// Sitio exacto de la capa de captura. Solo hay una a la vez.
    static PINNED: Cell<RECT> = Cell::default();
}

/// Convierte la capa de captura en una superficie inmóvil. winit deja una barra de título
/// invisible de un píxel en el borde superior aunque se pidan ventanas sin bordes: al
/// arrastrar desde una esquina, Windows movía la ventana en vez de empezar la selección.
unsafe extern "system" fn pinned_surface(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    match msg {
        // Cada píxel es contenido: ni barra de título ni bordes de los que tirar.
        WM_NCHITTEST => return LRESULT(HTCLIENT as isize),
        // Sin marco: el contenido ocupa la ventana entera, sin desplazarse un píxel.
        WM_NCCALCSIZE if w.0 != 0 => return LRESULT(0),
        // Ni mover, ni minimizar, ni menú de sistema. Solo se admite cerrar.
        WM_SYSCOMMAND if (w.0 as u32 & 0xFFF0) != SC_CLOSE => return LRESULT(0),
        // Atajos como Win+flecha y los cambios de escala tampoco la sacan de su sitio.
        WM_WINDOWPOSCHANGING => {
            let to = PINNED.get();
            // SAFETY: con este mensaje, `l` apunta a un WINDOWPOS válido y modificable.
            let pos = unsafe { &mut *(l.0 as *mut WINDOWPOS) };
            if !pos.flags.contains(SWP_NOMOVE) {
                (pos.x, pos.y) = (to.left, to.top);
            }
            if !pos.flags.contains(SWP_NOSIZE) {
                (pos.cx, pos.cy) = (to.right - to.left, to.bottom - to.top);
            }
        }
        _ => {}
    }
    // SAFETY: se reenvía el mensaje tal como llegó.
    unsafe { DefSubclassProc(hwnd, msg, w, l) }
}

/// Reserva el sitio de la capa de captura, en píxeles físicos exactos: las coordenadas lógicas no
/// bastan cuando cada monitor tiene su propia escala. La ventana con ese título lo ocupará antes
/// de verse por primera vez, porque cambiar su tamaño después cuesta casi 200 ms.
pub fn reserve(title: &str, origin: (i32, i32), size: (u32, u32)) {
    RESERVED.set(title.to_owned());
    PINNED.set(RECT {
        left: origin.0,
        top: origin.1,
        right: origin.0 + size.0 as i32,
        bottom: origin.1 + size.1 as i32,
    });
}

/// Fija la ventana en el sitio reservado. No hace nada si ya está en él.
fn pin(hwnd: HWND) {
    let (to, mut now) = (PINNED.get(), RECT::default());
    let off = BOOL::from(true);
    // SAFETY: `hwnd` es una ventana propia y viva; los punteros solo se leen o escriben durante
    // cada llamada. Repetir la subclase con el mismo identificador no la duplica.
    unsafe {
        let _ = SetWindowSubclass(hwnd, Some(pinned_surface), 1, 0);
        let _ = GetWindowRect(hwnd, &mut now);
        if now == to {
            return;
        }
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_TRANSITIONS_FORCEDISABLED,
            (&raw const off).cast(),
            size_of::<BOOL>() as u32,
        );
        let (w, h) = (to.right - to.left, to.bottom - to.top);
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), to.left, to.top, w, h, SWP_FRAMECHANGED);
    }
}

/// Mantiene la capa de captura en su sitio y, si se pide, le da el teclado.
pub fn hold(title: &str, activate: bool) -> bool {
    let Some(hwnd) = own_window(title) else { return false };
    pin(hwnd);
    // SAFETY: `hwnd` es una ventana propia y viva.
    unsafe {
        if activate && GetForegroundWindow() != hwnd {
            // Windows solo cede el primer plano a quien recibió la última entrada. Un
            // movimiento de ratón nulo lo cumple aunque el usuario haya tocado otra cosa
            // mientras se abría; sin él, Esc y los atajos irían a la ventana de detrás.
            let nothing = INPUT { r#type: INPUT_MOUSE, ..Default::default() };
            SendInput(&[nothing], size_of::<INPUT>() as i32);
            let _ = SetForegroundWindow(hwnd);
        }
    }
    true
}

/// Centra una ventana propia en el monitor donde está el cursor.
pub fn center(title: &str) {
    let Some(hwnd) = own_window(title) else { return };
    let (mut cursor, mut now) = (POINT::default(), RECT::default());
    let mut info =
        MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: `hwnd` es una ventana propia y viva; los punteros valen durante cada llamada.
    let area = unsafe {
        let _ = GetCursorPos(&mut cursor);
        let monitor = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
        // Se mueve primero al monitor: si su escala es otra, cambia también el tamaño.
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return;
        }
        let area = info.rcWork;
        move_to(title, area.left, area.top);
        let _ = GetWindowRect(hwnd, &mut now);
        area
    };
    let x = area.left + (area.right - area.left - (now.right - now.left)) / 2;
    let y = area.top + (area.bottom - area.top - (now.bottom - now.top)) / 2;
    move_to(title, x.max(area.left), y.max(area.top));
}

/// Coloca una ventana propia en una posición física, sin cambiar su tamaño.
fn move_to(title: &str, x: i32, y: i32) -> bool {
    let Some(hwnd) = own_window(title) else { return false };
    // SAFETY: `hwnd` es una ventana propia y viva.
    let _ = unsafe { SetWindowPos(hwnd, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
    true
}

pub(crate) fn shell_open(verb: &str, path: &Path) -> bool {
    let file: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: ambas cadenas terminan en nulo y viven durante la llamada.
    let code = unsafe {
        ShellExecuteW(
            None,
            &HSTRING::from(verb),
            PCWSTR(file.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    code.0 as isize > 32
}

pub fn open_folder(dir: &Path) {
    let _ = std::fs::create_dir_all(dir);
    let _ = std::process::Command::new("explorer.exe").arg(dir).spawn();
}

/// Trabaja en píxeles físicos. Debe llamarse antes de capturar o de crear ventanas.
pub fn use_physical_pixels() {
    // SAFETY: sin requisitos previos; si ya estaba configurado, falla sin efecto.
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

/// Permite a otro proceso nuestro ponerse en primer plano: el atajo lo recibe el residente,
/// pero la ventana la abre el de la interfaz.
pub fn allow_foreground(pid: u32) {
    // SAFETY: solo recibe un identificador; si ya no existe, falla sin efecto.
    let _ = unsafe { AllowSetForegroundWindow(pid) };
}

/// Último recurso cuando no hay forma de abrir la interfaz.
pub fn alert(text: &str) {
    // SAFETY: ambas cadenas viven durante la llamada.
    unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from("bknshot"), MB_ICONERROR) };
}

/// Despierta el bucle de mensajes de un hilo desde cualquier otro.
#[derive(Clone, Copy)]
pub struct Waker(u32);

impl Waker {
    pub fn current_thread() -> Self {
        // SAFETY: sin requisitos previos.
        Self(unsafe { GetCurrentThreadId() })
    }
    pub fn wake(self) {
        // SAFETY: el mensaje no lleva punteros.
        let _ = unsafe { PostThreadMessageW(self.0, WM_APP, WPARAM(0), LPARAM(0)) };
    }
}

/// Bucle de mensajes sin ventanas propias. Llama a `step` tras cada mensaje, hasta que
/// devuelva `false`. Entre mensajes no consume nada.
pub fn message_loop(mut step: impl FnMut() -> bool) {
    let mut msg = MSG::default();
    // SAFETY: `msg` es válido durante cada llamada.
    while step() && unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// Abre el Explorador con el archivo seleccionado.
pub fn reveal(file: &Path) {
    use std::os::windows::process::CommandExt;
    // Explorer interpreta su propia línea de comandos: la ruta va entre comillas a mano.
    let _ = std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{}\"", file.display()))
        .spawn();
}

pub fn set_launch_at_login(enabled: bool) -> Result<(), String> {
    let auto = auto_launch()?;
    if enabled { auto.enable() } else { auto.disable() }.map_err(|e| e.to_string())
}

/// Estado real en Windows: también lo cambian el instalador y el Administrador de tareas.
pub fn launches_at_login() -> Option<bool> {
    auto_launch().ok()?.is_enabled().ok()
}

fn auto_launch() -> Result<auto_launch::AutoLaunch, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    auto_launch::AutoLaunchBuilder::new()
        .set_app_name("bknshot")
        .set_app_path(&exe.to_string_lossy())
        .set_windows_enable_mode(auto_launch::WindowsEnableMode::CurrentUser)
        .set_args(&["--background"])
        .build()
        .map_err(|e| e.to_string())
}
