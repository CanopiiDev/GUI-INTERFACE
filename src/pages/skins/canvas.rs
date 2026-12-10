//! Drawing the skin: the flat 2D texture and the 3D player, plus mapping
//! the pointer to a texel on either.

use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, TextureId, pos2, vec2};
use image::RgbaImage;

use crate::skin::layout::{Face, Model, SKIN, cuboids, texel_at};
use crate::skin::select::{self, Selection};
use crate::skin::view3d::{self, Camera, Visibility};
use crate::theme::Theme;

/// The square the 64×64 texture fills inside `area` (centred, whole
/// texels).
pub fn texture_rect(area: Rect) -> Rect {
    let side = area.width().min(area.height()) - 16.0;
    let cell = (side / SKIN as f32).floor().max(1.0);
    Rect::from_center_size(area.center(), egui::Vec2::splat(cell * SKIN as f32))
}

/// The 2D view's zoom and pan (1 = the texture fits the view).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View2d {
    pub zoom: f32,
    /// How far the texture is moved from the middle (points).
    pub pan: egui::Vec2,
    /// The zoom being eased toward, and the point that stays put.
    target: f32,
    anchor: egui::Vec2,
}

impl Default for View2d {
    fn default() -> Self {
        View2d {
            zoom: 1.0,
            pan: egui::Vec2::ZERO,
            target: 1.0,
            anchor: egui::Vec2::ZERO,
        }
    }
}

impl View2d {
    /// Starts easing the zoom by `factor`, keeping the point `anchor`
    /// (from the view's middle, e.g. under the pointer) in place.
    pub fn zoom_toward(&mut self, factor: f32, anchor: egui::Vec2) {
        self.target = (self.target * factor).clamp(1.0, view3d::ZOOM_MAX);
        self.anchor = anchor;
    }

    /// Moves the zoom one frame; `true` while it is still moving.
    pub fn step(&mut self, dt: f32) -> bool {
        view3d::ease_zoom(&mut self.zoom, &mut self.pan, self.target, self.anchor, dt)
    }

    /// Moves the texture by `delta` points.
    pub fn pan_by(&mut self, delta: egui::Vec2) {
        self.pan += delta;
    }
}

/// Where the texture is drawn in `area` with `view`'s zoom and pan.
pub fn texture_rect_in(area: Rect, view: &View2d) -> Rect {
    let fit = texture_rect(area);
    if *view == View2d::default() {
        return fit;
    }
    Rect::from_center_size(area.center() + view.pan, fit.size() * view.zoom)
}

/// The texel under `pos` in the 2D view (inside `tex_rect`), if any.
pub fn texel_2d(tex_rect: Rect, pos: Pos2) -> Option<(u32, u32)> {
    if !tex_rect.contains(pos) {
        return None;
    }
    let cell = tex_rect.width() / SKIN as f32;
    let x = ((pos.x - tex_rect.min.x) / cell).floor() as u32;
    let y = ((pos.y - tex_rect.min.y) / cell).floor() as u32;
    (x < SKIN && y < SKIN).then_some((x, y))
}

/// The texels inside the lasso `points` drawn on the 2D view of
/// `tex_rect`.
pub fn lasso_2d(model: Model, tex_rect: Rect, points: &[Pos2]) -> Selection {
    let cell = tex_rect.width() / SKIN as f32;
    let poly: Vec<(f32, f32)> = points
        .iter()
        .map(|p| ((p.x - tex_rect.min.x) / cell, (p.y - tex_rect.min.y) / cell))
        .collect();
    select::in_polygon(model, &poly)
}

/// The tint over selected texels.
const SELECTED: Color32 = Color32::from_rgba_premultiplied(40, 70, 115, 110);

/// Shows the selection in the 2D view: a tint, and a line round its edge.
pub fn paint_selection_2d(painter: &egui::Painter, tex_rect: Rect, sel: &Selection) {
    let cell = tex_rect.width() / SKIN as f32;
    let line = Stroke::new(1.5, Color32::WHITE);
    for (x, y) in sel.texels() {
        let r = Rect::from_min_size(
            tex_rect.min + vec2(x as f32, y as f32) * cell,
            egui::Vec2::splat(cell),
        );
        painter.rect_filled(r, 0.0, SELECTED);
        // An edge where the neighbour isn't selected.
        let out = |dx: i32, dy: i32| {
            let (nx, ny) = (x as i32 + dx, y as i32 + dy);
            nx < 0 || ny < 0 || !sel.contains(nx as u32, ny as u32)
        };
        if out(-1, 0) {
            painter.line_segment([r.left_top(), r.left_bottom()], line);
        }
        if out(1, 0) {
            painter.line_segment([r.right_top(), r.right_bottom()], line);
        }
        if out(0, -1) {
            painter.line_segment([r.left_top(), r.right_top()], line);
        }
        if out(0, 1) {
            painter.line_segment([r.left_bottom(), r.right_bottom()], line);
        }
    }
}

