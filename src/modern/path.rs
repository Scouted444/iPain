/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Vector paths: `CGPath`, `UIBezierPath`, and drawing them in a `CGContext`.
//! Also image contexts (`UIGraphicsBeginImageContext()` and friends).

use crate::dyld::{export_c_func, FunctionExports};
use crate::frameworks::core_graphics::cg_affine_transform::CGAffineTransform;
use crate::frameworks::core_graphics::cg_bitmap_context::{
    CGBitmapContextCreate, CGBitmapContextCreateImage, CGBitmapContextDrawer,
};
use crate::frameworks::core_graphics::cg_color::{self, CGColorRef};
use crate::frameworks::core_graphics::cg_color_space::CGColorSpaceCreateDeviceRGB;
use crate::frameworks::core_graphics::cg_context::{
    context_extras, context_extras_mut, CGContextRef, CGContextRelease, CGContextScaleCTM,
    CGContextTranslateCTM,
};
use crate::frameworks::core_graphics::cg_image::{
    kCGImageAlphaPremultipliedLast, kCGImageByteOrder32Big,
};
use crate::frameworks::core_graphics::{CGFloat, CGPoint, CGRect, CGSize};
use crate::frameworks::uikit::ui_color;
use crate::frameworks::uikit::ui_graphics::{
    UIGraphicsGetCurrentContext, UIGraphicsPopContext, UIGraphicsPushContext,
};
use crate::mem::{ConstPtr, GuestUSize, Ptr};
use crate::objc::{
    autorelease, id, msg, msg_class, nil, objc_classes, release, retain, ClassExports, HostObject,
    NSZonePtr,
};
use crate::Environment;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::rc::Rc;

// === Path geometry ===

#[derive(Copy, Clone, Debug)]
enum Element {
    Move(CGPoint),
    Line(CGPoint),
    Quad(CGPoint, CGPoint),
    Cubic(CGPoint, CGPoint, CGPoint),
    Close,
}

#[derive(Clone, Default, Debug)]
pub struct Path {
    elements: Vec<Element>,
}

/// A flattened subpath, and whether it's closed.
type Polyline = (Vec<CGPoint>, bool);

