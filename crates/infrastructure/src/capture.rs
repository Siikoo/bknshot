use bknshot_application::{CapturedScreen, PortError, PortResult, ScreenCapturer, ScreenLayout};
use bknshot_domain::{RasterImage, Rect};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GetCursorPos, GetWindowLongPtrW, IsIconic, IsWindowVisible,
    WS_EX_TRANSPARENT,
};
use windows::core::BOOL;

const MIN_WINDOW: i32 = 40;

pub struct SystemCapturer;

/// Foto de un monitor con su posición en el escritorio virtual.
struct Shot {
    x: i32,
    y: i32,
    image: RasterImage,
}

fn shoot(monitor: &xcap::Monitor) -> Result<Shot, xcap::XCapError> {
    let (x, y) = (monitor.x()?, monitor.y()?);
    let shot = monitor.capture_image()?;
    let (w, h) = (shot.width(), shot.height());
    let mut pixels = shot.into_raw();
    pixels.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
    Ok(Shot { x, y, image: RasterImage::new(w, h, pixels) })
}

/// Une las fotos en un solo lienzo. Los huecos entre monitores desiguales quedan en negro.
fn stitch(mut shots: Vec<Shot>, windows: &[RECT]) -> Option<CapturedScreen> {
    let origin = (shots.iter().map(|s| s.x).min()?, shots.iter().map(|s| s.y).min()?);
    let monitors: Vec<Rect> = shots
        .iter()
        .map(|s| {
            let (w, h) = (s.image.width as f32, s.image.height as f32);
            Rect::from_xywh((s.x - origin.0) as f32, (s.y - origin.1) as f32, w, h)
        })
        .collect();
    let image = if shots.len() == 1 {
        shots.remove(0).image
    } else {
        let w = monitors.iter().map(|m| m.max.x as usize).max()?;
        let h = monitors.iter().map(|m| m.max.y as usize).max()?;
        let mut pixels = [0, 0, 0, 255].repeat(w * h);
        for (shot, m) in shots.iter().zip(&monitors) {
            let row = shot.image.width as usize * 4;
            for (n, line) in shot.image.pixels.chunks_exact(row).enumerate() {
                let at = ((m.min.y as usize + n) * w + m.min.x as usize) * 4;
                pixels[at..at + row].copy_from_slice(line);
            }
        }
        RasterImage::new(w as u32, h as u32, pixels)
    };
    let bounds = image.bounds();
    let windows = windows
        .iter()
        .filter_map(|r| {
            Rect::from_xywh(
                (r.left - origin.0) as f32,
                (r.top - origin.1) as f32,
                (r.right - r.left) as f32,
                (r.bottom - r.top) as f32,
            )
            .intersect(&bounds)
        })
        .collect();
    Some(CapturedScreen { image, origin, layout: ScreenLayout { monitors, windows } })
}

fn err(e: impl std::fmt::Display) -> PortError {
    PortError::Capture(e.to_string())
}

impl ScreenCapturer for SystemCapturer {
    fn capture_desktop(&self) -> PortResult<CapturedScreen> {
        // Las ventanas se listan antes de la foto: es rápido y corresponde a lo que se ve.
        let windows = visible_windows();
        let count = xcap::Monitor::all().map_err(err)?.len();
        // Un hilo por monitor: la espera es la del más lento, no la suma de todos.
        let shots: Vec<_> = std::thread::scope(|scope| {
            let jobs: Vec<_> = (0..count)
                .map(|n| scope.spawn(move || xcap::Monitor::all()?.get(n).map(shoot).transpose()))
                .collect();
            jobs.into_iter().filter_map(|j| j.join().ok()?.transpose()).collect()
        });
        // Si falla un monitor (recién desconectado, por ejemplo), se sigue con los demás.
        let mut problem = None;
        let shots = shots.into_iter().filter_map(|s| s.map_err(|e| problem = Some(e)).ok()).collect();
        stitch(shots, &windows).ok_or_else(|| match problem {
            Some(e) => err(e),
            None => err("no hay monitores"),
        })
    }

