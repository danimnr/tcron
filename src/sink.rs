//! Acumula las formas del reloj para poder escalarlas en bloque (zoom continuo sin
//! regenerar glifos) y pintarlas después en la capa raíz, por debajo de la interfaz.

use eframe::egui::emath::TSTransform;
use eframe::egui::{Color32, FontId, Galley, Painter, Pos2, Shape, Stroke};
use std::cell::RefCell;
use std::sync::Arc;

pub struct Sink<'a> {
    painter: &'a Painter,
    shapes: RefCell<Vec<Shape>>,
}

impl<'a> Sink<'a> {
    pub fn new(painter: &'a Painter) -> Self {
        Self { painter, shapes: RefCell::new(Vec::with_capacity(32)) }
    }

    pub fn painter(&self) -> &Painter {
        self.painter
    }

    pub fn layout_no_wrap(&self, text: String, font: FontId, color: Color32) -> Arc<Galley> {
        self.painter.layout_no_wrap(text, font, color)
    }

    pub fn galley(&self, pos: Pos2, galley: Arc<Galley>, fallback: Color32) {
        self.shapes.borrow_mut().push(Shape::galley(pos, galley, fallback));
    }

    pub fn circle_filled(&self, center: Pos2, r: f32, color: Color32) {
        self.shapes.borrow_mut().push(Shape::circle_filled(center, r, color));
    }

    pub fn circle_stroke(&self, center: Pos2, r: f32, stroke: Stroke) {
        self.shapes.borrow_mut().push(Shape::circle_stroke(center, r, stroke));
    }

    pub fn add(&self, shape: Shape) {
        self.shapes.borrow_mut().push(shape);
    }

    /// Transforma todas las formas acumuladas y las envía al painter.
    pub fn flush(self, ts: TSTransform) {
        let mut shape = Shape::Vec(self.shapes.into_inner());
        shape.transform(ts);
        self.painter.add(shape);
    }
}