fn pt(x: CGFloat, y: CGFloat) -> CGPoint {
    CGPoint { x, y }
}
fn lerp(a: CGPoint, b: CGPoint, t: CGFloat) -> CGPoint {
    pt(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

impl Path {
    pub fn is_empty(&self) -> bool {
        self.elements.is_empty()
    }

    fn current_point(&self) -> Option<CGPoint> {
        let mut start = None;
        let mut current = None;
        for &element in &self.elements {
            match element {
                Element::Move(p) => {
                    start = Some(p);
                    current = Some(p);
                }
                Element::Line(p) | Element::Quad(_, p) | Element::Cubic(_, _, p) => {
                    current = Some(p)
                }
                Element::Close => current = start,
            }
        }
        current
    }

    pub fn move_to(&mut self, p: CGPoint) {
        self.elements.push(Element::Move(p));
    }
    pub fn line_to(&mut self, p: CGPoint) {
        if self.is_empty() {
            return self.move_to(p);
        }
        self.elements.push(Element::Line(p));
    }
    pub fn close(&mut self) {
        if !self.is_empty() {
            self.elements.push(Element::Close);
        }
    }

    pub fn add_rect(&mut self, rect: CGRect) {
        let CGRect {
            origin: CGPoint { x, y },
            size: CGSize { width, height },
        } = rect;
        self.move_to(pt(x, y));
        self.line_to(pt(x + width, y));
        self.line_to(pt(x + width, y + height));
        self.line_to(pt(x, y + height));
        self.close();
    }

    /// Add an arc going from one angle to another, in the direction of the sign
    /// of `sweep`.
    fn add_arc_sweep(&mut self, center: CGPoint, rx: CGFloat, ry: CGFloat, start: f32, sweep: f32) {
        let at = |angle: f32| pt(center.x + rx * angle.cos(), center.y + ry * angle.sin());
        let first = at(start);
        if self.is_empty() || matches!(self.elements.last(), Some(Element::Close)) {
            self.move_to(first);
        } else {
            self.line_to(first);
        }
        let count = (sweep.abs() / FRAC_PI_2 - 1e-4).ceil().max(1.0);
        let step = sweep / count;
        let k = 4.0 / 3.0 * (step / 4.0).tan();
        for i in 0..count as i32 {
            let (a, b) = (start + step * i as f32, start + step * (i + 1) as f32);
            let c1 = pt(
                center.x + rx * (a.cos() - k * a.sin()),
                center.y + ry * (a.sin() + k * a.cos()),
            );
            let c2 = pt(
                center.x + rx * (b.cos() + k * b.sin()),
                center.y + ry * (b.sin() - k * b.cos()),
            );
            self.elements.push(Element::Cubic(c1, c2, at(b)));
        }
    }

    pub fn add_arc(&mut self, center: CGPoint, radius: CGFloat, start: f32, end: f32, down: bool) {
        let mut sweep = end - start;
        if down {
            if sweep <= -TAU {
                sweep = -TAU;
            } else {
                while sweep > 0.0 {
                    sweep -= TAU;
                }
            }
        } else if sweep >= TAU {
            sweep = TAU;
        } else {
            while sweep < 0.0 {
                sweep += TAU;
            }
        }
        self.add_arc_sweep(center, radius, radius, start, sweep);
    }

    pub fn add_ellipse(&mut self, rect: CGRect) {
        let (rx, ry) = (rect.size.width / 2.0, rect.size.height / 2.0);
        let center = pt(rect.origin.x + rx, rect.origin.y + ry);
        self.move_to(pt(center.x + rx, center.y));
        self.add_arc_sweep(center, rx, ry, 0.0, TAU);
        self.close();
    }

    pub fn add_rounded_rect(&mut self, rect: CGRect, radii: [CGFloat; 4]) {
        let CGRect {
            origin: CGPoint { x, y },
            size: CGSize { width, height },
        } = rect;
        let max = width.min(height) / 2.0;
        let [tl, tr, bl, br] = radii.map(|r| r.clamp(0.0, max.max(0.0)));
        self.move_to(pt(x + tl, y));
        self.line_to(pt(x + width - tr, y));
        self.add_arc_sweep(pt(x + width - tr, y + tr), tr, tr, -FRAC_PI_2, FRAC_PI_2);
        self.line_to(pt(x + width, y + height - br));
        self.add_arc_sweep(pt(x + width - br, y + height - br), br, br, 0.0, FRAC_PI_2);
        self.line_to(pt(x + bl, y + height));
        self.add_arc_sweep(pt(x + bl, y + height - bl), bl, bl, FRAC_PI_2, FRAC_PI_2);
        self.line_to(pt(x, y + tl));
        self.add_arc_sweep(pt(x + tl, y + tl), tl, tl, PI, FRAC_PI_2);
        self.close();
    }

    fn add_arc_to_point(&mut self, p1: CGPoint, p2: CGPoint, radius: CGFloat) {
        let Some(p0) = self.current_point() else {
            return self.move_to(p1);
        };
        let (v1, v2) = ((p0.x - p1.x, p0.y - p1.y), (p2.x - p1.x, p2.y - p1.y));
        let (l1, l2) = (v1.0.hypot(v1.1), v2.0.hypot(v2.1));
        let cross = v1.0 * v2.1 - v1.1 * v2.0;
        if l1 == 0.0 || l2 == 0.0 || cross.abs() < 1e-6 || radius <= 0.0 {
            return self.line_to(p1);
        }
        let (u1, u2) = ((v1.0 / l1, v1.1 / l1), (v2.0 / l2, v2.1 / l2));
        let angle = (u1.0 * u2.0 + u1.1 * u2.1).clamp(-1.0, 1.0).acos();
        let dist = radius / (angle / 2.0).tan();
        let (t1, t2) = (
            pt(p1.x + u1.0 * dist, p1.y + u1.1 * dist),
            pt(p1.x + u2.0 * dist, p1.y + u2.1 * dist),
        );
        let bisector = (u1.0 + u2.0, u1.1 + u2.1);
        let len = bisector.0.hypot(bisector.1);
        let to_center = radius / (angle / 2.0).sin();
        let center = pt(
            p1.x + bisector.0 / len * to_center,
            p1.y + bisector.1 / len * to_center,
        );
        let start = (t1.y - center.y).atan2(t1.x - center.x);
        let mut sweep = (t2.y - center.y).atan2(t2.x - center.x) - start;
        if sweep > PI {
            sweep -= TAU;
        } else if sweep < -PI {
            sweep += TAU;
        }
        self.add_arc_sweep(center, radius, radius, start, sweep);
    }

    pub fn append(&mut self, other: &Path) {
        self.elements.extend_from_slice(&other.elements);
    }

    pub fn transformed(&self, t: CGAffineTransform) -> Path {
        Path {
            elements: self
                .elements
                .iter()
                .map(|&element| match element {
                    Element::Move(p) => Element::Move(t.apply_to_point(p)),
                    Element::Line(p) => Element::Line(t.apply_to_point(p)),
                    Element::Quad(c, p) => Element::Quad(t.apply_to_point(c), t.apply_to_point(p)),
                    Element::Cubic(c1, c2, p) => Element::Cubic(
                        t.apply_to_point(c1),
                        t.apply_to_point(c2),
                        t.apply_to_point(p),
                    ),
                    Element::Close => Element::Close,
                })
                .collect(),
        }
    }

    /// Convert to straight lines. The unit is assumed to be a pixel.
    fn flatten(&self) -> Vec<Polyline> {
        fn steps(points: &[CGPoint]) -> i32 {
            let len: f32 = points
                .windows(2)
                .map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y))
                .sum();
            ((len.max(0.0).sqrt() * 2.5).ceil() as i32).clamp(2, 200)
        }
        let mut res: Vec<Polyline> = Vec::new();
        let mut current: Vec<CGPoint> = Vec::new();
        let mut start = pt(0.0, 0.0);
        let mut last = start;
        for &element in &self.elements {
            if current.is_empty() && !matches!(element, Element::Move(_) | Element::Close) {
                // Continuing after a close
                current.push(last);
            }
            match element {
                Element::Move(p) => {
                    if current.len() > 1 {
                        res.push((std::mem::take(&mut current), false));
                    }
                    current = vec![p];
                    start = p;
                    last = p;
                }
                Element::Line(p) => {
                    current.push(p);
                    last = p;
                }
                Element::Quad(c, p) => {
                    let n = steps(&[last, c, p]);
                    for i in 1..=n {
                        let t = i as f32 / n as f32;
                        current.push(lerp(lerp(last, c, t), lerp(c, p, t), t));
                    }
                    last = p;
                }
                Element::Cubic(c1, c2, p) => {
                    let n = steps(&[last, c1, c2, p]);
                    for i in 1..=n {
                        let t = i as f32 / n as f32;
                        let (a, b, c) = (lerp(last, c1, t), lerp(c1, c2, t), lerp(c2, p, t));
                        current.push(lerp(lerp(a, b, t), lerp(b, c, t), t));
                    }
                    last = p;
                }
                Element::Close => {
                    if !current.is_empty() {
                        res.push((std::mem::take(&mut current), true));
                    }
                    last = start;
                }
            }
        }
        if current.len() > 1 {
            res.push((current, false));
        }
        res
    }

    pub fn bounding_box(&self) -> CGRect {
        let (mut min, mut max) = (pt(f32::MAX, f32::MAX), pt(f32::MIN, f32::MIN));
        for (points, _) in self.flatten() {
            for p in points {
                min = pt(min.x.min(p.x), min.y.min(p.y));
                max = pt(max.x.max(p.x), max.y.max(p.y));
            }
        }
        if min.x > max.x {
            return Default::default();
        }
        CGRect {
            origin: min,
            size: CGSize {
                width: max.x - min.x,
                height: max.y - min.y,
            },
        }
    }

    pub fn contains(&self, p: CGPoint, even_odd: bool) -> bool {
        let mut winding = 0;
        for (points, _) in self.flatten() {
            for i in 0..points.len() {
                let (a, b) = (points[i], points[(i + 1) % points.len()]);
                if (a.y <= p.y) != (b.y <= p.y) {
                    let x = a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
                    if x > p.x {
                        winding += if b.y > a.y { 1 } else { -1 };
                    }
                }
            }
        }
        if even_odd {
            winding & 1 != 0
        } else {
            winding != 0
        }
    }
}

// === Stroking ===

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct StrokeStyle {
    /// `kCGLineCapButt`, `kCGLineCapRound`, `kCGLineCapSquare`
    cap: i32,
    /// `kCGLineJoinMiter`, `kCGLineJoinRound`, `kCGLineJoinBevel`
    join: i32,
}

