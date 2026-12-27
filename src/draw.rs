use ab_glyph::{Font, FontRef, OutlineCurve};
use std::sync::OnceLock;
use svgtypes::{SimplePathSegment as Seg, SimplifyingPathParser};
use tiny_skia::*;

pub const WHITE: u32 = 0xfaf2e6;

pub struct Canvas<'a> {
    pub pix: &'a mut Pixmap,
    pub t: Transform,
    pub border: f32,
}

pub fn round(x: f32, y: f32, w: f32, h: f32, r: f32) -> Path {
    let mut p = PathBuilder::new();
    let b = y + h;
    let a = x + w;
    let d = r * 0.448;
    p.move_to(x + r, y);
    p.line_to(a - r, y);
    p.cubic_to(a - d, y, a, y + d, a, y + r);
    p.line_to(a, b - r);
    p.cubic_to(a, b - d, a - d, b, a - r, b);
    p.line_to(x + r, b);
    p.cubic_to(x + d, b, x, b - d, x, b - r);
    p.line_to(x, y + r);
    p.cubic_to(x, y + d, x + d, y, x + r, y);
    p.close();
    p.finish().unwrap()
}

fn svg(s: &str) -> Path {
    let mut p = PathBuilder::new();
    for cmd in SimplifyingPathParser::from(s) {
        match cmd.unwrap() {
            Seg::MoveTo { x, y } => p.move_to(x as f32, y as f32),
            Seg::LineTo { x, y } => p.line_to(x as f32, y as f32),
            Seg::Quadratic { x1, y1, x, y } => p.quad_to(x1 as f32, y1 as f32, x as f32, y as f32),
            Seg::CurveTo {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => p.cubic_to(
                x1 as f32, y1 as f32, x2 as f32, y2 as f32, x as f32, y as f32,
            ),
            Seg::ClosePath => p.close(),
        }
    }
    p.finish().unwrap()
}

pub fn color(c: u32) -> Color {
    let a = (c >> 24) as u8;
    Color::from_rgba8(
        (c >> 16) as u8,
        (c >> 8) as u8,
        c as u8,
        if a == 0 { 255 } else { a },
    )
}
fn paint(c: u32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(color(c));
    p
}

impl<'a> Canvas<'a> {
    pub fn new(pix: &'a mut Pixmap, scale: f32) -> Self {
        Self {
            pix,
            t: Transform::from_scale(scale, scale),
            border: 0.,
        }
    }
    pub fn at(&mut self, x: f32, y: f32, s: f32) -> Canvas<'_> {
        Canvas {
            pix: self.pix,
            t: self.t.pre_translate(x, y).pre_scale(s, s),
            border: self.border,
        }
    }
    pub fn tilt(&mut self, angle: f32) {
        self.t = self.t.pre_rotate(angle)
    }
    pub fn scale(&mut self, x: f32, y: f32) {
        self.t = self.t.pre_scale(x, y)
    }
    pub fn fill(&mut self, path: &Path, c: u32) {
        if self.border > 0. {
            self.stroke(path, self.border * 2., WHITE);
            return;
        }
        self.pix
            .fill_path(path, &paint(c), FillRule::Winding, self.t, None);
    }
    pub fn stroke(&mut self, path: &Path, w: f32, c: u32) {
        let stroke = Stroke {
            width: w,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        self.pix.stroke_path(path, &paint(c), &stroke, self.t, None);
    }
    pub fn shape(&mut self, d: &str, c: u32) {
        self.fill(&svg(d), c)
    }
    pub fn line(&mut self, d: &str, w: f32, c: u32) {
        if self.border == 0. {
            self.stroke(&svg(d), w, c)
        }
    }
    /// A line that is part of the silhouette, so it also gets the border.
    pub fn line2(&mut self, d: &str, w: f32, c: u32) {
        if self.border > 0. {
            self.stroke(&svg(d), w + self.border * 2., WHITE)
        } else {
            self.stroke(&svg(d), w, c)
        }
    }
    pub fn ellipse(&mut self, x: f32, y: f32, rx: f32, ry: f32, c: u32) {
        self.fill(
            &PathBuilder::from_oval(Rect::from_xywh(x - rx, y - ry, rx * 2., ry * 2.).unwrap())
                .unwrap(),
            c,
        );
    }
    pub fn dot(&mut self, x: f32, y: f32, r: f32, c: u32) {
        self.ellipse(x, y, r, r, c)
    }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: u32) {
        self.fill(&round(x, y, w, h, r), c)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, x: f32, y: f32, size: f32, s: &str, c: u32, bold: bool, align: f32) {
        static FONTS: OnceLock<[FontRef<'static>; 2]> = OnceLock::new();
        let font = &FONTS.get_or_init(|| {
            [
                FontRef::try_from_slice(include_bytes!("../assets/UI.ttf")).unwrap(),
                FontRef::try_from_slice(include_bytes!("../assets/Display.ttf")).unwrap(),
            ]
        })[bold as usize];
        let k = size / font.units_per_em().unwrap();
        let mut path = PathBuilder::new();
        let mut pen = 0.;
        let mut prev = None;
        for ch in s.chars() {
            let id = font.glyph_id(ch);
            if let Some(last) = prev {
                pen += font.kern_unscaled(last, id)
            }
            prev = Some(id);
            if let Some(o) = font.outline(id) {
                let mut end = None;
                for seg in o.curves {
                    use OutlineCurve::*;
                    let (a, z) = match seg {
                        Line(a, z) | Quad(a, _, z) | Cubic(a, _, _, z) => (a, z),
                    };
                    if end != Some(a) {
                        if end.is_some() {
                            path.close()
                        }
                        path.move_to(pen + a.x, a.y);
                    }
                    match seg {
                        Line(_, b) => path.line_to(pen + b.x, b.y),
                        Quad(_, b, d) => path.quad_to(pen + b.x, b.y, pen + d.x, d.y),
                        Cubic(_, b, d, e) => {
                            path.cubic_to(pen + b.x, b.y, pen + d.x, d.y, pen + e.x, e.y)
                        }
                    }
                    end = Some(z);
                }
                path.close();
            }
            pen += font.h_advance_unscaled(id);
        }
        if let Some(outline) = path.finish() {
            let mut local = self.at(x - pen * k * align, y, k);
            local.scale(1., -1.);
            local.fill(&outline, c);
        }
    }
    pub fn paw(&mut self, x: f32, y: f32, s: f32, c: u32) {
        let mut p = self.at(x, y, s);
        p.tilt(-14.);
        p.shape(
            "M-10 6 Q-5-4 0-3 Q5-4 10 6 C15 16 4 13 0 12 C-4 13-15 16-10 6Z",
            c,
        );
        for (x, y, a) in [
            (-12., -3., -25.),
            (-5., -10., -9.),
            (5., -10., 9.),
            (12., -3., 25.),
        ] {
            let mut toe = p.at(x, y, 1.);
            toe.tilt(a);
            toe.ellipse(0., 0., 3.65, 5., c);
        }
    }
}
