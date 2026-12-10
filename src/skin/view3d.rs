//! The 3D view's maths: an orthographic camera around the player model,
//! the textured mesh egui draws, and which texel the pointer is on.
//!
//! The model is a handful of boxes, so plain CPU maths is plenty: each
//! visible face is one textured quad, boxes are drawn far to near (the
//! painter's algorithm) and back faces are skipped.

use eframe::egui::{self, Color32, Mesh, Pos2, Rect, TextureId, pos2, vec2};
use image::RgbaImage;

use super::layout::{Cuboid, Face, Model, SKIN, cuboids, face_normal, surface_point, texel_at};
use super::select::{Selection, inside};

/// Where the camera looks from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// Turn around the vertical axis (radians).
    pub yaw: f32,
    /// Tilt: positive looks down from above (radians, ±1.4).
    pub pitch: f32,
    /// 1 = the player fills 80 % of the view's height.
    pub zoom: f32,
    /// How far the model is moved from the middle of the view (points).
    pub pan: egui::Vec2,
    /// The zoom being eased toward, and the point (from the view's
    /// middle) that stays put while zooming.
    target: f32,
    anchor: egui::Vec2,
}

impl Default for Camera {
    fn default() -> Self {
        Camera {
            yaw: 0.35,
            pitch: 0.15,
            zoom: 1.0,
            pan: egui::Vec2::ZERO,
            target: 1.0,
            anchor: egui::Vec2::ZERO,
        }
    }
}

/// The zoom range of both views.
pub const ZOOM_MIN: f32 = 0.3;
pub const ZOOM_MAX: f32 = 12.0;

/// Moves `zoom` one frame (`dt` seconds) toward `target`, keeping the
/// point `anchor` (from the view's middle) in place by moving `pan`.
/// Returns whether it is still moving (then the view needs another frame;
/// once settled it needs none, so an idle view costs nothing).
pub fn ease_zoom(
    zoom: &mut f32,
    pan: &mut egui::Vec2,
    target: f32,
    anchor: egui::Vec2,
    dt: f32,
) -> bool {
    if (*zoom - target).abs() <= target * 0.002 {
        if *zoom != target {
            set_zoom(zoom, pan, target, anchor);
        }
        return false;
    }
    // About 90 % of the way in a fifth of a second, whatever the frame
    // rate.
    let k = 1.0 - (-dt.clamp(0.0, 0.1) * 12.0).exp();
    set_zoom(zoom, pan, *zoom + (target - *zoom) * k, anchor);
    true
}

/// Sets `zoom` to `to`, moving `pan` so `anchor` stays in place.
fn set_zoom(zoom: &mut f32, pan: &mut egui::Vec2, to: f32, anchor: egui::Vec2) {
    let f = to / *zoom;
    *pan = anchor - (anchor - *pan) * f;
    *zoom = to;
}

impl Camera {
    /// Turns the camera by a pointer drag of `delta` points.
    pub fn orbit(&mut self, delta: egui::Vec2) {
        self.yaw -= delta.x * 0.01;
        self.pitch = (self.pitch + delta.y * 0.01).clamp(-1.4, 1.4);
    }

    /// Turns the camera to look straight at one side of the player (like
    /// Blockbench's view buttons); the zoom stays.
    pub fn look(&mut self, angle: ViewAngle) {
        use std::f32::consts::{FRAC_PI_2, PI};
        (self.yaw, self.pitch) = match angle {
            ViewAngle::Front => (0.0, 0.0),
            ViewAngle::Back => (PI, 0.0),
            ViewAngle::Right => (FRAC_PI_2, 0.0),
            ViewAngle::Left => (-FRAC_PI_2, 0.0),
            // As far over the top (or under) as `orbit` allows.
            ViewAngle::Top => (0.0, 1.4),
            ViewAngle::Bottom => (0.0, -1.4),
        };
    }

    /// Starts easing the zoom by `factor`, keeping the point `anchor`
    /// (from the view's middle, e.g. under the pointer) in place.
    pub fn zoom_toward(&mut self, factor: f32, anchor: egui::Vec2) {
        self.target = (self.target * factor).clamp(ZOOM_MIN, ZOOM_MAX);
        self.anchor = anchor;
    }

    /// Moves the zoom one frame; `true` while it is still moving.
    pub fn step(&mut self, dt: f32) -> bool {
        ease_zoom(&mut self.zoom, &mut self.pan, self.target, self.anchor, dt)
    }