/// Build a set of overlapping polygons that together cover the stroke.
fn stroke_outline(lines: &[Polyline], width: CGFloat, style: StrokeStyle) -> Vec<Polyline> {
    let r = width / 2.0;
    let mut res: Vec<Polyline> = Vec::new();
    let mut push = |mut polygon: Vec<CGPoint>| {
        // They must all have the same winding, or else they'd cancel out.
        let area: f32 = (0..polygon.len())
            .map(|i| {
                let (a, b) = (polygon[i], polygon[(i + 1) % polygon.len()]);
                a.x * b.y - b.x * a.y
            })
            .sum();
        if area < 0.0 {
            polygon.reverse();
        }
        res.push((polygon, true));
    };
    let circle = |c: CGPoint| {
        let n = ((r.sqrt() * 8.0).ceil() as i32).clamp(8, 100);
        (0..n)
            .map(|i| {
                let angle = TAU * i as f32 / n as f32;
                pt(c.x + r * angle.cos(), c.y + r * angle.sin())
            })
            .collect::<Vec<_>>()
    };

    for (points, closed) in lines {
        let mut points = points.clone();
        points.dedup_by(|a, b| (a.x - b.x).abs() < 1e-4 && (a.y - b.y).abs() < 1e-4);
        if *closed && points.len() > 1 {
            let (first, last) = (points[0], *points.last().unwrap());
            if (first.x - last.x).abs() < 1e-4 && (first.y - last.y).abs() < 1e-4 {
                points.pop();
            }
        }
        let n = points.len();
        if n == 1 {
            if style.cap == 1 {
                push(circle(points[0]));
            }
            continue;
        }
        let segment_count = if *closed && n > 2 { n } else { n - 1 };
        let dir = |i: usize| {
            let (a, b) = (points[i % n], points[(i + 1) % n]);
            let len = (b.x - a.x).hypot(b.y - a.y);
            ((b.x - a.x) / len, (b.y - a.y) / len)
        };
        for i in 0..segment_count {
            let (mut a, mut b) = (points[i], points[(i + 1) % n]);
            let (dx, dy) = dir(i);
            let open = segment_count != n;
            if open && style.cap == 2 {
                if i == 0 {
                    a = pt(a.x - dx * r, a.y - dy * r);
                }
                if i == segment_count - 1 {
                    b = pt(b.x + dx * r, b.y + dy * r);
                }
            }
            let (nx, ny) = (-dy * r, dx * r);
            push(vec![
                pt(a.x + nx, a.y + ny),
                pt(b.x + nx, b.y + ny),
                pt(b.x - nx, b.y - ny),
                pt(a.x - nx, a.y - ny),
            ]);
            if open && style.cap == 1 {
                if i == 0 {
                    push(circle(a));
                }
                if i == segment_count - 1 {
                    push(circle(b));
                }
            }
            // Join with the next segment
            if i + 1 == segment_count && open {
                continue;
            }
            let (ex, ey) = dir(i + 1);
            let cross = dx * ey - dy * ex;
            let dot = dx * ex + dy * ey;
            if cross.abs() < 1e-3 && dot > 0.0 {
                continue;
            }
            let p = points[(i + 1) % n];
            if style.join == 1 {
                push(circle(p));
                continue;
            }
            // The gap is on the outer side of the turn.
            let side = if cross > 0.0 { -r } else { r };
            let (o1, o2) = (
                pt(p.x - dy * side, p.y + dx * side),
                pt(p.x - ey * side, p.y + ex * side),
            );
            let half_cos = ((1.0 + dot) / 2.0).max(0.0).sqrt();
            // Miter limit is always the default of 10
            if style.join == 0 && half_cos > 0.1 {
                let (mx, my) = (o1.x + o2.x - 2.0 * p.x, o1.y + o2.y - 2.0 * p.y);
                let len = mx.hypot(my);
                let reach = r / half_cos;
                let tip = pt(p.x + mx / len * reach, p.y + my / len * reach);
                push(vec![p, o1, tip, o2]);
            } else {
                push(vec![p, o1, o2]);
            }
        }
    }
    res
}

// === Rasterization ===

/// How much of each pixel is covered, for some region of a bitmap.
#[derive(Debug)]
pub struct Coverage {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    values: Vec<f32>,
}
impl Coverage {
    pub fn at(&self, x: i32, y: i32) -> f32 {
        let (x, y) = (x - self.x, y - self.y);
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            0.0
        } else {
            self.values[(y * self.width + x) as usize]
        }
    }
}

fn rasterize(polygons: &[Polyline], size: (GuestUSize, GuestUSize), even_odd: bool) -> Coverage {
    /// Vertical resolution. Horizontal resolution is exact.
    const SUBSAMPLES: i32 = 5;

    struct Edge {
        top: CGPoint,
        bottom: CGPoint,
        winding: i32,
    }
    let mut edges = Vec::new();
    let (mut x_min, mut x_max) = (f32::MAX, f32::MIN);
    let (mut y_min, mut y_max) = (f32::MAX, f32::MIN);
    for (points, _) in polygons {
        for i in 0..points.len() {
            let (a, b) = (points[i], points[(i + 1) % points.len()]);
            if !(a.x.is_finite() && a.y.is_finite() && b.x.is_finite() && b.y.is_finite()) {
                continue;
            }
            x_min = x_min.min(a.x);
            x_max = x_max.max(a.x);
            y_min = y_min.min(a.y);
            y_max = y_max.max(a.y);
            if a.y < b.y {
                edges.push(Edge {
                    top: a,
                    bottom: b,
                    winding: 1,
                });
            } else if b.y < a.y {
                edges.push(Edge {
                    top: b,
                    bottom: a,
                    winding: -1,
                });
            }
        }
    }
    let clamp = |value: f32, max: GuestUSize| value.clamp(0.0, max as f32) as i32;
    let (x0, x1) = (clamp(x_min.floor(), size.0), clamp(x_max.ceil(), size.0));
    let (y0, y1) = (clamp(y_min.floor(), size.1), clamp(y_max.ceil(), size.1));
    let (width, height) = ((x1 - x0).max(0), (y1 - y0).max(0));
    let mut values = vec![0f32; (width * height) as usize];
    edges.sort_by(|a, b| {
        let (a, b) = (a.top.y, b.top.y);
        a.total_cmp(&b)
    });

    let mut active: Vec<usize> = Vec::new();
    let mut next_edge = 0;
    let mut crossings: Vec<(f32, i32)> = Vec::new();
    for y in y0..y1 {
        let row_start = ((y - y0) * width) as usize;
        let row = &mut values[row_start..][..width as usize];
        while next_edge < edges.len() && edges[next_edge].top.y < (y + 1) as f32 {
            active.push(next_edge);
            next_edge += 1;
        }
        active.retain(|&i| edges[i].bottom.y > y as f32);
        for sub in 0..SUBSAMPLES {
            let sample_y = y as f32 + (sub as f32 + 0.5) / SUBSAMPLES as f32;
            crossings.clear();
            for &i in &active {
                let Edge {
                    top,
                    bottom,
                    winding,
                } = edges[i];
                if top.y <= sample_y && bottom.y > sample_y {
                    let t = (sample_y - top.y) / (bottom.y - top.y);
                    crossings.push((top.x + t * (bottom.x - top.x) - x0 as f32, winding));
                }
            }
            crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut winding = 0;
            for pair in crossings.windows(2) {
                winding += pair[0].1;
                let inside = if even_odd {
                    winding & 1 != 0
                } else {
                    winding != 0
                };
                if !inside {
                    continue;
                }
                let start = pair[0].0.clamp(0.0, width as f32);
                let end = pair[1].0.clamp(0.0, width as f32);
                if end <= start {
                    continue;
                }
                let (first, last) = (start as usize, (end.ceil() as usize).max(1) - 1);
                for (x, value) in row.iter_mut().enumerate().take(last + 1).skip(first) {
                    let covered = end.min((x + 1) as f32) - start.max(x as f32);
                    *value += covered / SUBSAMPLES as f32;
                }
            }
        }
    }
    for value in &mut values {
        *value = value.min(1.0);
    }
    Coverage {
        x: x0,
        y: y0,
        width,
        height,
        values,
    }
}

