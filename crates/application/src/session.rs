use std::collections::BTreeMap;
use std::sync::Arc;

use bknshot_domain::{
    Annotation, AnnotationId, Backdrop, Color, Document, Handle, Point, Preset, RasterImage, Rect,
    Shape, Side, Style, Tool,
};

use crate::layers::{Layer, LayerCache};
use crate::ports::{AnnotationRenderer, ScreenLayout};
use crate::settings::Settings;

const MIN_SELECTION: f32 = 5.0;

/// Texto que se está escribiendo; todavía no forma parte del documento.
pub struct TextDraft {
    pub at: Point,
    pub text: String,
    editing: Option<AnnotationId>,
}

/// Qué hay bajo el puntero; la interfaz lo traduce a un cursor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HoverTarget {
    Outside,
    Canvas,
    SelectionGrip(Side),
    SelectionBody,
    AnnotationHandle(Handle),
    Annotation(AnnotationId),
}

enum Gesture {
    /// `previous`: zona que se recupera si el trazo se queda en un simple clic.
    Selecting { origin: Point, current: Point, previous: Option<Rect> },
    MovingSelection { last: Point },
    ResizingSelection(Side),
    Drawing { origin: Point, annotation: Annotation },
    MovingAnnotation { id: AnnotationId, last: Point },
    DraggingHandle { id: AnnotationId, handle: Handle },
}

/// Estado completo de una captura en edición. Trabaja en píxeles de la imagen base.
pub struct EditorSession {
    base: Arc<RasterImage>,
    layout: ScreenLayout,
    selection: Option<Rect>,
    document: Document,
    tool: Tool,
    styles: BTreeMap<Tool, Style>,
    selected: Option<AnnotationId>,
    gesture: Option<Gesture>,
    cache: LayerCache,
    style_edit_open: bool,
    pub draft: Option<TextDraft>,
    pub backdrop: Backdrop,
    /// Radio de agarre en píxeles de la imagen (depende del DPI y del zoom).
    pub grip: f32,
}

impl EditorSession {
    pub fn new(
        base: RasterImage,
        mut layout: ScreenLayout,
        settings: &Settings,
        renderer: Arc<dyn AnnotationRenderer>,
    ) -> Self {
        if layout.monitors.is_empty() {
            layout.monitors.push(base.bounds());
        }
        Self {
            base: Arc::new(base),
            layout,
            selection: None,
            document: Document::default(),
            tool: Tool::Select,
            styles: Tool::ALL.iter().map(|&t| (t, settings.style(t))).collect(),
            selected: None,
            gesture: None,
            cache: LayerCache::new(renderer),
            style_edit_open: false,
            draft: None,
            backdrop: settings.backdrop,
            grip: 9.0,
        }
    }

    pub fn base(&self) -> &Arc<RasterImage> {
        &self.base
    }
    pub fn tool(&self) -> Tool {
        self.tool
    }
    pub fn document(&self) -> &Document {
        &self.document
    }
    pub fn styles(&self) -> &BTreeMap<Tool, Style> {
        &self.styles
    }
    pub fn is_busy(&self) -> bool {
        self.gesture.is_some()
    }

    /// Se está trazando la zona a capturar.
    pub fn is_selecting(&self) -> bool {
        matches!(self.gesture, Some(Gesture::Selecting { .. }))
    }

    /// Zona elegida, o la que se está trazando ahora mismo.
    pub fn selection(&self) -> Option<Rect> {
        match self.gesture {
            Some(Gesture::Selecting { origin, current, .. }) => {
                let r = Rect::from_points(origin, current).round();
                (r.width() >= MIN_SELECTION && r.height() >= MIN_SELECTION).then_some(r)
            }
            _ => self.selection,
        }
    }