/// Shows the selection on the 3D player (where the camera sees it).
pub fn paint_selection_3d(
    painter: &egui::Painter,
    rect: Rect,
    model: Model,
    cam: &Camera,
    vis: &Visibility,
    sel: &Selection,
) {
    let faces = view3d::visible_faces(model, cam, vis);
    for xy in sel.texels() {
        if let Some(q) = texel_quad(model, cam, rect, &faces, xy) {
            painter.add(Shape::convex_polygon(q.to_vec(), SELECTED, Stroke::NONE));
        }
    }
}

/// The lasso being drawn.
pub fn paint_lasso(painter: &egui::Painter, points: &[Pos2]) {
    if points.len() > 1 {
        let mut closed = points.to_vec();
        closed.push(points[0]);
        painter.add(Shape::line(closed, Stroke::new(1.5, Color32::WHITE)));
    }
}

/// Draws the 2D texture view: a checkerboard behind see-through texels,
/// the skin, its face outlines, an optional texel grid and the hovered
/// texel.
pub fn paint_2d(
    painter: &egui::Painter,
    theme: &Theme,
    tex: TextureId,
    tex_rect: Rect,
    model: Model,
    grid: bool,
    hover: Option<(u32, u32)>,
) {
    let cell = tex_rect.width() / SKIN as f32;
    // Checkerboard (one square per 4 texels) where the skin is see-through.
    let (a, b) = (theme::mix_dark(theme, 0.10), theme::mix_dark(theme, 0.16));
    for j in 0..16 {
        for i in 0..16 {
            let r = Rect::from_min_size(
                tex_rect.min + vec2(i as f32, j as f32) * cell * 4.0,
                egui::Vec2::splat(cell * 4.0),
            );
            painter.rect_filled(r, 0.0, if (i + j) % 2 == 0 { a } else { b });
        }
    }
    painter.image(
        tex,
        tex_rect,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    let at = |x: u32, y: u32| tex_rect.min + vec2(x as f32, y as f32) * cell;
    if grid && cell >= 6.0 {
        let line = Stroke::new(1.0, Color32::from_black_alpha(40));
        for k in 1..SKIN {
            painter.line_segment([at(k, 0), at(k, SKIN)], line);
            painter.line_segment([at(0, k), at(SKIN, k)], line);
        }
    }
    // Face outlines: base layer solid, overlay faint.
    for c in cuboids(model) {
        let alpha = if c.overlay { 70 } else { 130 };
        let stroke = Stroke::new(1.0, Color32::from_white_alpha(alpha));
        for face in Face::ALL {
            let r = c.face_rect(face);
            let rect = Rect::from_min_max(at(r.x, r.y), at(r.x + r.w, r.y + r.h));
            painter.rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Inside);
        }
    }
    if let Some((x, y)) = hover {
        let r = Rect::from_min_max(at(x, y), at(x + 1, y + 1));
        painter.rect_stroke(
            r,
            0.0,
            Stroke::new(2.0, theme.accent.0),
            egui::StrokeKind::Outside,
        );
    }
}

/// The background behind a view in a side panel: the main area's colour,
/// so it reads as the same kind of canvas as the big viewport.
pub fn view_fill(theme: &Theme) -> Color32 {
    theme.main_color()
}

/// How far the floor grid reaches from the middle, in skin pixels.
pub const FLOOR: f32 = 24.0;

/// The floor grid under the player's feet (y = 0), in model space: one
/// line every 4 pixels, like Blockbench's floor. `true` marks the two
/// lines through the middle (the x and z axes).
pub fn floor_grid() -> Vec<([f32; 3], [f32; 3], bool)> {
    let mut lines = Vec::new();
    let mut k = -FLOOR;
    while k <= FLOOR {
        let axis = k == 0.0;
        lines.push(([-FLOOR, 0.0, k], [FLOOR, 0.0, k], axis));
        lines.push(([k, 0.0, -FLOOR], [k, 0.0, FLOOR], axis));
        k += 4.0;
    }
    lines
}

/// Draws the floor grid (before the player, so the player stays on top).
pub fn paint_floor(painter: &egui::Painter, theme: &Theme, rect: Rect, cam: &Camera) {
    let faint = Stroke::new(1.0, theme::with_alpha(theme.text.0, 22));
    for (a, b, axis) in floor_grid() {
        let stroke = if !axis {
            faint
        } else if a[2] == 0.0 {
            // The x axis in red, the z axis in blue, as Blockbench does.
            Stroke::new(1.5, Color32::from_rgb(200, 70, 70).gamma_multiply(0.8))
        } else {
            Stroke::new(1.5, Color32::from_rgb(70, 110, 220).gamma_multiply(0.8))
        };
        painter.line_segment(
            [view3d::project(cam, rect, a), view3d::project(cam, rect, b)],
            stroke,
        );
    }
}