// === CGContext ===

/// Parts of the graphics state that touchHLE's `CGContext` doesn't have.
#[derive(Clone)]
pub struct ContextExtras {
    path: Path,
    stroke_color: (CGFloat, CGFloat, CGFloat, CGFloat),
    line_width: CGFloat,
    style: StrokeStyle,
    alpha: CGFloat,
    pub clip: Option<Rc<Coverage>>,
}
impl Default for ContextExtras {
    fn default() -> Self {
        ContextExtras {
            path: Default::default(),
            stroke_color: (0.0, 0.0, 0.0, 1.0),
            line_width: 1.0,
            style: StrokeStyle { cap: 0, join: 0 },
            alpha: 1.0,
            clip: None,
        }
    }
}

fn draw_coverage(
    env: &mut Environment,
    context: CGContextRef,
    polygons: &[Polyline],
    even_odd: bool,
    stroke_color: Option<(CGFloat, CGFloat, CGFloat, CGFloat)>,
) {
    let alpha = context_extras(env, context).alpha;
    let mut drawer = CGBitmapContextDrawer::new(&env.objc, &mut env.mem, context);
    if let Some(color) = stroke_color {
        drawer.set_rgb_fill_color(color);
    }
    let (r, g, b, a) = drawer.rgb_fill_color();
    let coverage = rasterize(polygons, (drawer.width(), drawer.height()), even_odd);
    for y in coverage.y..coverage.y + coverage.height {
        for x in coverage.x..coverage.x + coverage.width {
            let value = coverage.at(x, y) * alpha;
            if value > 0.0 {
                let color = (r * value, g * value, b * value, a * value);
                drawer.put_pixel((x, y), color, /* blend: */ true);
            }
        }
    }
}

pub fn fill_path(env: &mut Environment, context: CGContextRef, path: &Path, even_odd: bool) {
    if context == nil || path.is_empty() {
        return;
    }
    let ctm = crate::frameworks::core_graphics::cg_context::CGContextGetCTM(env, context);
    let polygons = path.transformed(ctm).flatten();
    draw_coverage(env, context, &polygons, even_odd, None)
}

fn stroke_path(
    env: &mut Environment,
    context: CGContextRef,
    path: &Path,
    line_width: CGFloat,
    style: StrokeStyle,
) {
    if context == nil || path.is_empty() {
        return;
    }
    let ctm = crate::frameworks::core_graphics::cg_context::CGContextGetCTM(env, context);
    let scale = (ctm.a * ctm.d - ctm.b * ctm.c).abs().sqrt();
    // Anything thinner than a pixel should still be visible.
    let width = (line_width * scale).max(1.0);
    let outline = stroke_outline(&path.transformed(ctm).flatten(), width, style);
    let color = context_extras(env, context).stroke_color;
    draw_coverage(env, context, &outline, /* even_odd: */ false, Some(color))
}

fn clip_to_path(env: &mut Environment, context: CGContextRef, path: &Path, even_odd: bool) {
    if context == nil {
        return;
    }
    let ctm = crate::frameworks::core_graphics::cg_context::CGContextGetCTM(env, context);
    let size = {
        let drawer = CGBitmapContextDrawer::new(&env.objc, &mut env.mem, context);
        (drawer.width(), drawer.height())
    };
    let mut coverage = rasterize(&path.transformed(ctm).flatten(), size, even_odd);
    let extras = context_extras_mut(env, context);
    if let Some(old) = &extras.clip {
        for y in 0..coverage.height {
            for x in 0..coverage.width {
                let old = old.at(x + coverage.x, y + coverage.y);
                coverage.values[(y * coverage.width + x) as usize] *= old;
            }
        }
    }
    extras.clip = Some(Rc::new(coverage));
}

pub fn clip_to_rect(env: &mut Environment, context: CGContextRef, rect: CGRect) {
    let mut path = Path::default();
    path.add_rect(rect);
    clip_to_path(env, context, &path, false)
}