    pub fn set_selection(&mut self, rect: Rect) {
        self.selection = rect.round().intersect(&self.base.bounds());
    }
    pub fn select_all(&mut self) {
        self.set_selection(self.base.bounds());
    }
    /// Elige el monitor bajo el puntero; si ya estaba elegido, amplía a todos.
    pub fn select_monitor(&mut self, p: Point) {
        let monitor = self.monitor_at(p);
        if self.selection == Some(monitor) { self.select_all() } else { self.set_selection(monitor) }
    }
    /// Elige la ventana bajo el puntero.
    pub fn select_window(&mut self, p: Point) {
        self.set_selection(self.window_at(p));
    }

    pub fn monitors(&self) -> &[Rect] {
        &self.layout.monitors
    }

    /// Monitor que contiene el punto, o el más cercano si cae en un hueco entre pantallas.
    pub fn monitor_at(&self, p: Point) -> Rect {
        let gap = |m: &Rect| m.clamp(p).distance(p);
        let inside = |m: &&Rect| {
            p.x >= m.min.x && p.x < m.max.x && p.y >= m.min.y && p.y < m.max.y
        };
        let all = &self.layout.monitors;
        let found = all.iter().find(inside);
        let found = found.or_else(|| all.iter().min_by(|a, b| gap(a).total_cmp(&gap(b))));
        found.copied().unwrap_or(self.base.bounds())
    }

    /// Pega el punto al borde del monitor. Sin esto no se llega al último píxel: en la
    /// esquina, el cursor se detiene un píxel antes del final.
    fn snap_to_edges(&self, p: Point) -> Point {
        let m = self.monitor_at(p);
        let p = m.clamp(p);
        let snap = |v: f32, lo: f32, hi: f32| {
            if v - lo <= self.grip {
                lo
            } else if hi - v <= self.grip + 1.0 {
                hi
            } else {
                v
            }
        };
        Point::new(snap(p.x, m.min.x, m.max.x), snap(p.y, m.min.y, m.max.y))
    }

    fn fills_a_monitor(&self, r: &Rect) -> bool {
        self.layout.monitors.iter().any(|m| r.contains(m.min) && r.contains(m.max))
    }
    pub fn nudge_selection(&mut self, dx: f32, dy: f32) {
        if let Some(s) = self.selection {
            self.selection = Some(s.translate(dx, dy).keep_inside(&self.base.bounds()));
        }
    }

    /// Ventana bajo el puntero, para ofrecerla antes de trazar una zona.
    pub fn window_at(&self, p: Point) -> Rect {
        let found = self.layout.windows.iter().copied().find(|w| w.contains(p));
        found.unwrap_or_else(|| self.monitor_at(p))
    }

    pub fn color_at(&self, p: Point) -> Option<Color> {
        self.base.pixel(p.x as i32, p.y as i32).map(|[r, g, b, _]| Color::rgb(r, g, b))
    }

    pub fn set_tool(&mut self, tool: Tool) {
        self.commit_text();
        self.selected = None;
        self.tool = tool;
        self.end_style_edit();
    }

    // --- Estilo -----------------------------------------------------------

    pub fn selected(&self) -> Option<&Annotation> {
        self.selected.and_then(|id| self.document.get(id))
    }

    /// Herramienta cuyas opciones se muestran: la de la anotación elegida o la activa.
    pub fn styled_tool(&self) -> Tool {
        if self.draft.is_some() {
            return Tool::Text;
        }
        self.selected().map_or(self.tool, |a| a.shape.tool())
    }

    pub fn style(&self) -> Style {
        let tool = self.styled_tool();
        match self.selected() {
            Some(a) if self.draft.is_none() => a.style,
            _ => self.styles[&tool],
        }
    }

    /// Cambia la anotación elegida y recuerda el estilo para las siguientes.
    pub fn set_style(&mut self, style: Style) {
        if style == self.style() {
            return;
        }
        self.styles.insert(self.styled_tool(), style);
        if self.draft.is_none()
            && let Some(id) = self.selected
        {
            // Arrastrar un deslizador emite muchos cambios: cuentan como uno al deshacer.
            if !self.style_edit_open {
                self.document.checkpoint();
                self.style_edit_open = true;
            }
            let bend = style.arrow.bend;
            self.document.edit(id, |a| {
                if a.style.arrow.bend != bend {
                    a.shape.set_bend(bend);
                }
                a.style = style;
            });
        }
    }

