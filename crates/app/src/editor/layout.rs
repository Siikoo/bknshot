//! Dónde colocar las barras alrededor de la selección sin salirse de la pantalla.

use eframe::egui::{Pos2, Rect, Vec2, pos2};

const GAP: f32 = 10.0;

pub struct Placement {
    pub tools: Pos2,
    pub dock: Pos2,
}

/// Herramientas a la derecha y acciones debajo; si no caben, al otro lado o por dentro.
pub fn place(selection: Rect, screen: Rect, tools: Vec2, dock: Vec2) -> Placement {
    let screen = screen.shrink(GAP);
    let x = if selection.right() + GAP + tools.x <= screen.right() {
        selection.right() + GAP
    } else if selection.left() - GAP - tools.x >= screen.left() {
        selection.left() - GAP - tools.x
    } else {
        selection.right().min(screen.right()) - GAP - tools.x
    };
    let y = (selection.bottom() - tools.y).min(screen.bottom() - tools.y).max(screen.top());
    let tools_rect = Rect::from_min_size(pos2(x, y), tools);

    let clamp_x = |x: f32| x.min(screen.right() - dock.x).max(screen.left());
    let inside = selection.bottom().min(screen.bottom()) - GAP - dock.y;
    let ys = [
        selection.bottom() + GAP,
        selection.top() - GAP - dock.y,
        inside.max(screen.top()),
        // Último recurso: por encima o por debajo de la barra de herramientas.
        tools_rect.bottom() + GAP,
        tools_rect.top() - GAP - dock.y,
    ];
    let xs = [
        clamp_x(selection.right() - dock.x),
        clamp_x(tools_rect.left() - GAP - dock.x),
        clamp_x(tools_rect.right() + GAP),
    ];
    let free = |at: Pos2| {
        let r = Rect::from_min_size(at, dock);
        r.top() >= screen.top()
            && r.bottom() <= screen.bottom()
            && !r.expand(GAP / 2.0).intersects(tools_rect)
    };
    let dock_at = ys
        .iter()
        .flat_map(|&y| xs.iter().map(move |&x| pos2(x, y)))
        .find(|&at| free(at))
        .unwrap_or(pos2(xs[0], ys[2]));
    Placement { tools: tools_rect.min, dock: dock_at }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::vec2;

    #[test]
    fn bars_stay_on_screen_and_never_overlap() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
        let (tools, dock) = (vec2(44.0, 470.0), vec2(620.0, 92.0));
        for x in (0..1280).step_by(80) {
            for y in (0..720).step_by(60) {
                for (w, h) in [(20.0, 20.0), (300.0, 200.0), (900.0, 600.0), (1280.0, 720.0)] {
                    let sel = Rect::from_min_size(pos2(x as f32, y as f32), vec2(w, h)).intersect(screen);
                    let p = place(sel, screen, tools, dock);
                    let (a, b) =
                        (Rect::from_min_size(p.tools, tools), Rect::from_min_size(p.dock, dock));
                    assert!(screen.contains_rect(a) && screen.contains_rect(b), "{sel:?}");
                    assert!(!a.intersects(b), "{sel:?} {a:?} {b:?}");
                }
            }
        }
    }
}
