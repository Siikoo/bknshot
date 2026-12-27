mod canvas;
mod layout;
mod options;
mod thumbs;

use std::sync::Arc;

use bknshot_application::{AnnotationRenderer, EditorSession, HoverTarget, Settings};
use bknshot_domain::{Handle, Side, Tool};
use eframe::egui::{
    self, Area, CursorIcon, Event, FontId, Id, Key, Modifiers, Order, Pos2, Rect,
    Sense, Ui, Vec2, pos2, vec2,
};
use egui_phosphor::regular as i;

use crate::theme::{Theme, c32, text_family};
use crate::widgets::{icon_button, separator};
use canvas::{Textures, View};

pub use options::color_editor;

/// Lo que el usuario decide hacer con la captura.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Copy,
    Save,
    SaveAs,
    ExtractText,
    Print,
    CopyColor(bknshot_domain::Color),
    Close,
}

const TOOLS: &[(Tool, &str, &str, Key)] = &[
    (Tool::Select, i::CURSOR, "V", Key::V),
    (Tool::Arrow, i::ARROW_UP_RIGHT, "A", Key::A),
    (Tool::Line, i::LINE_SEGMENT, "L", Key::L),
    (Tool::Rect, i::RECTANGLE, "R", Key::R),
    (Tool::Ellipse, i::CIRCLE, "E", Key::E),
    (Tool::Pen, i::PENCIL_SIMPLE, "P", Key::P),
    (Tool::Marker, i::HIGHLIGHTER, "M", Key::M),
    (Tool::Text, i::TEXT_T, "T", Key::T),
    (Tool::Step, i::NUMBER_CIRCLE_ONE, "N", Key::N),
    (Tool::Icon, i::STICKER, "I", Key::I),
    (Tool::Blur, i::DROP_HALF, "B", Key::B),
    (Tool::Pixelate, i::CHECKERBOARD, "X", Key::X),
    (Tool::Spotlight, i::FLASHLIGHT, "F", Key::F),
];

pub struct EditorView {
    /// Copia del ajuste: la tecla C solo tiene sentido si se ve el color.
    loupe: bool,
    pub session: EditorSession,
    textures: Textures,
    thumbs: thumbs::Thumbs,
    /// `true`: imagen abierta de disco, ajustada a la pantalla. `false`: captura 1:1.
    fit: bool,
    pressing: bool,
    tools_size: Vec2,
    dock_size: Vec2,
}

impl EditorView {
    pub fn new(session: EditorSession, renderer: Arc<dyn AnnotationRenderer>, fit: bool) -> Self {
        Self { loupe: false,
            session,
            textures: Textures::default(),
            thumbs: thumbs::Thumbs::new(renderer),
            fit,
            pressing: false,
            tools_size: vec2(44.0, 480.0),
            dock_size: vec2(480.0, 90.0),
        }
    }

    fn view(&self, screen: Rect, ppp: f32) -> View {
        let native = 1.0 / ppp;
        if !self.fit {
            return View { origin: screen.min, scale: native };
        }
        let size = vec2(self.session.base().width as f32, self.session.base().height as f32);
        // Hueco para las barras alrededor de la imagen.
        let room = screen.size() - vec2(180.0, 260.0);
        let scale = (room.x / size.x).min(room.y / size.y).clamp(0.01, native);
        let origin = screen.center() - size * scale / 2.0 - vec2(0.0, 40.0);
        View { origin, scale }
    }

    pub fn ui(&mut self, ui: &mut Ui, t: &Theme, settings: &mut Settings) -> Option<Outcome> {
        let ctx = ui.ctx().clone();
        let screen = ui.max_rect();
        let view = self.view(screen, ctx.pixels_per_point());
        self.session.grip = 9.0 / view.scale;

        self.loupe = settings.loupe;
        let canvas = ui.interact(screen, Id::unique("canvas"), Sense::click_and_drag());
        self.pointer(ui, &canvas, &view);
        let pointer = canvas.hover_pos();
        canvas::paint(ui.painter(), t, &mut self.session, &mut self.textures, &view, pointer, settings.loupe);
        self.text_draft(ui, &view);

        let mut outcome = None;
        if !self.session.is_selecting()
            && let Some(sel) = self.session.selection()
        {
            // Las barras van al monitor donde termina la zona, nunca partidas entre dos.
            let monitor = if self.fit {
                screen
            } else {
                view.rect(&self.session.monitor_at(sel.max.offset(-1.0, -1.0)))
            };
            outcome = self.bars(&ctx, t, settings, view.rect(&sel), monitor);
        }
        if !ctx.input(|i| i.pointer.any_down()) {
            self.session.end_style_edit();
        }
        self.keyboard(ui, pointer.map(|p| view.image(p))).or(outcome)
    }