    /// Cierra el cambio de estilo en curso; el siguiente se deshará por separado.
    pub fn end_style_edit(&mut self) {
        self.style_edit_open = false;
    }

    pub fn apply_preset(&mut self, preset: &Preset) {
        if self.styled_tool() != preset.tool {
            self.set_tool(preset.tool);
        }
        self.set_style(preset.style);
        self.end_style_edit();
    }

    pub fn nudge_size(&mut self, steps: f32) {
        let mut style = self.style();
        style.nudge_size(self.styled_tool(), steps);
        self.set_style(style);
    }

    // --- Edición ----------------------------------------------------------

    pub fn undo(&mut self) {
        self.draft = None;
        self.gesture = None;
        self.end_style_edit();
        self.document.undo();
        self.forget_missing_selected();
    }
    pub fn redo(&mut self) {
        self.end_style_edit();
        self.document.redo();
        self.forget_missing_selected();
    }
    pub fn delete_selected(&mut self) {
        if let Some(id) = self.selected.take() {
            self.end_style_edit();
            self.document.remove(id);
        }
    }
    pub fn duplicate_selected(&mut self) {
        self.end_style_edit();
        if let Some(id) = self.selected {
            self.selected = self.document.duplicate(id);
        }
    }
    fn forget_missing_selected(&mut self) {
        self.selected = self.selected.filter(|&id| self.document.get(id).is_some());
    }

    pub fn commit_text(&mut self) {
        let Some(draft) = self.draft.take() else { return };
        let style = self.styles[&Tool::Text];
        let empty = draft.text.trim().is_empty();
        let shape = Shape::Text { at: draft.at, text: draft.text };
        match draft.editing {
            Some(id) if empty => self.document.remove(id),
            Some(id) => {
                self.document.checkpoint();
                self.document.edit(id, |a| {
                    a.shape = shape;
                    a.style = style;
                });
                self.document.drop_unchanged_checkpoint();
            }
            None if empty => {}
            None => {
                let id = self.document.allocate_id();
                self.document.add(Annotation { id, shape, style });
            }
        }
    }

    fn edit_text(&mut self, id: AnnotationId) {
        let Some(a) = self.document.get(id) else { return };
        if let Shape::Text { at, text } = &a.shape {
            self.draft = Some(TextDraft { at: *at, text: text.clone(), editing: Some(id) });
            self.styles.insert(Tool::Text, a.style);
            self.selected = None;
        }
    }

    /// Escape retrocede un nivel. Devuelve `true` si ya no queda nada que cancelar.
    pub fn cancel(&mut self) -> bool {
        self.end_style_edit();
        if let Some(Gesture::Selecting { previous, .. }) = self.gesture {
            self.gesture = None;
            self.selection = previous;
        } else if self.gesture.take().is_some() || self.draft.take().is_some() {
            self.document.drop_unchanged_checkpoint();
        } else if self.selected.take().is_some() {
        } else if self.tool != Tool::Select {
            self.tool = Tool::Select;
        } else {
            return true;
        }
        false
    }

    // --- Puntero ----------------------------------------------------------