    /// Moves the model by `delta` points.
    pub fn pan_by(&mut self, delta: egui::Vec2) {
        self.pan += delta;
    }
}

/// A fixed camera direction. Right and Left are the player's own sides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewAngle {
    Front,
    Back,
    Right,
    Left,
    Top,
    Bottom,
}

/// Which parts of the model are shown (view only; export is unaffected).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visibility {
    pub base: bool,
    pub overlay: bool,
    /// In `Part::ALL` order: head, body, right arm, left arm, right leg, left leg.
    pub parts: [bool; 6],
}

impl Default for Visibility {
    fn default() -> Self {
        Visibility {
            base: true,
            overlay: true,
            parts: [true; 6],
        }
    }
}

impl Visibility {
    /// Whether box `c` is shown.
    fn shows(&self, c: &Cuboid) -> bool {
        let layer = if c.overlay { self.overlay } else { self.base };
        let part = super::layout::Part::ALL
            .iter()
            .position(|p| *p == c.part)
            .is_some_and(|i| self.parts[i]);
        layer && part
    }
}

/// The middle of the model (it is 32 px tall, feet at y = 0).
const CENTER: [f32; 3] = [0.0, 16.0, 0.0];

/// Model space → view space (x right, y up, z away from the viewer).
fn to_view(cam: &Camera, p: [f32; 3]) -> [f32; 3] {
    turn(cam, [p[0] - CENTER[0], p[1] - CENTER[1], p[2] - CENTER[2]])
}

/// Turns direction `d` from model space into view space.
fn turn(cam: &Camera, d: [f32; 3]) -> [f32; 3] {
    let (sy, cy) = cam.yaw.sin_cos();
    let (sp, cp) = cam.pitch.sin_cos();
    let x1 = d[0] * cy - d[2] * sy;
    let z1 = d[0] * sy + d[2] * cy;
    [x1, d[1] * cp + z1 * sp, -d[1] * sp + z1 * cp]
}

/// Turns direction `v` from view space back into model space.
fn turn_back(cam: &Camera, v: [f32; 3]) -> [f32; 3] {
    let (sy, cy) = cam.yaw.sin_cos();
    let (sp, cp) = cam.pitch.sin_cos();
    let y = v[1] * cp - v[2] * sp;
    let z1 = v[1] * sp + v[2] * cp;
    [v[0] * cy + z1 * sy, y, -v[0] * sy + z1 * cy]
}

/// View space → model space (the opposite of [`to_view`]).
fn to_model(cam: &Camera, v: [f32; 3]) -> [f32; 3] {
    let d = turn_back(cam, v);
    [d[0] + CENTER[0], d[1] + CENTER[1], d[2] + CENTER[2]]
}

/// Screen points per model pixel.
fn scale(cam: &Camera, rect: Rect) -> f32 {
    (rect.height() * 0.8 / 32.0).min(rect.width() * 0.8 / 20.0) * cam.zoom
}

/// Where model point `p` appears in `rect`.
pub fn project(cam: &Camera, rect: Rect, p: [f32; 3]) -> Pos2 {
    let v = to_view(cam, p);
    middle(cam, rect) + vec2(v[0], -v[1]) * scale(cam, rect)
}

/// Where the model's middle appears: the view's middle, moved by the pan.
fn middle(cam: &Camera, rect: Rect) -> Pos2 {
    rect.center() + cam.pan
}

/// The boxes and faces facing the camera, in drawing order (far to near,
/// each overlay straight after its base).
pub fn visible_faces(model: Model, cam: &Camera, vis: &Visibility) -> Vec<(usize, Face)> {
    let boxes = cuboids(model);
    // Parts ordered by how far their base box's middle is (farthest first).
    let depth = |c: &Cuboid| {
        let (lo, hi) = c.bounds();
        to_view(
            cam,
            [
                (lo[0] + hi[0]) / 2.0,
                (lo[1] + hi[1]) / 2.0,
                (lo[2] + hi[2]) / 2.0,
            ],
        )[2]
    };
    let mut parts: Vec<usize> = (0..6).collect();
    parts.sort_by(|&a, &b| depth(&boxes[b]).total_cmp(&depth(&boxes[a])));
    let mut out = Vec::new();
    for part in parts {
        for i in [part, part + 6] {
            if !vis.shows(&boxes[i]) {
                continue;
            }
            for face in Face::ALL {
                // Facing the viewer: the normal points toward −z in view space.
                if turn(cam, face_normal(face))[2] < -1e-4 {
                    out.push((i, face));
                }
            }
        }
    }
    out
}