    fn capture_active_monitor(&self) -> PortResult<CapturedScreen> {
        let mut cursor = POINT::default();
        // SAFETY: `cursor` es un POINT válido durante la llamada. Si falla, queda en (0, 0).
        let _ = unsafe { GetCursorPos(&mut cursor) };
        let monitor = xcap::Monitor::from_point(cursor.x, cursor.y).map_err(err)?;
        let shot = shoot(&monitor).map_err(err)?;
        stitch(vec![shot], &visible_windows()).ok_or_else(|| err("monitor vacío"))
    }
}

/// Ventanas visibles de delante hacia atrás, sin sombras ni ventanas ocultas por el sistema.
fn visible_windows() -> Vec<RECT> {
    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> BOOL {
        // SAFETY: `data` es el puntero al Vec de abajo, vivo durante toda la enumeración.
        let out = unsafe { &mut *(data.0 as *mut Vec<RECT>) };
        // SAFETY: `hwnd` lo entrega el sistema y los búferes tienen el tamaño declarado.
        unsafe {
            let click_through = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT.0 != 0;
            if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() || click_through {
                return true.into();
            }
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED,
                (&raw mut cloaked).cast(),
                size_of::<u32>() as u32,
            );
            let mut r = RECT::default();
            let bounds = DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                (&raw mut r).cast(),
                size_of::<RECT>() as u32,
            );
            let big = r.right - r.left >= MIN_WINDOW && r.bottom - r.top >= MIN_WINDOW;
            if cloaked == 0 && bounds.is_ok() && big {
                out.push(r);
            }
        }
        true.into()
    }
    let mut out: Vec<RECT> = Vec::new();
    // SAFETY: la enumeración es síncrona y `out` sobrevive a la llamada.
    let _ = unsafe { EnumWindows(Some(visit), LPARAM(&raw mut out as isize)) };
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stitches_monitors_with_negative_positions_and_gaps() {
        let shot = |x, y, w: u32, h: u32, v: u8| Shot {
            x,
            y,
            image: RasterImage::new(w, h, [v, v, v, 255].repeat((w * h) as usize)),
        };
        let window = RECT { left: -3, top: 0, right: 2, bottom: 2 };
        let shots = vec![shot(0, 0, 4, 3, 10), shot(-3, 0, 3, 3, 20), shot(4, 1, 2, 1, 30)];
        let c = stitch(shots, &[window]).unwrap();
        assert_eq!((c.origin, c.image.width, c.image.height), ((-3, 0), 9, 3));
        let v = |x, y| c.image.pixel(x, y).unwrap()[0];
        assert_eq!((v(2, 2), v(3, 0), v(7, 1), v(7, 0)), (20, 10, 30, 0));
        assert_eq!(c.layout.monitors[0], Rect::from_xywh(3.0, 0.0, 4.0, 3.0));
        assert_eq!(c.layout.windows, [Rect::from_xywh(0.0, 0.0, 5.0, 2.0)]);
    }

    /// De uno a seis monitores, en fila, en columna y girados: cada uno en su sitio exacto.
    #[test]
    fn any_number_and_arrangement_of_monitors() {
        for count in 1..=6i32 {
            for vertical in [false, true] {
                let (mut x, mut y) = (-40, 25);
                let mut shots = Vec::new();
                for n in 0..count {
                    let (w, h) = if n % 2 == 0 { (16, 9) } else { (9, 16) };
                    let v = 40 * n as u8 + 10;
                    let image = RasterImage::new(w, h, [v, v, v, 255].repeat((w * h) as usize));
                    shots.push(Shot { x, y, image });
                    if vertical { y += h as i32 } else { x += w as i32 }
                }
                shots.rotate_left(count as usize / 2);
                let c = stitch(shots, &[]).unwrap();
                assert_eq!((c.origin, c.layout.monitors.len()), ((-40, 25), count as usize));
                for m in &c.layout.monitors {
                    let at = |x: f32, y: f32| c.image.pixel(x as i32, y as i32).unwrap()[0];
                    assert!(at(m.min.x, m.min.y) >= 10);
                    assert_eq!(at(m.min.x, m.min.y), at(m.max.x - 1.0, m.max.y - 1.0));
                }
            }
        }
    }
}