    pub fn hover(&mut self, p: Point) -> HoverTarget {
        let Some(sel) = self.selection else { return HoverTarget::Canvas };
        if let Some(a) = self.selected() {
            // `rev`: el tirador de curvatura gana cuando la flecha es muy corta.
            let hit = a.shape.handles().into_iter().rev().find(|(_, q)| q.distance(p) <= self.grip);
            if let Some((h, _)) = hit {
                return HoverTarget::AnnotationHandle(h);
            }
        }
        if let Some(&s) = Side::ALL.iter().find(|&&s| sel.side_point(s).distance(p) <= self.grip) {
            return HoverTarget::SelectionGrip(s);
        }
        if !sel.contains(p) {
            return HoverTarget::Outside;
        }
        if self.tool != Tool::Select {
            return HoverTarget::Canvas;
        }
        if let Some(id) = self.hit_test(p) {
            return HoverTarget::Annotation(id);
        }
        // Mover una zona que ya ocupa todo el monitor no sirve: ahí se empieza otra.
        if self.fills_a_monitor(&sel) && self.document.items().is_empty() {
            return HoverTarget::Outside;
        }
        HoverTarget::SelectionBody
    }

    /// Prueba contra los píxeles realmente dibujados: el hueco de un marco no cuenta.
    fn hit_test(&mut self, p: Point) -> Option<AnnotationId> {
        let reach = (self.grip * 0.6).round() as i32;
        let base = self.base.clone();
        let items: Vec<Annotation> = self.document.items().iter().rev().cloned().collect();
        let drawn = items.iter().find(|a| {
            let Some(layer) = self.cache.annotation(a, &base) else { return false };
            let s = &layer.sprite;
            let (x, y) = (p.x as i32 - s.x, p.y as i32 - s.y);
            // Umbral por encima de la sombra para no agarrar "aire".
            (-reach..=reach).step_by(2).any(|dy| {
                (-reach..=reach)
                    .step_by(2)
                    .any(|dx| s.image.pixel(x + dx, y + dy).is_some_and(|px| px[3] > 96))
            })
        });
        drawn
            .or_else(|| {
                items.iter().find(|a| matches!(&a.shape, Shape::Spotlight(r) if r.contains(p)))
            })
            .map(|a| a.id)
    }

    pub fn pointer_down(&mut self, p: Point) {
        self.end_style_edit();
        if self.draft.is_some() {
            // El clic fuera solo confirma el texto: no empieza otro por accidente.
            self.commit_text();
            return;
        }
        if self.selection.is_none() {
            self.start_selecting(p);
            return;
        }
        match self.hover(p) {
            HoverTarget::AnnotationHandle(handle) => {
                if let Some(id) = self.selected {
                    self.document.checkpoint();
                    self.gesture = Some(Gesture::DraggingHandle { id, handle });
                }
            }
            HoverTarget::SelectionGrip(side) => {
                self.gesture = Some(Gesture::ResizingSelection(side))
            }
            HoverTarget::Annotation(id) => {
                self.selected = Some(id);
                self.document.checkpoint();
                self.gesture = Some(Gesture::MovingAnnotation { id, last: p });
            }
            HoverTarget::SelectionBody => {
                self.selected = None;
                self.gesture = Some(Gesture::MovingSelection { last: p });
            }
            HoverTarget::Outside => {
                self.selected = None;
                // Con anotaciones hechas, un clic fuera no debe tirar el encuadre.
                if self.tool == Tool::Select && self.document.items().is_empty() {
                    self.start_selecting(p);
                }
            }
            HoverTarget::Canvas => self.start_drawing(p),
        }
    }

    fn start_selecting(&mut self, p: Point) {
        let p = self.snap_to_edges(p);
        let previous = self.selection.take();
        self.gesture = Some(Gesture::Selecting { origin: p, current: p, previous });
    }

    fn start_drawing(&mut self, p: Point) {
        self.selected = None;
        let style = self.styles[&self.tool];
        if self.tool == Tool::Text {
            self.draft = Some(TextDraft { at: p, text: String::new(), editing: None });
            return;
        }
        if let Some(shape) = Shape::start(self.tool, p, &style, self.document.next_step()) {
            let id = self.document.allocate_id();
            let annotation = Annotation { id, shape, style };
            self.gesture = Some(Gesture::Drawing { origin: p, annotation });
        }
    }