/// How the 3D view lights the player. Only the view: the skin's colours
/// are never changed by it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lighting {
    pub on: bool,
    /// 0 (no light) .. 1 (Minecraft's own face light).
    pub strength: f32,
}

impl Default for Lighting {
    /// Off, so painted colours are seen as they are.
    fn default() -> Self {
        Lighting {
            on: false,
            strength: 0.6,
        }
    }
}

/// How bright `face` is drawn under `light` (1 = as painted).
pub fn face_light(face: Face, light: Lighting) -> f32 {
    if !light.on {
        return 1.0;
    }
    // Minecraft's fixed face light: top full, front/back 0.8, sides 0.6,
    // bottom 0.5.
    let mc = match face {
        Face::Top => 1.0,
        Face::Front | Face::Back => 0.8,
        Face::Right | Face::Left => 0.6,
        Face::Bottom => 0.5,
    };
    1.0 - (1.0 - mc) * light.strength.clamp(0.0, 1.0)
}

/// The textured mesh of the model for egui, using texture `tex` (the
/// skin, 64×64, best drawn with nearest-neighbour filtering).
pub fn mesh(
    model: Model,
    tex: TextureId,
    rect: Rect,
    cam: &Camera,
    vis: &Visibility,
    light: Lighting,
) -> Mesh {
    let boxes = cuboids(model);
    let mut mesh = Mesh::with_texture(tex);
    let n = SKIN as f32;
    for (i, face) in visible_faces(model, cam, vis) {
        let c = &boxes[i];
        let r = c.face_rect(face);
        let (w, h) = (r.w as f32, r.h as f32);
        let base = mesh.vertices.len() as u32;
        let k = (face_light(face, light) * 255.0).round() as u8;
        let color = Color32::from_rgb(k, k, k);
        for (fu, fv) in [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)] {
            mesh.vertices.push(egui::epaint::Vertex {
                pos: project(cam, rect, c.face_point(face, fu, fv)),
                uv: pos2((r.x as f32 + fu) / n, (r.y as f32 + fv) / n),
                color,
            });
        }
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    }
    mesh
}

/// The texel under screen point `pos`, nearest first. Transparent overlay
/// texels (in `skin`) are looked through, as they are invisible.
pub fn pick(
    model: Model,
    skin: &RgbaImage,
    rect: Rect,
    cam: &Camera,
    vis: &Visibility,
    pos: Pos2,
) -> Option<(u32, u32)> {
    // The pointer's ray, straight into the screen, in model space.
    let s = scale(cam, rect);
    let off = (pos - middle(cam, rect)) / s;
    let origin = to_model(cam, [off.x, -off.y, -1000.0]);
    let dir = turn_back(cam, [0.0, 0.0, 1.0]);
    let mut best: Option<(f32, (u32, u32))> = None;
    for c in cuboids(model).iter().filter(|c| vis.shows(c)) {
        let Some((t, face, p)) = enter(c, origin, dir) else {
            continue;
        };
        let (u, v) = c.texel_of(face, p);
        let r = c.face_rect(face);
        let xy = (r.x + u, r.y + v);
        // See-through overlay texels can't be clicked.
        if c.overlay && skin.get_pixel(xy.0, xy.1)[3] == 0 {
            continue;
        }
        if best.is_none_or(|(bt, _)| t < bt) {
            best = Some((t, xy));
        }
    }
    best.map(|(_, xy)| xy)
}

/// Where the ray from `o` along `d` enters box `c`: distance, face and
/// point (the slab method).
fn enter(c: &Cuboid, o: [f32; 3], d: [f32; 3]) -> Option<(f32, Face, [f32; 3])> {
    let (lo, hi) = c.bounds();
    let mut t_in = f32::NEG_INFINITY;
    let mut t_out = f32::INFINITY;
    let mut face = Face::Front;
    // Per axis: the face entered when moving + and when moving −.
    let faces = [
        (Face::Right, Face::Left),
        (Face::Bottom, Face::Top),
        (Face::Front, Face::Back),
    ];
    for axis in 0..3 {
        if d[axis].abs() < 1e-9 {
            if o[axis] < lo[axis] || o[axis] > hi[axis] {
                return None;
            }
            continue;
        }
        let (mut a, mut b) = (
            (lo[axis] - o[axis]) / d[axis],
            (hi[axis] - o[axis]) / d[axis],
        );
        let entered = if d[axis] > 0.0 {
            faces[axis].0
        } else {
            faces[axis].1
        };
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }
        if a > t_in {
            t_in = a;
            face = entered;
        }
        t_out = t_out.min(b);
    }
    if t_in > t_out || t_out < 0.0 {
        return None;
    }
    let p = [o[0] + d[0] * t_in, o[1] + d[1] * t_in, o[2] + d[2] * t_in];
    Some((t_in, face, p))
}