/// Draws the 3D player and, if `hover` is a model texel, its outline.
#[allow(clippy::too_many_arguments)]
pub fn paint_3d(
    painter: &egui::Painter,
    theme: &Theme,
    tex: TextureId,
    rect: Rect,
    model: Model,
    cam: &Camera,
    vis: &Visibility,
    light: view3d::Lighting,
    hover: Option<(u32, u32)>,
) {
    painter.add(Shape::mesh(view3d::mesh(model, tex, rect, cam, vis, light)));
    // Only outline a texel on a face the camera can see: one hovered in
    // the 2D view may sit on the far side of the player.
    let faces = view3d::visible_faces(model, cam, vis);
    if let Some(corners) = hover.and_then(|xy| texel_quad(model, cam, rect, &faces, xy)) {
        painter.add(Shape::closed_line(
            corners.to_vec(),
            Stroke::new(2.0, theme.accent.0),
        ));
    }
}

/// The screen corners of texel `xy` on the 3D player, if it lies on one of
/// the `faces` the camera sees.
fn texel_quad(
    model: Model,
    cam: &Camera,
    rect: Rect,
    faces: &[(usize, Face)],
    (x, y): (u32, u32),
) -> Option<[Pos2; 4]> {
    let t = texel_at(model, x, y)?;
    if !faces.contains(&(t.cuboid, t.face)) {
        return None;
    }
    let c = cuboids(model)[t.cuboid];
    let (u, v) = (t.u as f32, t.v as f32);
    Some(
        [(u, v), (u + 1.0, v), (u + 1.0, v + 1.0), (u, v + 1.0)]
            .map(|(fu, fv)| view3d::project(cam, rect, c.face_point(t.face, fu, fv))),
    )
}

/// The colour that marks the area picked for Auto-shade's ↑ / ↓.
fn mark_color(theme: &Theme) -> Color32 {
    theme.accent.0.gamma_multiply(0.45)
}

/// Marks `texels` in the 2D view.
pub fn paint_marked_2d(
    painter: &egui::Painter,
    theme: &Theme,
    tex_rect: Rect,
    texels: &[(u32, u32)],
) {
    let cell = tex_rect.width() / SKIN as f32;
    for &(x, y) in texels {
        let r = Rect::from_min_size(
            tex_rect.min + vec2(x as f32, y as f32) * cell,
            egui::Vec2::splat(cell),
        );
        painter.rect_filled(r, 0.0, mark_color(theme));
    }
}

/// Marks `texels` on the 3D player (where the camera sees them).
#[allow(clippy::too_many_arguments)]
pub fn paint_marked_3d(
    painter: &egui::Painter,
    theme: &Theme,
    rect: Rect,
    model: Model,
    cam: &Camera,
    vis: &Visibility,
    texels: &[(u32, u32)],
) {
    let faces = view3d::visible_faces(model, cam, vis);
    for &xy in texels {
        if let Some(q) = texel_quad(model, cam, rect, &faces, xy) {
            painter.add(Shape::convex_polygon(
                q.to_vec(),
                mark_color(theme),
                Stroke::NONE,
            ));
        }
    }
}

/// The Auto-shade sun: a handle on a circle around the player, with a
/// faint line to the middle.
pub fn paint_sun(painter: &egui::Painter, theme: &Theme, rect: Rect, cam: &Camera, sun: [f32; 3]) {
    let at = view3d::sun_to_screen(cam, rect, sun);
    let warm = Color32::from_rgb(255, 205, 80);
    painter.line_segment(
        [rect.center(), at],
        Stroke::new(1.0, warm.gamma_multiply(0.5)),
    );
    painter.circle_filled(at, SUN_HANDLE, warm);
    painter.circle_stroke(
        at,
        SUN_HANDLE,
        Stroke::new(2.0, theme.text.0.gamma_multiply(0.6)),
    );
}

/// The sun handle's radius.
pub const SUN_HANDLE: f32 = 10.0;

/// The texel under `pos` on the 3D player.
pub fn texel_3d(
    model: Model,
    skin: &RgbaImage,
    rect: Rect,
    cam: &Camera,
    vis: &Visibility,
    pos: Pos2,
) -> Option<(u32, u32)> {
    view3d::pick(model, skin, rect, cam, vis, pos)
}

