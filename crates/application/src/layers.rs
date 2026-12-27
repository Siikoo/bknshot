use std::collections::HashMap;
use std::sync::Arc;

use bknshot_domain::{Annotation, AnnotationId, RasterImage, Rect, Shape};

use crate::ports::{AnnotationRenderer, Sprite};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LayerKey {
    Spotlight,
    Annotation(AnnotationId),
}

/// Capa lista para pintar. `revision` cambia solo cuando cambia su contenido.
#[derive(Clone)]
pub struct Layer {
    pub key: LayerKey,
    pub revision: u64,
    pub sprite: Arc<Sprite>,
}

type SpotlightInput = (Vec<(Rect, f32)>, Rect, f32);

/// Evita volver a dibujar anotaciones que no han cambiado.
pub(crate) struct LayerCache {
    renderer: Arc<dyn AnnotationRenderer>,
    annotations: HashMap<AnnotationId, (Annotation, Option<Layer>)>,
    spotlight: Option<(SpotlightInput, Option<Layer>)>,
    revision: u64,
}

impl LayerCache {
    pub fn new(renderer: Arc<dyn AnnotationRenderer>) -> Self {
        Self { renderer, annotations: HashMap::new(), spotlight: None, revision: 0 }
    }

    pub fn renderer(&self) -> &Arc<dyn AnnotationRenderer> {
        &self.renderer
    }

    fn layer(&mut self, key: LayerKey, sprite: Option<Sprite>) -> Option<Layer> {
        self.revision += 1;
        let revision = self.revision;
        sprite.map(|s| Layer { key, revision, sprite: Arc::new(s) })
    }

    pub fn annotation(&mut self, a: &Annotation, base: &RasterImage) -> Option<Layer> {
        if let Some((cached, layer)) = self.annotations.get(&a.id)
            && cached == a
        {
            return layer.clone();
        }
        let sprite = self.renderer.render(a, base);
        let layer = self.layer(LayerKey::Annotation(a.id), sprite);
        self.annotations.insert(a.id, (a.clone(), layer.clone()));
        layer
    }

    /// Todos los focos comparten una sola capa: si no, cada uno oscurecería a los demás.
    pub fn spotlight(&mut self, items: &[&Annotation], area: Rect) -> Option<Layer> {
        let holes: Vec<_> = items
            .iter()
            .filter_map(|a| match a.shape {
                Shape::Spotlight(r) => Some((r, a.style.corner)),
                _ => None,
            })
            .collect();
        if holes.is_empty() {
            self.spotlight = None;
            return None;
        }
        let strength = items.iter().map(|a| a.style.intensity).fold(0.0, f32::max);
        let input = (holes, area, strength);
        if let Some((cached, layer)) = &self.spotlight
            && *cached == input
        {
            return layer.clone();
        }
        let sprite = self.renderer.render_spotlight(&input.0, &input.1, input.2);
        let layer = self.layer(LayerKey::Spotlight, sprite);
        self.spotlight = Some((input, layer.clone()));
        layer
    }
}