    fn pointer(&mut self, ui: &Ui, canvas: &egui::Response, view: &View) {
        let popup_open = egui::Popup::is_any_open(ui.ctx());
        let (pressed, released, down, constrain, now, moves, scroll) = ui.input(|i| {
            // Todos los movimientos del fotograma: el lápiz no pierde detalle al ir rápido.
            let moves: Vec<Pos2> = i
                .events
                .iter()
                .filter_map(|e| if let Event::PointerMoved(p) = e { Some(*p) } else { None })
                .collect();
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_released(),
                i.pointer.primary_down(),
                i.modifiers.shift,
                i.pointer.interact_pos(),
                moves,
                i.smooth_scroll_delta().y,
            )
        });
        let s = &mut self.session;
        // El clic que cierra un menú no debe además dibujar.
        if pressed
            && !popup_open
            && canvas.contains_pointer()
            && let Some(p) = now
        {
            ui.memory_mut(|m| m.stop_text_input());
            if ui.input(|i| i.modifiers.command) && s.selection().is_none() {
                s.select_window(view.image(p));
            } else {
                self.pressing = true;
                s.pointer_down(view.image(p));
            }
        }
        if self.pressing {
            for p in moves {
                s.pointer_drag(view.image(p), constrain);
            }
            if released || !down {
                self.pressing = false;
                s.pointer_up();
            } else {
                ui.ctx().request_repaint();
            }
        }
        if canvas.double_clicked()
            && let Some(p) = now
        {
            s.double_click(view.image(p));
        }
        if canvas.secondary_clicked() {
            s.cancel();
        }
        if canvas.hovered() && scroll != 0.0 && s.styled_tool() != Tool::Select {
            s.nudge_size((scroll / 40.0).clamp(-3.0, 3.0));
        }
        if let Some(p) = canvas.hover_pos() {
            ui.ctx().set_cursor_icon(cursor(s.hover(view.image(p)), s.tool(), self.pressing));
        }
    }

    fn text_draft(&mut self, ui: &Ui, view: &View) {
        let style = self.session.style();
        let Some(draft) = &mut self.session.draft else { return };
        let font = FontId::new(style.font_size * view.scale, text_family(style.font));
        let color = c32(style.color);
        let widest = ui
            .painter()
            .layout_no_wrap(draft.text.clone(), font.clone(), color)
            .size()
            .x
            + font.size * 1.5;
        let frame = egui::Frame::new()
            .stroke(egui::Stroke::new(1.0, color.gamma_multiply(0.6)))
            .corner_radius(4);
        // Por debajo de las barras, que deben seguir siendo accesibles al escribir.
        Area::new(Id::unique("draft")).order(Order::Background).fixed_pos(view.pos(draft.at)).show(
            ui.ctx(),
            |ui| {
                ui.set_max_width(f32::INFINITY);
                let edit = egui::TextEdit::multiline(&mut draft.text)
                    .id(Id::unique("draft-text"))
                    .font(font)
                    .text_color(color)
                    .margin(egui::Margin::ZERO)
                    .desired_rows(1)
                    .desired_width(widest)
                    .frame(frame);
                let r = ui.add(edit);
                if !r.has_focus() && !egui::Popup::is_any_open(ui.ctx()) {
                    r.request_focus();
                }
            },
        );
    }

    fn bars(
        &mut self,
        ctx: &egui::Context,
        t: &Theme,
        settings: &mut Settings,
        selection: Rect,
        screen: Rect,
    ) -> Option<Outcome> {
        let mut out = None;
        let at = layout::place(selection, screen, self.tools_size, self.dock_size);
        let s = &mut self.session;
        let area = |name, pos| Area::new(Id::unique(name)).order(Order::Middle).fixed_pos(pos);

        let tools = area("tools", at.tools).show(ctx, |ui| {
            t.floating().show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.vertical(|ui| {
                    for (n, &(tool, icon, key, _)) in TOOLS.iter().enumerate() {
                        if matches!(n, 1 | 10) {
                            ui.allocate_ui(vec2(34.0, 7.0), |ui| {
                                ui.vertical_centered(|ui| separator(ui, t, false))
                            });
                        }
                        if icon_button(ui, t, icon, tool.label(), key, s.tool() == tool, true).clicked() {
                            s.set_tool(tool);
                        }
                    }
                });
            });
        });
        self.tools_size = tools.response.rect.size();

        // Dos áreas ancladas a su borde derecho: así crecen hacia la izquierda sin saltos.
        let right = at.dock.x + self.dock_size.x;
        let pinned = |name, y| area(name, pos2(right, y)).pivot(egui::Align2::RIGHT_TOP);
        let actions = pinned("actions", at.dock.y).show(ctx, |ui| {
            t.floating().show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                ui.horizontal(|ui| {
                    let (undo, redo) = (s.document().can_undo(), s.document().can_redo());
                    if icon_button(ui, t, i::ARROW_U_UP_LEFT, "Deshacer", "Ctrl+Z", false, undo).clicked() {
                        s.undo();
                    }
                    if icon_button(ui, t, i::ARROW_U_UP_RIGHT, "Rehacer", "Ctrl+Y", false, redo).clicked() {
                        s.redo();
                    }
                    let any = s.selected().is_some();
                    if icon_button(ui, t, i::TRASH, "Eliminar elemento", "Supr", false, any).clicked() {
                        s.delete_selected();
                    }
                    separator(ui, t, true);
                    options::backdrop_menu(ui, t, &mut s.backdrop);
                    for (icon, name, key, o) in [
                        (i::SCAN, "Copiar el texto de la imagen", "Ctrl+T", Outcome::ExtractText),
                        (i::PRINTER, "Imprimir", "Ctrl+P", Outcome::Print),
                        (i::DOWNLOAD_SIMPLE, "Guardar como…", "Ctrl+Mayús+S", Outcome::SaveAs),
                        (i::FLOPPY_DISK, "Guardar", "Ctrl+S", Outcome::Save),
                    ] {
                        if icon_button(ui, t, icon, name, key, false, true).clicked() {
                            out = Some(o);
                        }
                    }
                    // Copiar es lo que se hace casi siempre: la única acción destacada.
                    if icon_button(ui, t, i::COPY, "Copiar", "Ctrl+C o Intro", true, true).clicked() {
                        out = Some(Outcome::Copy);
                    }
                    separator(ui, t, true);
                    if icon_button(ui, t, i::X, "Cerrar", "Esc", false, true).clicked() {
                        out = Some(Outcome::Close);
                    }
                });
            });
        });
        let mut size = actions.response.rect.size();
        if options::has_options(s.styled_tool()) {
            let y = at.dock.y + size.y + 8.0;
            let options = pinned("options", y).show(ctx, |ui| {
                t.floating().show(ui, |ui| options::show(ui, t, s, settings, &mut self.thumbs));
            });
            let r = options.response.rect.size();
            size = vec2(size.x.max(r.x), size.y + 8.0 + r.y);
        }
        if size != self.dock_size || tools.response.rect.min != at.tools {
            self.dock_size = size;
            ctx.request_repaint();
        }
        out
    }

    fn keyboard(&mut self, ui: &Ui, pointer: Option<bknshot_domain::Point>) -> Option<Outcome> {
        let s = &mut self.session;
        let ready = s.selection().is_some() && !s.is_busy();
        let ctrl = Modifiers::COMMAND;
        let ctrl_shift = Modifiers::COMMAND | Modifiers::SHIFT;
        // Combinaciones que funcionan incluso escribiendo texto.
        let global = ui.input_mut(|i| {
            [
                (ctrl_shift, Key::S, Outcome::SaveAs),
                (ctrl, Key::S, Outcome::Save),
                (ctrl, Key::P, Outcome::Print),
                (ctrl, Key::T, Outcome::ExtractText),
            ]
            .into_iter()
            .find(|(m, k, _)| i.consume_key(*m, *k))
            .map(|x| x.2)
        });
        if ready && global.is_some() {
            return global;
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            if egui::Popup::is_any_open(ui.ctx()) {
                egui::Popup::close_all(ui.ctx());
            } else if s.draft.is_some() {
                // Escribir y pulsar Escape conserva lo escrito.
                s.commit_text();
            } else if s.cancel() {
                return Some(Outcome::Close);
            }
            return None;
        }
        if ui.ctx().egui_wants_keyboard_input() || s.draft.is_some() {
            return None;
        }

        let mut out = None;
        let copy = ui.input(|i| i.events.iter().any(|e| matches!(e, Event::Copy)));
        ui.input_mut(|i| {
            if i.consume_key(ctrl_shift, Key::Z) || i.consume_key(ctrl, Key::Y) {
                s.redo();
            }
            if i.consume_key(ctrl, Key::Z) {
                s.undo();
            }
            if i.consume_key(ctrl, Key::A) {
                match pointer {
                    Some(p) => s.select_monitor(p),
                    None => s.select_all(),
                }
            }
            if i.consume_key(ctrl, Key::D) {
                s.duplicate_selected();
            }
            if i.consume_key(Modifiers::NONE, Key::Delete) || i.consume_key(Modifiers::NONE, Key::Backspace) {
                s.delete_selected();
            }
            for (key, dx, dy) in [
                (Key::ArrowLeft, -1.0, 0.0),
                (Key::ArrowRight, 1.0, 0.0),
                (Key::ArrowUp, 0.0, -1.0),
                (Key::ArrowDown, 0.0, 1.0),
            ] {
                if i.consume_key(Modifiers::NONE, key) {
                    s.nudge_selection(dx, dy);
                }
                if i.consume_key(Modifiers::SHIFT, key) {
                    s.nudge_selection(dx * 10.0, dy * 10.0);
                }
            }
            if ready {
                if copy || i.consume_key(Modifiers::NONE, Key::Enter) {
                    out = Some(Outcome::Copy);
                }
                for &(tool, _, _, key) in TOOLS {
                    if i.consume_key(Modifiers::NONE, key) {
                        s.set_tool(tool);
                    }
                }
            } else if self.loupe
                && i.consume_key(Modifiers::NONE, Key::C)
                && let Some(c) = pointer.and_then(|p| s.color_at(p))
            {
                out = Some(Outcome::CopyColor(c));
            }
        });
        out
    }

    /// `false` si se está editando una imagen abierta, no una captura de pantalla.
    pub fn is_capture(&self) -> bool {
        !self.fit
    }
}