fn CGContextBeginPath(env: &mut Environment, context: CGContextRef) {
    context_extras_mut(env, context).path = Path::default();
}
fn CGContextClosePath(env: &mut Environment, context: CGContextRef) {
    context_extras_mut(env, context).path.close()
}
fn CGContextMoveToPoint(env: &mut Environment, context: CGContextRef, x: CGFloat, y: CGFloat) {
    context_extras_mut(env, context).path.move_to(pt(x, y))
}
fn CGContextAddLineToPoint(env: &mut Environment, context: CGContextRef, x: CGFloat, y: CGFloat) {
    context_extras_mut(env, context).path.line_to(pt(x, y))
}
fn CGContextAddCurveToPoint(
    env: &mut Environment,
    context: CGContextRef,
    x1: CGFloat,
    y1: CGFloat,
    x2: CGFloat,
    y2: CGFloat,
    x: CGFloat,
    y: CGFloat,
) {
    let element = Element::Cubic(pt(x1, y1), pt(x2, y2), pt(x, y));
    context_extras_mut(env, context).path.elements.push(element)
}
fn CGContextAddQuadCurveToPoint(
    env: &mut Environment,
    context: CGContextRef,
    cx: CGFloat,
    cy: CGFloat,
    x: CGFloat,
    y: CGFloat,
) {
    let element = Element::Quad(pt(cx, cy), pt(x, y));
    context_extras_mut(env, context).path.elements.push(element)
}
fn CGContextAddArc(
    env: &mut Environment,
    context: CGContextRef,
    x: CGFloat,
    y: CGFloat,
    radius: CGFloat,
    start: CGFloat,
    end: CGFloat,
    clockwise: i32,
) {
    let path = &mut context_extras_mut(env, context).path;
    path.add_arc(pt(x, y), radius, start, end, clockwise != 0)
}
fn CGContextAddArcToPoint(
    env: &mut Environment,
    context: CGContextRef,
    x1: CGFloat,
    y1: CGFloat,
    x2: CGFloat,
    y2: CGFloat,
    radius: CGFloat,
) {
    let path = &mut context_extras_mut(env, context).path;
    path.add_arc_to_point(pt(x1, y1), pt(x2, y2), radius)
}
fn CGContextAddRect(env: &mut Environment, context: CGContextRef, rect: CGRect) {
    context_extras_mut(env, context).path.add_rect(rect)
}
fn CGContextAddEllipseInRect(env: &mut Environment, context: CGContextRef, rect: CGRect) {
    context_extras_mut(env, context).path.add_ellipse(rect)
}
fn CGContextAddPath(env: &mut Environment, context: CGContextRef, path: CGPathRef) {
    let path = path_of(env, path).clone();
    context_extras_mut(env, context).path.append(&path)
}
fn take_path(env: &mut Environment, context: CGContextRef) -> Path {
    std::mem::take(&mut context_extras_mut(env, context).path)
}
fn CGContextFillPath(env: &mut Environment, context: CGContextRef) {
    let path = take_path(env, context);
    fill_path(env, context, &path, false)
}
fn CGContextEOFillPath(env: &mut Environment, context: CGContextRef) {
    let path = take_path(env, context);
    fill_path(env, context, &path, true)
}
fn stroke_with_context_style(env: &mut Environment, context: CGContextRef, path: &Path) {
    let &ContextExtras {
        line_width, style, ..
    } = context_extras(env, context);
    stroke_path(env, context, path, line_width, style)
}
fn CGContextStrokePath(env: &mut Environment, context: CGContextRef) {
    let path = take_path(env, context);
    stroke_with_context_style(env, context, &path)
}
fn CGContextDrawPath(env: &mut Environment, context: CGContextRef, mode: i32) {
    let path = take_path(env, context);
    // Fill, EOFill, Stroke, FillStroke, EOFillStroke
    if mode != 2 {
        fill_path(env, context, &path, mode == 1 || mode == 4);
    }
    if mode >= 2 {
        stroke_with_context_style(env, context, &path);
    }
}
fn CGContextFillEllipseInRect(env: &mut Environment, context: CGContextRef, rect: CGRect) {
    let mut path = Path::default();
    path.add_ellipse(rect);
    fill_path(env, context, &path, false)
}
fn CGContextStrokeEllipseInRect(env: &mut Environment, context: CGContextRef, rect: CGRect) {
    let mut path = Path::default();
    path.add_ellipse(rect);
    stroke_with_context_style(env, context, &path)
}
fn CGContextStrokeRect(env: &mut Environment, context: CGContextRef, rect: CGRect) {
    let mut path = Path::default();
    path.add_rect(rect);
    stroke_with_context_style(env, context, &path)
}
fn CGContextStrokeRectWithWidth(
    env: &mut Environment,
    context: CGContextRef,
    rect: CGRect,
    width: CGFloat,
) {
    let mut path = Path::default();
    path.add_rect(rect);
    let style = context_extras(env, context).style;
    stroke_path(env, context, &path, width, style)
}
fn CGContextStrokeLineSegments(
    env: &mut Environment,
    context: CGContextRef,
    points: ConstPtr<CGPoint>,
    count: GuestUSize,
) {
    let mut path = Path::default();
    for i in 0..count / 2 {
        path.move_to(env.mem.read(points + i * 2));
        path.line_to(env.mem.read(points + i * 2 + 1));
    }
    stroke_with_context_style(env, context, &path)
}
fn CGContextClip(env: &mut Environment, context: CGContextRef) {
    let path = take_path(env, context);
    clip_to_path(env, context, &path, false)
}
fn CGContextEOClip(env: &mut Environment, context: CGContextRef) {
    let path = take_path(env, context);
    clip_to_path(env, context, &path, true)
}
fn CGContextIsPathEmpty(env: &mut Environment, context: CGContextRef) -> bool {
    context_extras(env, context).path.is_empty()
}
fn CGContextSetLineWidth(env: &mut Environment, context: CGContextRef, width: CGFloat) {
    context_extras_mut(env, context).line_width = width;
}
fn CGContextSetLineCap(env: &mut Environment, context: CGContextRef, cap: i32) {
    context_extras_mut(env, context).style.cap = cap;
}
fn CGContextSetLineJoin(env: &mut Environment, context: CGContextRef, join: i32) {
    context_extras_mut(env, context).style.join = join;
}
fn CGContextSetAlpha(env: &mut Environment, context: CGContextRef, alpha: CGFloat) {
    context_extras_mut(env, context).alpha = alpha.clamp(0.0, 1.0);
}
fn CGContextSetStrokeColorWithColor(
    env: &mut Environment,
    context: CGContextRef,
    color: CGColorRef,
) {
    let color = cg_color::to_rgba(&env.objc, color);
    context_extras_mut(env, context).stroke_color = color;
}
fn CGContextSetRGBStrokeColor(
    env: &mut Environment,
    context: CGContextRef,
    r: CGFloat,
    g: CGFloat,
    b: CGFloat,
    a: CGFloat,
) {
    context_extras_mut(env, context).stroke_color = (r, g, b, a);
}
fn CGContextSetGrayStrokeColor(
    env: &mut Environment,
    context: CGContextRef,
    gray: CGFloat,
    a: CGFloat,
) {
    context_extras_mut(env, context).stroke_color = (gray, gray, gray, a);
}
fn CGContextSetShouldAntialias(_env: &mut Environment, _context: CGContextRef, _should: bool) {}
fn CGContextSetMiterLimit(_env: &mut Environment, _context: CGContextRef, _limit: CGFloat) {}

// === CGPath ===

pub type CGPathRef = id;
type TransformPtr = ConstPtr<CGAffineTransform>;

struct CGPathHostObject {
    path: Path,
}
impl HostObject for CGPathHostObject {}

fn path_of(env: &Environment, path: CGPathRef) -> &Path {
    &env.objc.borrow::<CGPathHostObject>(path).path
}
fn path_of_mut(env: &mut Environment, path: CGPathRef) -> &mut Path {
    &mut env.objc.borrow_mut::<CGPathHostObject>(path).path
}
fn new_path(env: &mut Environment, path: Path) -> CGPathRef {
    let class = env.objc.get_known_class("_ipasim_CGPath", &mut env.mem);
    env.objc
        .alloc_object(class, Box::new(CGPathHostObject { path }), &mut env.mem)
}
/// Modify a path, applying an optional transform to the parts that get added.
fn add_to_path<F: FnOnce(&mut Path)>(
    env: &mut Environment,
    path: CGPathRef,
    transform: TransformPtr,
    f: F,
) {
    if transform.is_null() {
        return f(path_of_mut(env, path));
    }
    let transform = env.mem.read(transform);
    if !transform.is_identity() {
        let path = path_of_mut(env, path);
        let old_len = path.elements.len();
        // Arcs need to know the current point, in the right space.
        let mut tmp = path.transformed(transform.invert());
        f(&mut tmp);
        let new = tmp.transformed(transform);
        path.elements.extend_from_slice(&new.elements[old_len..]);
    } else {
        f(path_of_mut(env, path))
    }
}