    pub fn pointer_drag(&mut self, p: Point, constrain: bool) {
        let bounds = self.base.bounds();
        let edge = self.snap_to_edges(p);
        match &mut self.gesture {
            None => {}
            Some(Gesture::Selecting { origin, current, .. }) => {
                *current = if constrain { p.snap_square(*origin) } else { edge };
            }
            Some(Gesture::MovingSelection { last }) => {
                let (dx, dy) = (p.x - last.x, p.y - last.y);
                *last = p;
                self.selection = self.selection.map(|s| s.translate(dx, dy).keep_inside(&bounds));
            }
            Some(Gesture::ResizingSelection(side)) => {
                let side = *side;
                if let Some(r) = self.selection.map(|s| s.drag_side(side, edge).round())
                    && r.width() >= MIN_SELECTION
                    && r.height() >= MIN_SELECTION
                {
                    self.selection = r.intersect(&bounds);
                }
            }
            Some(Gesture::Drawing { origin, annotation }) => {
                annotation.shape.drag_to(*origin, p, constrain)
            }
            Some(Gesture::MovingAnnotation { id, last }) => {
                let (dx, dy) = (p.x - last.x, p.y - last.y);
                *last = p;
                self.document.edit(*id, |a| a.shape.translate(dx, dy));
            }
            Some(Gesture::DraggingHandle { id, handle }) => {
                let handle = *handle;
                self.document.edit(*id, |a| a.shape.drag_handle(handle, p, constrain));
            }
        }
    }

    pub fn pointer_up(&mut self) {
        let drawn = self.selection();
        match self.gesture.take() {
            Some(Gesture::Selecting { previous, .. }) => match drawn {
                Some(r) => self.set_selection(r),
                None => self.selection = previous,
            },
            Some(Gesture::MovingSelection { .. }) => {
                self.selection = self.selection.map(|s| s.round());
            }
            Some(Gesture::Drawing { annotation, .. }) if !annotation.shape.is_degenerate() => {
                // Queda elegida para poder retocarla sin cambiar de herramienta.
                let editable = !annotation.shape.handles().is_empty();
                self.selected = editable.then_some(annotation.id);
                self.document.add(annotation);
            }
            Some(Gesture::MovingAnnotation { .. } | Gesture::DraggingHandle { .. }) => {
                self.document.drop_unchanged_checkpoint();
            }
            _ => {}
        }
    }

    pub fn double_click(&mut self, p: Point) {
        self.gesture = None;
        self.document.drop_unchanged_checkpoint();
        if self.tool == Tool::Select
            && let Some(id) = self.hit_test(p)
        {
            self.edit_text(id);
        }
    }

    // --- Salida -----------------------------------------------------------

    /// Capas visibles de abajo arriba, incluida la que se está dibujando.
    pub fn layers(&mut self) -> Vec<Layer> {
        let Some(area) = self.selection() else { return Vec::new() };
        let hidden = self.draft.as_ref().and_then(|d| d.editing);
        let drawing = match &self.gesture {
            Some(Gesture::Drawing { annotation, .. }) => Some(annotation),
            _ => None,
        };
        let visible: Vec<&Annotation> = self
            .document
            .items()
            .iter()
            .filter(|a| Some(a.id) != hidden)
            .chain(drawing)
            .collect();
        let mut out: Vec<Layer> = self.cache.spotlight(&visible, area).into_iter().collect();
        for a in visible {
            if !matches!(a.shape, Shape::Spotlight(_)) {
                out.extend(self.cache.annotation(a, &self.base));
            }
        }
        out
    }

    /// Imagen final: recorte, anotaciones y marco.
    pub fn export(&mut self) -> Option<RasterImage> {
        self.commit_text();
        let region = self.selection()?;
        let sprites: Vec<_> = self.layers().into_iter().map(|l| l.sprite).collect();
        self.cache.renderer().compose(&self.base, &region, &sprites, &self.backdrop)
    }