fn cursor(target: HoverTarget, tool: Tool, pressing: bool) -> CursorIcon {
    let side = |s: Side| match s {
        Side::TopLeft | Side::BottomRight => CursorIcon::ResizeNwSe,
        Side::TopRight | Side::BottomLeft => CursorIcon::ResizeNeSw,
        Side::Top | Side::Bottom => CursorIcon::ResizeVertical,
        Side::Left | Side::Right => CursorIcon::ResizeHorizontal,
    };
    match target {
        HoverTarget::SelectionGrip(s) | HoverTarget::AnnotationHandle(Handle::Side(s)) => side(s),
        HoverTarget::AnnotationHandle(_) if pressing => CursorIcon::Grabbing,
        HoverTarget::AnnotationHandle(_) => CursorIcon::Grab,
        HoverTarget::Annotation(_) | HoverTarget::SelectionBody => CursorIcon::Move,
        HoverTarget::Canvas if tool == Tool::Text => CursorIcon::Text,
        HoverTarget::Canvas => CursorIcon::Crosshair,
        HoverTarget::Outside if tool == Tool::Select => CursorIcon::Crosshair,
        HoverTarget::Outside => CursorIcon::Default,
    }
}

/// Área completa disponible, para usar en pruebas y en la ventana del editor.
pub fn full_screen(ctx: &egui::Context) -> Rect {
    let r = ctx.content_rect();
    Rect::from_min_max(pos2(r.left(), r.top()), r.max)
}