fn CGPathCreateMutable(env: &mut Environment) -> CGPathRef {
    new_path(env, Path::default())
}
fn CGPathCreateCopy(env: &mut Environment, path: CGPathRef) -> CGPathRef {
    let path = path_of(env, path).clone();
    new_path(env, path)
}
fn CGPathCreateWithRect(env: &mut Environment, rect: CGRect, t: TransformPtr) -> CGPathRef {
    let path = new_path(env, Path::default());
    add_to_path(env, path, t, |path| path.add_rect(rect));
    path
}
fn CGPathCreateWithEllipseInRect(
    env: &mut Environment,
    rect: CGRect,
    t: TransformPtr,
) -> CGPathRef {
    let path = new_path(env, Path::default());
    add_to_path(env, path, t, |path| path.add_ellipse(rect));
    path
}
fn CGPathRetain(env: &mut Environment, path: CGPathRef) -> CGPathRef {
    retain(env, path)
}
fn CGPathRelease(env: &mut Environment, path: CGPathRef) {
    release(env, path)
}
fn CGPathMoveToPoint(
    env: &mut Environment,
    path: CGPathRef,
    t: TransformPtr,
    x: CGFloat,
    y: CGFloat,
) {
    add_to_path(env, path, t, |path| path.move_to(pt(x, y)))
}
fn CGPathAddLineToPoint(
    env: &mut Environment,
    path: CGPathRef,
    t: TransformPtr,
    x: CGFloat,
    y: CGFloat,
) {
    add_to_path(env, path, t, |path| path.line_to(pt(x, y)))
}
fn CGPathAddQuadCurveToPoint(
    env: &mut Environment,
    path: CGPathRef,
    t: TransformPtr,
    cx: CGFloat,
    cy: CGFloat,
    x: CGFloat,
    y: CGFloat,
) {
    let element = Element::Quad(pt(cx, cy), pt(x, y));
    add_to_path(env, path, t, |path| path.elements.push(element))
}
fn CGPathAddCurveToPoint(
    env: &mut Environment,
    path: CGPathRef,
    t: TransformPtr,
    x1: CGFloat,
    y1: CGFloat,
    x2: CGFloat,
    y2: CGFloat,
    x: CGFloat,
    y: CGFloat,
) {
    let element = Element::Cubic(pt(x1, y1), pt(x2, y2), pt(x, y));
    add_to_path(env, path, t, |path| path.elements.push(element))
}
fn CGPathAddArc(
    env: &mut Environment,
    path: CGPathRef,
    t: TransformPtr,
    x: CGFloat,
    y: CGFloat,
    radius: CGFloat,
    start: CGFloat,
    end: CGFloat,
    clockwise: bool,
) {
    add_to_path(env, path, t, |path| {
        path.add_arc(pt(x, y), radius, start, end, clockwise)
    })
}
fn CGPathAddArcToPoint(
    env: &mut Environment,
    path: CGPathRef,
    t: TransformPtr,
    x1: CGFloat,
    y1: CGFloat,
    x2: CGFloat,
    y2: CGFloat,
    radius: CGFloat,
) {
    add_to_path(env, path, t, |path| {
        path.add_arc_to_point(pt(x1, y1), pt(x2, y2), radius)
    })
}
fn CGPathAddRect(env: &mut Environment, path: CGPathRef, t: TransformPtr, rect: CGRect) {
    add_to_path(env, path, t, |path| path.add_rect(rect))
}
fn CGPathAddEllipseInRect(env: &mut Environment, path: CGPathRef, t: TransformPtr, rect: CGRect) {
    add_to_path(env, path, t, |path| path.add_ellipse(rect))
}
fn CGPathAddPath(env: &mut Environment, path: CGPathRef, t: TransformPtr, other: CGPathRef) {
    let other = path_of(env, other).clone();
    add_to_path(env, path, t, |path| path.append(&other))
}
fn CGPathCloseSubpath(env: &mut Environment, path: CGPathRef) {
    path_of_mut(env, path).close()
}
fn CGPathIsEmpty(env: &mut Environment, path: CGPathRef) -> bool {
    path_of(env, path).is_empty()
}
fn CGPathGetBoundingBox(env: &mut Environment, path: CGPathRef) -> CGRect {
    path_of(env, path).bounding_box()
}
fn CGPathContainsPoint(
    env: &mut Environment,
    path: CGPathRef,
    t: TransformPtr,
    point: CGPoint,
    even_odd: bool,
) -> bool {
    let point = if t.is_null() {
        point
    } else {
        env.mem.read(t).apply_to_point(point)
    };
    path_of(env, path).contains(point, even_odd)
}

// === Image contexts ===

fn UIGraphicsBeginImageContextWithOptions(
    env: &mut Environment,
    size: CGSize,
    _opaque: bool,
    scale: CGFloat,
) {
    // Zero means the screen's scale, which we claim is 1.
    let scale = if scale <= 0.0 { 1.0 } else { scale };
    let width = ((size.width * scale).ceil() as GuestUSize).max(1);
    let height = ((size.height * scale).ceil() as GuestUSize).max(1);
    let color_space = CGColorSpaceCreateDeviceRGB(env);
    let context = CGBitmapContextCreate(
        env,
        Ptr::null(),
        width,
        height,
        8,
        width * 4,
        color_space,
        kCGImageByteOrder32Big | kCGImageAlphaPremultipliedLast,
    );
    release(env, color_space);
    // UIKit's origin is in the top-left corner
    CGContextTranslateCTM(env, context, 0.0, height as f32);
    CGContextScaleCTM(env, context, scale, -scale);
    UIGraphicsPushContext(env, context);
    CGContextRelease(env, context);
}
fn UIGraphicsBeginImageContext(env: &mut Environment, size: CGSize) {
    UIGraphicsBeginImageContextWithOptions(env, size, false, 1.0)
}
fn UIGraphicsGetImageFromCurrentImageContext(env: &mut Environment) -> id {
    let context = UIGraphicsGetCurrentContext(env);
    if context == nil {
        return nil;
    }
    let image = CGBitmapContextCreateImage(env, context);
    let res: id = msg_class![env; UIImage imageWithCGImage:image];
    release(env, image);
    res
}
fn UIGraphicsEndImageContext(env: &mut Environment) {
    UIGraphicsPopContext(env)
}
fn UIRectFill(env: &mut Environment, rect: CGRect) {
    let context = UIGraphicsGetCurrentContext(env);
    let mut path = Path::default();
    path.add_rect(rect);
    fill_path(env, context, &path, false)
}
fn UIRectFrame(env: &mut Environment, rect: CGRect) {
    let context = UIGraphicsGetCurrentContext(env);
    CGContextStrokeRectWithWidth(env, context, rect, 1.0)
}