/// The sun handle's radius around the middle of the view.
fn sun_radius(rect: Rect) -> f32 {
    rect.width().min(rect.height()) * 0.42
}

/// The texels the camera sees whose middle lies inside the screen
/// `polygon` (the lasso in the 3D view). Hidden texels (round the back,
/// behind another part) aren't picked.
pub fn visible_in_polygon(
    model: Model,
    skin: &RgbaImage,
    rect: Rect,
    cam: &Camera,
    vis: &Visibility,
    polygon: &[Pos2],
) -> Selection {
    let poly: Vec<(f32, f32)> = polygon.iter().map(|p| (p.x, p.y)).collect();
    let mut sel = Selection::default();
    for (x, y) in Selection::all(model).texels() {
        let Some(t) = texel_at(model, x, y) else {
            continue;
        };
        let at = project(cam, rect, surface_point(model, t));
        // Inside the lasso, and the texel itself is what the camera sees
        // there (not hidden round the back or behind another part).
        if inside(&poly, (at.x, at.y)) && pick(model, skin, rect, cam, vis, at) == Some((x, y)) {
            sel.insert(x, y);
        }
    }
    sel
}

/// The sun direction for a handle dragged to `pos`: the sun sits on a
/// sphere around the model, on the viewer's side.
pub fn sun_from_screen(cam: &Camera, rect: Rect, pos: Pos2) -> [f32; 3] {
    let off = (pos - middle(cam, rect)) / sun_radius(rect);
    let (x, y) = (off.x, -off.y);
    let len2 = x * x + y * y;
    let v = if len2 >= 1.0 {
        let len = len2.sqrt();
        [x / len, y / len, 0.0]
    } else {
        [x, y, -(1.0 - len2).sqrt()]
    };
    super::doc::normalize(turn_back(cam, v))
}