/// The skin as the 3D view shows it: base texels that are (partly)
/// see-through sit on a faint chequered "ghost", so an empty or unfinished
/// skin still shows the player's shape to paint on. Overlay texels keep
/// their transparency.
pub fn ghosted(img: &RgbaImage, model: Model) -> RgbaImage {
    let boxes = cuboids(model);
    let mut out = img.clone();
    for (x, y, p) in out.enumerate_pixels_mut() {
        let Some(t) = texel_at(model, x, y) else {
            continue;
        };
        if boxes[t.cuboid].overlay || p[3] == 255 {
            continue;
        }
        let g: f32 = if (x + y) % 2 == 0 { 92.0 } else { 104.0 };
        let a = p[3] as f32 / 255.0;
        let mix = |c: u8| (c as f32 * a + g * (1.0 - a)).round() as u8;
        *p = image::Rgba([mix(p[0]), mix(p[1]), mix(p[2]), 255]);
    }
    out
}

/// Small colour helpers for the canvas background.
mod theme {
    use super::*;

    /// The theme's main colour mixed `t` of the way toward its text colour.
    pub fn mix_dark(theme: &Theme, t: f32) -> Color32 {
        crate::theme::mix(theme.main_color(), theme.text.0, t)
    }

    /// `c` with alpha `a`.
    pub fn with_alpha(c: Color32, a: u8) -> Color32 {
        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_2d_keeps_texel_under_pointer() {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(500.0, 400.0));
        let mut view = View2d::default();
        assert_eq!(texture_rect_in(area, &view), texture_rect(area), "1 = fit");
        let pointer = pos2(310.0, 143.0); // mid-texel, not on a boundary
        let before = texel_2d(texture_rect_in(area, &view), pointer);
        view.zoom_toward(4.0, pointer - area.center());
        while view.step(1.0 / 60.0) {}
        let after = texel_2d(texture_rect_in(area, &view), pointer);
        assert_eq!(before, after);
        assert!(
            (texture_rect_in(area, &view).width() - texture_rect(area).width() * 4.0).abs() < 0.5
        );
        view.pan_by(vec2(12.0, 0.0));
        assert_eq!(
            texture_rect_in(area, &view).min.x,
            texture_rect_in(
                area,
                &View2d {
                    pan: view.pan - vec2(12.0, 0.0),
                    ..view
                }
            )
            .min
            .x + 12.0
        );
    }

    #[test]
    fn lasso_2d_works_in_texels() {
        // 4 screen points per texel.
        let tex = Rect::from_min_size(pos2(100.0, 50.0), vec2(256.0, 256.0));
        let at = |x: f32, y: f32| pos2(100.0 + x * 4.0, 50.0 + y * 4.0);
        let sel = lasso_2d(
            Model::Classic,
            tex,
            &[at(8.0, 8.0), at(10.0, 8.0), at(10.0, 10.0), at(8.0, 10.0)],
        );
        assert_eq!(sel.texels(), vec![(8, 8), (9, 8), (8, 9), (9, 9)]);
    }

    #[test]
    fn floor_grid_lies_under_the_feet() {
        let lines = floor_grid();
        assert!(!lines.is_empty());
        assert!(lines.iter().all(|(a, b, _)| a[1] == 0.0 && b[1] == 0.0));
        let ext = lines
            .iter()
            .flat_map(|(a, b, _)| [a[0].abs(), a[2].abs(), b[0].abs(), b[2].abs()])
            .fold(0.0f32, f32::max);
        assert_eq!(ext, FLOOR);
        // The two axis lines run through the middle, under the player.
        let axes: Vec<_> = lines.iter().filter(|l| l.2).collect();
        assert_eq!(axes.len(), 2);
        assert!(axes.iter().any(|(a, b, _)| a[2] == 0.0 && b[2] == 0.0));
        assert!(axes.iter().any(|(a, b, _)| a[0] == 0.0 && b[0] == 0.0));
    }

    #[test]
    fn ghost_fills_empty_base_only() {
        let mut img = RgbaImage::new(SKIN, SKIN);
        img.put_pixel(9, 9, image::Rgba([200, 10, 10, 255]));
        let g = ghosted(&img, Model::Classic);
        assert_eq!(
            g.get_pixel(9, 9),
            &image::Rgba([200, 10, 10, 255]),
            "painted stays"
        );
        assert_eq!(g.get_pixel(10, 9)[3], 255, "empty base gets the ghost");
        assert_eq!(g.get_pixel(41, 9)[3], 0, "empty hat stays see-through");
        assert_eq!(g.get_pixel(1, 1)[3], 0, "unused area stays empty");
    }

    #[test]
    fn texel_2d_maps_corners() {
        let r = texture_rect(Rect::from_min_size(pos2(0.0, 0.0), vec2(656.0, 700.0)));
        assert_eq!(r.width(), 640.0);
        assert_eq!(texel_2d(r, r.min + vec2(0.5, 0.5)), Some((0, 0)));
        assert_eq!(texel_2d(r, r.max - vec2(0.5, 0.5)), Some((63, 63)));
        assert_eq!(texel_2d(r, r.min - vec2(1.0, 1.0)), None);
    }
}
