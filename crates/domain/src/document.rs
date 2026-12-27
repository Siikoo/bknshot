use crate::{Annotation, AnnotationId, Shape, Style};

const HISTORY_LIMIT: usize = 200;

/// Anotaciones de una captura, en orden de apilado, con historial.
#[derive(Default)]
pub struct Document {
    items: Vec<Annotation>,
    undo: Vec<Vec<Annotation>>,
    redo: Vec<Vec<Annotation>>,
    next_id: u64,
}

impl Document {
    pub fn items(&self) -> &[Annotation] {
        &self.items
    }
    pub fn get(&self, id: AnnotationId) -> Option<&Annotation> {
        self.items.iter().find(|a| a.id == id)
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Marca un punto al que volver. Se llama una vez por gesto, no por cada movimiento.
    pub fn checkpoint(&mut self) {
        if self.undo.len() == HISTORY_LIMIT {
            self.undo.remove(0);
        }
        self.undo.push(self.items.clone());
        self.redo.clear();
    }

    /// Descarta el último punto si el gesto no llegó a cambiar nada.
    pub fn drop_unchanged_checkpoint(&mut self) {
        if self.undo.last() == Some(&self.items) {
            self.undo.pop();
        }
    }

    pub fn allocate_id(&mut self) -> AnnotationId {
        self.next_id += 1;
        AnnotationId(self.next_id)
    }

    pub fn add(&mut self, annotation: Annotation) {
        self.checkpoint();
        self.items.push(annotation);
    }

    /// Modifica sin tocar el historial; quien llama decide cuándo hacer `checkpoint`.
    pub fn edit(&mut self, id: AnnotationId, change: impl FnOnce(&mut Annotation)) {
        if let Some(a) = self.items.iter_mut().find(|a| a.id == id) {
            change(a);
        }
    }

    pub fn remove(&mut self, id: AnnotationId) {
        if self.get(id).is_some() {
            self.checkpoint();
            self.items.retain(|a| a.id != id);
        }
    }

    pub fn duplicate(&mut self, id: AnnotationId) -> Option<AnnotationId> {
        let mut copy = self.get(id)?.clone();
        copy.id = self.allocate_id();
        copy.shape.translate(16.0, 16.0);
        let new_id = copy.id;
        self.add(copy);
        Some(new_id)
    }

    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.undo.pop() else { return false };
        self.redo.push(std::mem::replace(&mut self.items, previous));
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else { return false };
        self.undo.push(std::mem::replace(&mut self.items, next));
        true
    }

    /// Siguiente número para la herramienta de pasos.
    pub fn next_step(&self) -> u32 {
        let used = self.items.iter().filter_map(|a| match a.shape {
            Shape::Step { number, .. } => Some(number),
            _ => None,
        });
        used.max().unwrap_or(0) + 1
    }

    pub fn set_style(&mut self, id: AnnotationId, style: Style) {
        self.edit(id, |a| a.style = style);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Point;

    fn step(doc: &mut Document) -> AnnotationId {
        let (id, number) = (doc.allocate_id(), doc.next_step());
        let shape = Shape::Step { center: Point::default(), number };
        doc.add(Annotation { id, shape, style: Style::default() });
        id
    }

    #[test]
    fn undo_redo_restores_items_and_step_numbers() {
        let mut d = Document::default();
        step(&mut d);
        step(&mut d);
        assert_eq!(d.next_step(), 3);
        assert!(d.undo());
        assert_eq!(d.next_step(), 2);
        assert!(d.redo());
        assert_eq!(d.items().len(), 2);
        assert!(!d.redo());
    }

    #[test]
    fn new_change_clears_redo() {
        let mut d = Document::default();
        step(&mut d);
        d.undo();
        step(&mut d);
        assert!(!d.can_redo());
    }

    #[test]
    fn a_gesture_that_changes_nothing_leaves_no_history() {
        let mut d = Document::default();
        let id = step(&mut d);
        d.checkpoint();
        d.edit(id, |_| {});
        d.drop_unchanged_checkpoint();
        d.undo();
        assert!(d.items().is_empty());
    }
}