    /// Recorte original, sin anotaciones: lo que conviene pasar al OCR.
    pub fn raw_crop(&self) -> Option<RasterImage> {
        self.base.crop(&self.selection()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::Sprite;

    /// Dibuja la caja de la forma como un bloque opaco.
    struct BoxRenderer;
    impl AnnotationRenderer for BoxRenderer {
        fn render(&self, a: &Annotation, _: &RasterImage) -> Option<Sprite> {
            let pts: Vec<Point> = a.shape.handles().iter().map(|h| h.1).collect();
            let r = Rect::bounding(&pts).expand(1.0);
            let (w, h) = (r.width() as u32, r.height() as u32);
            let image = RasterImage::new(w, h, vec![255; (w * h * 4) as usize]);
            Some(Sprite { x: r.min.x as i32, y: r.min.y as i32, image })
        }
        fn render_spotlight(&self, _: &[(Rect, f32)], _: &Rect, _: f32) -> Option<Sprite> {
            None
        }
        fn compose(
            &self,
            base: &RasterImage,
            region: &Rect,
            _: &[Arc<Sprite>],
            _: &Backdrop,
        ) -> Option<RasterImage> {
            base.crop(region)
        }
    }

    fn session() -> EditorSession {
        let window = Rect::from_xywh(20.0, 20.0, 100.0, 80.0);
        EditorSession::new(
            RasterImage::transparent(400, 300),
            ScreenLayout {
                monitors: vec![
                    Rect::from_xywh(0.0, 0.0, 200.0, 300.0),
                    Rect::from_xywh(200.0, 0.0, 200.0, 200.0),
                ],
                windows: vec![window],
            },
            &Settings::default(),
            Arc::new(BoxRenderer),
        )
    }
    fn drag(s: &mut EditorSession, a: (f32, f32), b: (f32, f32)) {
        s.pointer_down(Point::new(a.0, a.1));
        s.pointer_drag(Point::new(b.0, b.1), false);
        s.pointer_up();
    }

    #[test]
    fn only_a_drag_selects_and_it_can_cross_monitors() {
        let mut s = session();
        drag(&mut s, (50.0, 50.0), (50.0, 50.0));
        assert_eq!(s.selection(), None);
        drag(&mut s, (300.0, 150.0), (100.0, 100.0));
        assert_eq!(s.selection(), Some(Rect::from_xywh(100.0, 100.0, 200.0, 50.0)));
        // Un clic suelto fuera no tira la zona elegida.
        drag(&mut s, (20.0, 20.0), (20.0, 20.0));
        assert_eq!(s.selection(), Some(Rect::from_xywh(100.0, 100.0, 200.0, 50.0)));
        s.select_window(Point::new(50.0, 50.0));
        assert_eq!(s.selection(), Some(Rect::from_xywh(20.0, 20.0, 100.0, 80.0)));
    }

    #[test]
    fn corner_to_corner_takes_the_whole_monitor() {
        // El cursor nunca pasa del último píxel, y nadie acierta la esquina exacta.
        for (a, b) in [((0.0, 0.0), (199.0, 299.0)), ((195.0, 296.0), (4.0, 2.0))] {
            let mut s = session();
            drag(&mut s, a, b);
            assert_eq!(s.selection(), Some(Rect::from_xywh(0.0, 0.0, 200.0, 300.0)));
        }
        let mut s = session();
        drag(&mut s, (203.0, 2.0), (399.0, 199.0));
        let second = Rect::from_xywh(200.0, 0.0, 200.0, 200.0);
        assert_eq!(s.selection(), Some(second));
        // Con todo el monitor elegido, arrastrar empieza otra zona en vez de moverla.
        drag(&mut s, (250.0, 50.0), (300.0, 100.0));
        assert_eq!(s.selection(), Some(Rect::from_xywh(250.0, 50.0, 50.0, 50.0)));
        s.select_monitor(Point::new(300.0, 50.0));
        assert_eq!(s.selection(), Some(second));
        s.select_monitor(Point::new(300.0, 50.0));
        assert_eq!(s.selection(), Some(s.base().bounds()));
    }

    #[test]
    fn draw_move_and_undo_step_by_step() {
        let mut s = session();
        s.select_all();
        s.set_tool(Tool::Rect);
        drag(&mut s, (100.0, 100.0), (150.0, 150.0));
        s.set_tool(Tool::Select);
        drag(&mut s, (120.0, 120.0), (130.0, 120.0));
        let rect = |s: &EditorSession| match s.document().items()[0].shape {
            Shape::Rect(r) => r.min.x,
            _ => unreachable!(),
        };
        assert_eq!(rect(&s), 110.0);
        s.undo();
        assert_eq!(rect(&s), 100.0);
        s.undo();
        assert!(s.document().items().is_empty());
    }

    #[test]
    fn clicking_without_moving_adds_no_history() {
        let mut s = session();
        s.select_all();
        s.set_tool(Tool::Rect);
        drag(&mut s, (100.0, 100.0), (150.0, 150.0));
        s.set_tool(Tool::Select);
        drag(&mut s, (120.0, 120.0), (120.0, 120.0));
        s.undo();
        assert!(s.document().items().is_empty());
    }

    #[test]
    fn a_slider_drag_is_one_undo_and_style_is_remembered() {
        let mut s = session();
        s.select_all();
        s.set_tool(Tool::Arrow);
        drag(&mut s, (100.0, 100.0), (200.0, 150.0));
        let original = s.style().width;
        for w in [10.0, 11.0, 12.0] {
            s.set_style(Style { width: w, ..s.style() });
        }
        s.end_style_edit();
        assert_eq!(s.styles()[&Tool::Arrow].width, 12.0);
        s.undo();
        assert_eq!(s.document().items()[0].style.width, original);
    }

    #[test]
    fn text_draft_commits_edits_and_ignores_empty() {
        let mut s = session();
        s.select_all();
        s.set_tool(Tool::Text);
        s.pointer_down(Point::new(50.0, 50.0));
        s.pointer_down(Point::new(90.0, 90.0));
        assert!(s.draft.is_none() && s.document().items().is_empty());
        s.pointer_down(Point::new(50.0, 50.0));
        s.draft.as_mut().unwrap().text = "Hola".into();
        s.commit_text();
        let id = s.document().items()[0].id;
        s.edit_text(id);
        s.draft.as_mut().unwrap().text.clear();
        s.commit_text();
        assert!(s.document().items().is_empty());
        s.undo();
        assert_eq!(s.document().items().len(), 1);
    }

    #[test]
    fn escape_backs_out_one_level_at_a_time() {
        let mut s = session();
        s.select_all();
        s.set_tool(Tool::Arrow);
        drag(&mut s, (100.0, 100.0), (200.0, 150.0));
        assert!(!s.cancel()); // quita la selección de la flecha
        assert!(!s.cancel()); // vuelve a la herramienta de selección
        assert!(s.cancel());
        assert_eq!(s.document().items().len(), 1);
    }

    #[test]
    fn unchanged_layers_keep_their_revision() {
        let mut s = session();
        s.select_all();
        s.set_tool(Tool::Rect);
        drag(&mut s, (10.0, 10.0), (50.0, 50.0));
        let first = s.layers()[0].revision;
        assert_eq!(s.layers()[0].revision, first);
        s.set_style(Style { width: 9.0, ..s.style() });
        assert_ne!(s.layers()[0].revision, first);
    }

    #[test]
    fn selection_cannot_leave_the_image() {
        let mut s = session();
        s.set_selection(Rect::from_xywh(10.0, 10.0, 50.0, 50.0));
        s.nudge_selection(-100.0, 1000.0);
        assert_eq!(s.selection(), Some(Rect::from_xywh(0.0, 250.0, 50.0, 50.0)));
    }
}