// === UIBezierPath ===

struct UIBezierPathHostObject {
    path: Path,
    line_width: CGFloat,
    style: StrokeStyle,
    even_odd: bool,
}
impl HostObject for UIBezierPathHostObject {}

fn new_bezier_path(env: &mut Environment, path: Path) -> id {
    let res: id = msg_class![env; UIBezierPath new];
    env.objc.borrow_mut::<UIBezierPathHostObject>(res).path = path;
    autorelease(env, res)
}
fn bezier(env: &mut Environment, this: id) -> &mut UIBezierPathHostObject {
    env.objc.borrow_mut(this)
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation _ipasim_CGPath: NSObject
@end

@implementation UIBezierPath: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::new(UIBezierPathHostObject {
        path: Path::default(),
        line_width: 1.0,
        style: StrokeStyle { cap: 0, join: 0 },
        even_odd: false,
    });
    env.objc.alloc_object(this, host_object, &mut env.mem)
}
+ (id)bezierPath {
    new_bezier_path(env, Path::default())
}
+ (id)bezierPathWithRect:(CGRect)rect {
    let mut path = Path::default();
    path.add_rect(rect);
    new_bezier_path(env, path)
}
+ (id)bezierPathWithOvalInRect:(CGRect)rect {
    let mut path = Path::default();
    path.add_ellipse(rect);
    new_bezier_path(env, path)
}
+ (id)bezierPathWithRoundedRect:(CGRect)rect cornerRadius:(CGFloat)radius {
    let mut path = Path::default();
    path.add_rounded_rect(rect, [radius; 4]);
    new_bezier_path(env, path)
}
+ (id)bezierPathWithRoundedRect:(CGRect)rect
              byRoundingCorners:(u32)corners
                    cornerRadii:(CGSize)radii {
    let radius = |bit: u32| if corners & (1 << bit) != 0 { radii.width } else { 0.0 };
    let mut path = Path::default();
    path.add_rounded_rect(rect, [radius(0), radius(1), radius(2), radius(3)]);
    new_bezier_path(env, path)
}
+ (id)bezierPathWithArcCenter:(CGPoint)center
                       radius:(CGFloat)radius
                   startAngle:(CGFloat)start
                     endAngle:(CGFloat)end
                    clockwise:(bool)clockwise {
    let mut path = Path::default();
    path.add_arc(center, radius, start, end, !clockwise);
    new_bezier_path(env, path)
}
+ (id)bezierPathWithCGPath:(CGPathRef)path {
    let path = path_of(env, path).clone();
    new_bezier_path(env, path)
}

- (id)copyWithZone:(NSZonePtr)_zone {
    let &mut UIBezierPathHostObject { ref path, line_width, style, even_odd } = bezier(env, this);
    let host_object = UIBezierPathHostObject { path: path.clone(), line_width, style, even_odd };
    let res: id = msg_class![env; UIBezierPath new];
    *bezier(env, res) = host_object;
    res
}

- (())moveToPoint:(CGPoint)p { bezier(env, this).path.move_to(p) }
- (())addLineToPoint:(CGPoint)p { bezier(env, this).path.line_to(p) }
- (())addCurveToPoint:(CGPoint)p controlPoint1:(CGPoint)c1 controlPoint2:(CGPoint)c2 {
    bezier(env, this).path.elements.push(Element::Cubic(c1, c2, p))
}
- (())addQuadCurveToPoint:(CGPoint)p controlPoint:(CGPoint)c {
    bezier(env, this).path.elements.push(Element::Quad(c, p))
}
- (())addArcWithCenter:(CGPoint)center
                radius:(CGFloat)radius
            startAngle:(CGFloat)start
              endAngle:(CGFloat)end
             clockwise:(bool)clockwise {
    bezier(env, this).path.add_arc(center, radius, start, end, !clockwise)
}
- (())closePath { bezier(env, this).path.close() }
- (())removeAllPoints { bezier(env, this).path = Path::default(); }
- (())appendPath:(id)other {
    let other = bezier(env, other).path.clone();
    bezier(env, this).path.append(&other)
}
- (())applyTransform:(CGAffineTransform)transform {
    let host_obj = bezier(env, this);
    host_obj.path = host_obj.path.transformed(transform);
}

- (())setLineWidth:(CGFloat)width { bezier(env, this).line_width = width; }
- (CGFloat)lineWidth { bezier(env, this).line_width }
- (())setLineCapStyle:(i32)cap { bezier(env, this).style.cap = cap; }
- (())setLineJoinStyle:(i32)join { bezier(env, this).style.join = join; }
- (())setMiterLimit:(CGFloat)_limit {}
- (())setFlatness:(CGFloat)_flatness {}
- (())setUsesEvenOddFillRule:(bool)even_odd { bezier(env, this).even_odd = even_odd; }

- (bool)isEmpty { bezier(env, this).path.is_empty() }
- (CGRect)bounds { bezier(env, this).path.bounding_box() }
- (CGPoint)currentPoint {
    bezier(env, this).path.current_point().unwrap_or(CGPoint { x: 0.0, y: 0.0 })
}
- (bool)containsPoint:(CGPoint)point {
    let host_obj = bezier(env, this);
    host_obj.path.contains(point, host_obj.even_odd)
}
- (CGPathRef)CGPath {
    let path = bezier(env, this).path.clone();
    let path = new_path(env, path);
    autorelease(env, path)
}
- (())setCGPath:(CGPathRef)path {
    let path = path_of(env, path).clone();
    bezier(env, this).path = path;
}

- (())fill {
    let context = UIGraphicsGetCurrentContext(env);
    let host_obj = bezier(env, this);
    let (path, even_odd) = (host_obj.path.clone(), host_obj.even_odd);
    fill_path(env, context, &path, even_odd)
}
- (())stroke {
    let context = UIGraphicsGetCurrentContext(env);
    let &mut UIBezierPathHostObject { ref path, line_width, style, .. } = bezier(env, this);
    let path = path.clone();
    stroke_path(env, context, &path, line_width, style)
}
- (())addClip {
    let context = UIGraphicsGetCurrentContext(env);
    let host_obj = bezier(env, this);
    let (path, even_odd) = (host_obj.path.clone(), host_obj.even_odd);
    clip_to_path(env, context, &path, even_odd)
}

