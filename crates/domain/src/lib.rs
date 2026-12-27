//! Reglas del editor de capturas. No conoce ventanas, archivos ni sistema operativo.

pub mod annotation;
pub mod document;
pub mod geometry;
pub mod image;
pub mod style;

pub use annotation::{Annotation, AnnotationId, Handle, Shape};
pub use document::Document;
pub use geometry::{Point, Rect, Side};
pub use image::RasterImage;
pub use style::*;