/// Where the sun handle for direction `sun` is drawn.
pub fn sun_to_screen(cam: &Camera, rect: Rect, sun: [f32; 3]) -> Pos2 {
    let v = turn(cam, super::doc::normalize(sun));
    middle(cam, rect) + vec2(v[0], -v[1]) * sun_radius(rect)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skin::layout::Part;

    #[test]
    fn lighting_off_keeps_true_colours() {
        let m = mesh(
            Model::Classic,
            TextureId::default(),
            Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 400.0)),
            &Camera::default(),
            &Visibility::default(),
            Lighting::default(),
        );
        assert!(!m.vertices.is_empty());
        assert!(m.vertices.iter().all(|v| v.color == Color32::WHITE));
    }

    #[test]
    fn lighting_darkens_sides_more_than_top() {
        let on = Lighting {
            on: true,
            strength: 1.0,
        };
        let l = |f| face_light(f, on);
        assert_eq!(l(Face::Top), 1.0);
        assert!(l(Face::Top) > l(Face::Front));
        assert_eq!(l(Face::Front), l(Face::Back));
        assert!(l(Face::Front) > l(Face::Right));
        assert_eq!(l(Face::Right), l(Face::Left));
        assert!(l(Face::Right) > l(Face::Bottom));
        // Half strength is half as dark; off or zero strength is no light.
        let half = Lighting {
            strength: 0.5,
            ..on
        };
        assert!(
            (1.0 - face_light(Face::Bottom, half) - (1.0 - l(Face::Bottom)) / 2.0).abs() < 1e-6
        );
        let off = Lighting { on: false, ..on };
        assert!(Face::ALL.into_iter().all(|f| face_light(f, off) == 1.0));
        let lit = mesh(
            Model::Classic,
            TextureId::default(),
            Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 400.0)),
            &Camera::default(),
            &Visibility::default(),
            on,
        );
        assert!(lit.vertices.iter().any(|v| v.color != Color32::WHITE));
    }

    fn view() -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 400.0))
    }

    #[test]
    fn view_angles_face_the_camera() {
        use ViewAngle::*;
        for (angle, seen, hidden) in [
            (Front, Face::Front, [Face::Back, Face::Right, Face::Top]),
            (Back, Face::Back, [Face::Front, Face::Left, Face::Top]),
            (Right, Face::Right, [Face::Left, Face::Front, Face::Top]),
            (Left, Face::Left, [Face::Right, Face::Back, Face::Top]),
            (Top, Face::Top, [Face::Bottom, Face::Back, Face::Left]),
            (Bottom, Face::Bottom, [Face::Top, Face::Back, Face::Left]),
        ] {
            let mut cam = Camera {
                zoom: 2.0,
                ..Camera::default()
            };
            cam.look(angle);
            let faces = visible_faces(Model::Classic, &cam, &Visibility::default());
            assert!(faces.contains(&(0, seen)), "{angle:?} shows {seen:?}");
            for h in hidden {
                assert!(!faces.contains(&(0, h)), "{angle:?} hides {h:?}");
            }
            assert_eq!(cam.zoom, 2.0, "keeps the zoom");
        }
    }

    fn front() -> Camera {
        Camera {
            yaw: 0.0,
            pitch: 0.0,
            ..Camera::default()
        }
    }

    fn empty() -> RgbaImage {
        RgbaImage::new(SKIN, SKIN)
    }

    #[test]
    fn front_camera_pick_hits_head_front() {
        let cam = front();
        let pos = project(&cam, view(), [0.5, 28.5, -4.0]);
        let hit = pick(
            Model::Classic,
            &empty(),
            view(),
            &cam,
            &Visibility::default(),
            pos,
        );
        let (x, y) = hit.expect("the head is in the middle");
        assert!((8..16).contains(&x) && (8..16).contains(&y), "{x},{y}");
        // The player's right arm is on the viewer's left.
        let arm = project(&cam, view(), [-6.0, 18.0, -2.0]);
        let (x, y) = pick(
            Model::Classic,
            &empty(),
            view(),
            &cam,
            &Visibility::default(),
            arm,
        )
        .unwrap();
        assert!((44..48).contains(&x) && (20..32).contains(&y), "{x},{y}");
    }

    #[test]
    fn pick_passes_transparent_overlay() {
        let cam = front();
        let pos = project(&cam, view(), [0.5, 28.5, -4.0]);
        let vis = Visibility::default();
        let (bx, by) = pick(Model::Classic, &empty(), view(), &cam, &vis, pos).unwrap();
        // Paint the hat texel in front of it: now the hat is hit.
        let mut skin = empty();
        skin.put_pixel(bx + 32, by, image::Rgba([1, 2, 3, 255]));
        assert_eq!(
            pick(Model::Classic, &skin, view(), &cam, &vis, pos),
            Some((bx + 32, by))
        );
    }

    #[test]
    fn back_faces_are_culled() {
        let faces = visible_faces(Model::Classic, &front(), &Visibility::default());
        assert!(!faces.is_empty());
        assert!(faces.iter().all(|(_, f)| *f == Face::Front), "{faces:?}");
        let turned = Camera {
            yaw: 0.6,
            pitch: 0.4,
            ..Camera::default()
        };
        let faces = visible_faces(Model::Classic, &turned, &Visibility::default());
        // Three sides of a box show from a corner view.
        let head: Vec<_> = faces
            .iter()
            .filter(|(c, _)| *c == 0)
            .map(|(_, f)| *f)
            .collect();
        assert_eq!(head.len(), 3, "{head:?}");
        assert!(head.contains(&Face::Top) && head.contains(&Face::Front));
        // Each overlay comes right after its base.
        let order: Vec<usize> = faces.iter().map(|(c, _)| *c).collect();
        let base_head = order.iter().rposition(|&c| c == 0).unwrap();
        let hat = order.iter().position(|&c| c == 6).unwrap();
        assert_eq!(hat, base_head + 1);
    }

    #[test]
    fn hidden_part_not_pickable() {
        let cam = front();
        let pos = project(&cam, view(), [0.5, 28.5, -4.0]);
        let mut vis = Visibility::default();
        vis.parts[Part::ALL.iter().position(|p| *p == Part::Head).unwrap()] = false;
        assert_eq!(
            pick(Model::Classic, &empty(), view(), &cam, &vis, pos),
            None
        );
        let quads = mesh(
            Model::Classic,
            TextureId::default(),
            view(),
            &cam,
            &vis,
            Lighting::default(),
        );
        assert_eq!(quads.vertices.len() % 4, 0);
        // Head and hat fronts are gone: 4 limbs + body, base and overlay.
        assert_eq!(quads.vertices.len() / 4, 10);
    }

    #[test]
    fn sun_screen_round_trip() {
        let cam = Camera::default();
        for sun in [[0.0, 1.0, 0.0], [-0.4, 0.8, -0.45], [0.7, 0.1, -0.7]] {
            let sun = crate::skin::doc::normalize(sun);
            let back = sun_from_screen(&cam, view(), sun_to_screen(&cam, view(), sun));
            for i in 0..3 {
                assert!((back[i] - sun[i]).abs() < 1e-3, "{sun:?} → {back:?}");
            }
        }
    }

    #[test]
    fn lasso_in_3d_picks_only_what_the_camera_sees() {
        let cam = front();
        let r = view();
        // Everything on screen.
        let all = [
            r.left_top(),
            r.right_top(),
            r.right_bottom(),
            r.left_bottom(),
        ];
        let sel = visible_in_polygon(
            Model::Classic,
            &empty(),
            r,
            &cam,
            &Visibility::default(),
            &all,
        );
        // The head's front (8..16 × 8..16) is seen, its back (24..32) not.
        assert!(sel.contains(9, 9) && sel.contains(15, 15));
        assert!(!sel.contains(25, 9), "the back of the head is hidden");
        // A small lasso around the head's middle picks just a few texels
        // of its front.
        let c = project(&cam, r, [0.0, 28.0, -4.0]);
        let small = [
            c + vec2(-6.0, -6.0),
            c + vec2(6.0, -6.0),
            c + vec2(6.0, 6.0),
            c + vec2(-6.0, 6.0),
        ];
        let sel = visible_in_polygon(
            Model::Classic,
            &empty(),
            r,
            &cam,
            &Visibility::default(),
            &small,
        );
        let t = sel.texels();
        assert!(!t.is_empty() && t.len() <= 16, "{t:?}");
        assert!(
            t.iter()
                .all(|&(x, y)| (8..16).contains(&x) && (8..16).contains(&y))
        );
    }

    fn rect() -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 400.0))
    }

    #[test]
    fn zoom_keeps_point_under_pointer() {
        let mut cam = front();
        let r = rect();
        let pointer = pos2(250.0, 120.0);
        let before = pick(
            Model::Classic,
            &solid(),
            r,
            &cam,
            &Visibility::default(),
            pointer,
        );
        assert!(before.is_some());
        cam.zoom_toward(2.0, pointer - r.center());
        while cam.step(1.0 / 60.0) {}
        assert!((cam.zoom - 2.0).abs() < 1e-4);
        let after = pick(
            Model::Classic,
            &solid(),
            r,
            &cam,
            &Visibility::default(),
            pointer,
        );
        assert_eq!(before, after, "the texel under the pointer stays");
    }

    #[test]
    fn zoom_eases_and_stops() {
        let mut cam = front();
        cam.zoom_toward(3.0, vec2(0.0, 0.0));
        assert!(cam.step(1.0 / 60.0), "moving");
        assert!(cam.zoom > 1.0 && cam.zoom < 3.0, "partway: {}", cam.zoom);
        let mut frames = 0;
        while cam.step(1.0 / 60.0) {
            frames += 1;
            assert!(frames < 120, "settles within two seconds");
        }
        assert!(!cam.step(1.0 / 60.0), "then stays still (no repaints)");
        cam.zoom_toward(1000.0, vec2(0.0, 0.0));
        while cam.step(1.0 / 60.0) {}
        assert!(cam.zoom <= 12.0, "within range");
    }

    #[test]
    fn pick_follows_pan_and_zoom() {
        let mut cam = front();
        let r = rect();
        let p = pos2(200.0, 150.0);
        let t = pick(Model::Classic, &solid(), r, &cam, &Visibility::default(), p);
        cam.pan_by(vec2(30.0, -20.0));
        let moved = pick(
            Model::Classic,
            &solid(),
            r,
            &cam,
            &Visibility::default(),
            p + vec2(30.0, -20.0),
        );
        assert_eq!(t, moved, "the model moved with the pan");
        let model_point = [0.0, 20.0, -4.0];
        let s = project(&cam, r, model_point);
        assert_eq!(s, project(&front(), r, model_point) + vec2(30.0, -20.0));
    }

    /// A skin with every texel opaque.
    fn solid() -> RgbaImage {
        RgbaImage::from_pixel(SKIN, SKIN, image::Rgba([255, 255, 255, 255]))
    }
}