@end

};

pub const EXTENSIONS: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation UIColor: NSObject

- (())setStroke {
    let context = UIGraphicsGetCurrentContext(env);
    if context != nil {
        let color = ui_color::get_rgba(&env.objc, this);
        context_extras_mut(env, context).stroke_color = color;
    }
}
- (())set {
    () = msg![env; this setFill];
    msg![env; this setStroke]
}

@end

};

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(CGContextBeginPath(_)),
    export_c_func!(CGContextClosePath(_)),
    export_c_func!(CGContextMoveToPoint(_, _, _)),
    export_c_func!(CGContextAddLineToPoint(_, _, _)),
    export_c_func!(CGContextAddCurveToPoint(_, _, _, _, _, _, _)),
    export_c_func!(CGContextAddQuadCurveToPoint(_, _, _, _, _)),
    export_c_func!(CGContextAddArc(_, _, _, _, _, _, _)),
    export_c_func!(CGContextAddArcToPoint(_, _, _, _, _, _)),
    export_c_func!(CGContextAddRect(_, _)),
    export_c_func!(CGContextAddEllipseInRect(_, _)),
    export_c_func!(CGContextAddPath(_, _)),
    export_c_func!(CGContextFillPath(_)),
    export_c_func!(CGContextEOFillPath(_)),
    export_c_func!(CGContextStrokePath(_)),
    export_c_func!(CGContextDrawPath(_, _)),
    export_c_func!(CGContextFillEllipseInRect(_, _)),
    export_c_func!(CGContextStrokeEllipseInRect(_, _)),
    export_c_func!(CGContextStrokeRect(_, _)),
    export_c_func!(CGContextStrokeRectWithWidth(_, _, _)),
    export_c_func!(CGContextStrokeLineSegments(_, _, _)),
    export_c_func!(CGContextClip(_)),
    export_c_func!(CGContextEOClip(_)),
    export_c_func!(CGContextIsPathEmpty(_)),
    export_c_func!(CGContextSetLineWidth(_, _)),
    export_c_func!(CGContextSetLineCap(_, _)),
    export_c_func!(CGContextSetLineJoin(_, _)),
    export_c_func!(CGContextSetAlpha(_, _)),
    export_c_func!(CGContextSetStrokeColorWithColor(_, _)),
    export_c_func!(CGContextSetRGBStrokeColor(_, _, _, _, _)),
    export_c_func!(CGContextSetGrayStrokeColor(_, _, _)),
    export_c_func!(CGContextSetShouldAntialias(_, _)),
    export_c_func!(CGContextSetMiterLimit(_, _)),
    export_c_func!(CGPathCreateMutable()),
    export_c_func!(CGPathCreateCopy(_)),
    export_c_func!(CGPathCreateWithRect(_, _)),
    export_c_func!(CGPathCreateWithEllipseInRect(_, _)),
    export_c_func!(CGPathRetain(_)),
    export_c_func!(CGPathRelease(_)),
    export_c_func!(CGPathMoveToPoint(_, _, _, _)),
    export_c_func!(CGPathAddLineToPoint(_, _, _, _)),
    export_c_func!(CGPathAddQuadCurveToPoint(_, _, _, _, _, _)),
    export_c_func!(CGPathAddCurveToPoint(_, _, _, _, _, _, _, _)),
    export_c_func!(CGPathAddArc(_, _, _, _, _, _, _, _)),
    export_c_func!(CGPathAddArcToPoint(_, _, _, _, _, _, _)),
    export_c_func!(CGPathAddRect(_, _, _)),
    export_c_func!(CGPathAddEllipseInRect(_, _, _)),
    export_c_func!(CGPathAddPath(_, _, _)),
    export_c_func!(CGPathCloseSubpath(_)),
    export_c_func!(CGPathIsEmpty(_)),
    export_c_func!(CGPathGetBoundingBox(_)),
    export_c_func!(CGPathContainsPoint(_, _, _, _)),
    export_c_func!(UIGraphicsBeginImageContextWithOptions(_, _, _)),
    export_c_func!(UIGraphicsBeginImageContext(_)),
    export_c_func!(UIGraphicsGetImageFromCurrentImageContext()),
    export_c_func!(UIGraphicsEndImageContext()),
    export_c_func!(UIRectFill(_)),
    export_c_func!(UIRectFrame(_)),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frameworks::core_graphics::cg_affine_transform::CGAffineTransformIdentity;

    fn total(path: &Path, even_odd: bool) -> f32 {
        rasterize(&path.flatten(), (100, 100), even_odd)
            .values
            .iter()
            .sum()
    }
    fn rect(x: f32, y: f32, width: f32, height: f32) -> CGRect {
        CGRect {
            origin: pt(x, y),
            size: CGSize { width, height },
        }
    }

    #[test]
    fn coverage_matches_area() {
        let mut path = Path::default();
        path.add_rect(rect(10.5, 10.0, 20.25, 30.0));
        assert!((total(&path, false) - 20.25 * 30.0).abs() < 0.1);

        let mut path = Path::default();
        path.add_ellipse(rect(10.0, 10.0, 60.0, 60.0));
        assert!((total(&path, false) - PI * 900.0).abs() < 8.0);

        // A hole, but only with the even-odd rule
        path.add_ellipse(rect(20.0, 20.0, 40.0, 40.0));
        assert!((total(&path, false) - PI * 900.0).abs() < 8.0);
        assert!((total(&path, true) - PI * (900.0 - 400.0)).abs() < 8.0);
    }

    #[test]
    fn stroke_covers_line() {
        let mut path = Path::default();
        path.move_to(pt(10.0, 50.0));
        path.line_to(pt(60.0, 50.0));
        let style = StrokeStyle { cap: 0, join: 0 };
        let outline = stroke_outline(&path.flatten(), 4.0, style);
        let sum: f32 = rasterize(&outline, (100, 100), false).values.iter().sum();
        assert!((sum - 200.0).abs() < 0.5);

        // Mitered rectangle outline
        let mut path = Path::default();
        path.add_rect(rect(20.0, 20.0, 40.0, 40.0));
        let outline = stroke_outline(&path.flatten(), 4.0, style);
        let sum: f32 = rasterize(&outline, (100, 100), false).values.iter().sum();
        assert!((sum - (44.0 * 44.0 - 36.0 * 36.0)).abs() < 1.0);
    }

    #[test]
    fn contains() {
        let mut path = Path::default();
        path.add_arc(pt(50.0, 50.0), 20.0, 0.0, TAU, false);
        assert!(path.contains(pt(50.0, 50.0), false));
        assert!(!path.contains(pt(75.0, 50.0), false));
        assert!(CGAffineTransformIdentity.is_identity());
    }
}
