//! Draws the pista. Everything is made of a few curves, so it is sharp at every size and needs no
//! pictures or films in the download.
//!
//! The units are those of the logo: the middle is 0, 0 and the picture reaches 256 to each side.

use std::f32::consts::{PI, TAU};
use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Paint, Path, PathBuilder,
    Pixmap, Point, Shader, SpreadMode, Stroke, Transform,
};

const DARK: u32 = 0x1d_24_10;
const LIMB: u32 = 0x7f_a8_3c;
const HAND: u32 = 0xb9_d8_6c;
const ORANGE: u32 = 0xf0_8c_3a;
const PAPER: u32 = 0xf4_ee_dd;
const GREY: u32 = 0x8b_8f_99;
const STEEL: u32 = 0x3a_3d_45;
const WHITE: u32 = 0xff_ff_ff;
const YELLOW: u32 = 0xff_d6_5c;
const BLUE: u32 = 0x8f_c7_ff;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Eyes {
    Open,
    /// Closed because it is happy.
    Happy,
    Dizzy,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mouth {
    Smile,
    /// How far it is open, from 0 to 1.
    Open(f32),
    Flat,
    /// Not sure, or a little afraid.
    Wavy,
}

/// Something in its hands or in front of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Prop {
    None,
    Book,
    Laptop,
    Pencil,
    Checklist,
    Glass,
    Weight,
    Abacus,
    Cup,
}

/// Something above its head.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Above {
    None,
    Dots,
    Question,
    Bulb,
    Maths,
    Code,
    Sleep,
    Confetti,
    Stars,
    Nuts,
    Notes,
    Exclamation,
}

/// Where every part is at one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    pub x: f32,
    /// Higher is less, as on the screen.
    pub y: f32,
    /// In degrees.
    pub tilt: f32,
    /// Below 1 it is flat and wide, above 1 long and thin.
    pub stretch: f32,
    /// How far the shell is open, in degrees.
    pub shell: f32,
    pub eyes: Eyes,
    /// Where it looks, from -1 to 1 in both directions.
    pub look: (f32, f32),
    /// 0 when the eyes are closed.
    pub lids: f32,
    /// How worried it looks, from -1 (cross) to 1.
    pub worry: f32,
    pub mouth: Mouth,
    pub left: (f32, f32),
    pub right: (f32, f32),
    /// How high the feet are.
    pub feet: (f32, f32),
    pub sweat: f32,
    pub prop: Prop,
    pub above: Above,
    /// The size of what it holds and what is above it. They grow when they appear.
    pub extra: f32,
}

impl Default for Pose {
    fn default() -> Self {
        Pose {
            x: 0.0,
            y: 0.0,
            tilt: 0.0,
            stretch: 1.0,
            shell: 21.0,
            eyes: Eyes::Open,
            look: (0.0, 0.0),
            lids: 1.0,
            worry: 0.0,
            mouth: Mouth::Smile,
            left: (-118.0, 128.0),
            right: (118.0, 128.0),
            feet: (0.0, 0.0),
            sweat: 0.0,
            prop: Prop::None,
            above: Above::None,
            extra: 1.0,
        }
    }
}

fn between(a: f32, b: f32, share: f32) -> f32 {
    a + (b - a) * share
}

fn point(a: (f32, f32), b: (f32, f32), share: f32) -> (f32, f32) {
    (between(a.0, b.0, share), between(a.1, b.1, share))
}

impl Pose {
    /// A pose on the way from this one to `next`. Things that can't be mixed shrink, change, and
    /// grow again.
    pub fn towards(self, next: Pose, share: f32) -> Pose {
        let share = share.clamp(0.0, 1.0);
        let share = share * share * (3.0 - 2.0 * share);
        let shape = if share < 0.5 { self } else { next };
        let same = self.prop == next.prop && self.above == next.above;
        Pose {
            x: between(self.x, next.x, share),
            y: between(self.y, next.y, share),
            tilt: between(self.tilt, next.tilt, share),
            stretch: between(self.stretch, next.stretch, share),
            shell: between(self.shell, next.shell, share),
            look: point(self.look, next.look, share),
            lids: between(self.lids, next.lids, share),
            worry: between(self.worry, next.worry, share),
            left: point(self.left, next.left, share),
            right: point(self.right, next.right, share),
            feet: point(self.feet, next.feet, share),
            sweat: between(self.sweat, next.sweat, share),
            extra: if same {
                1.0
            } else {
                shape.extra * (2.0 * share - 1.0).abs()
            },
            ..shape
        }
    }
}

pub(super) struct Pen {
    pixels: Pixmap,
}

fn color(rgb: u32, alpha: f32) -> Color {
    let [_, r, g, b] = rgb.to_be_bytes();
    let mut color = Color::from_rgba8(r, g, b, 255);
    color.set_alpha(alpha.clamp(0.0, 1.0));
    color
}

fn paint(shader: Shader<'_>) -> Paint<'_> {
    Paint {
        shader,
        anti_alias: true,
        ..Paint::default()
    }
}

fn gradient(from: (f32, f32), to: (f32, f32), colors: [u32; 3]) -> Shader<'static> {
    let stops = vec![
        GradientStop::new(0.0, color(colors[0], 1.0)),
        GradientStop::new(0.55, color(colors[1], 1.0)),
        GradientStop::new(1.0, color(colors[2], 1.0)),
    ];
    LinearGradient::new(
        Point::from_xy(from.0, from.1),
        Point::from_xy(to.0, to.1),
        stops,
        SpreadMode::Pad,
        Transform::identity(),
    )
    .unwrap_or(Shader::SolidColor(color(colors[1], 1.0)))
}

/// Reads a path as it is written in SVG files. Only `M`, `L`, `Q`, `C` and `Z` are known.
pub(super) fn path(text: &str) -> Path {
    let mut builder = PathBuilder::new();
    let mut rest = text.trim();
    while let Some(command) = rest.chars().next() {
        rest = &rest[1..];
        let end = rest
            .find(|c: char| c.is_ascii_alphabetic())
            .unwrap_or(rest.len());
        let n: Vec<f32> = rest[..end]
            .split([' ', ','])
            .filter_map(|n| n.parse().ok())
            .collect();
        rest = &rest[end..];
        match (command, n.as_slice()) {
            ('M', [x, y]) => builder.move_to(*x, *y),
            ('Z', _) => builder.close(),
            ('L', all) => all
                .as_chunks::<2>()
                .0
                .iter()
                .for_each(|p| builder.line_to(p[0], p[1])),
            ('Q', all) => all
                .as_chunks::<4>()
                .0
                .iter()
                .for_each(|p| builder.quad_to(p[0], p[1], p[2], p[3])),
            ('C', all) => all
                .as_chunks::<6>()
                .0
                .iter()
                .for_each(|p| builder.cubic_to(p[0], p[1], p[2], p[3], p[4], p[5])),
            _ => {}
        }
    }
    // A single point keeps the drawing going if a path is written wrong. Tests look for that.
    builder.finish().unwrap_or_else(|| {
        let mut dot = PathBuilder::new();
        dot.push_circle(0.0, 0.0, 0.01);
        dot.finish().expect("a circle is a path")
    })
}

pub(super) fn oval(x: f32, y: f32, rx: f32, ry: f32) -> Path {
    let rect = tiny_skia::Rect::from_ltrb(x - rx, y - ry, x + rx, y + ry);
    let mut builder = PathBuilder::new();
    match rect {
        Some(rect) => builder.push_oval(rect),
        None => builder.push_circle(x, y, 0.01),
    }
    builder.finish().expect("an oval is a path")
}

pub(super) fn boxed(x: f32, y: f32, width: f32, height: f32, r: f32) -> Path {
    let (a, b) = (x + width, y + height);
    path(&format!(
        "M{0},{y} L{1},{y} Q{a},{y} {a},{2} L{a},{3} Q{a},{b} {1},{b} L{0},{b} Q{x},{b} {x},{3} \
         L{x},{2} Q{x},{y} {0},{y} Z",
        x + r,
        a - r,
        y + r,
        b - r
    ))
}

impl Pen {
    pub(super) fn new(pixels: Pixmap) -> Self {
        Pen { pixels }
    }

    /// The picture with straight (not premultiplied) colours.
    pub(super) fn finish(self) -> Vec<u8> {
        self.pixels
            .pixels()
            .iter()
            .flat_map(|p| {
                let c = p.demultiply();
                [c.red(), c.green(), c.blue(), c.alpha()]
            })
            .collect()
    }

    pub(super) fn fill(&mut self, path: &Path, rgb: u32, at: Transform) {
        self.fill_with(path, Shader::SolidColor(color(rgb, 1.0)), at);
    }

    pub(super) fn faint(&mut self, path: &Path, rgb: u32, alpha: f32, at: Transform) {
        self.fill_with(path, Shader::SolidColor(color(rgb, alpha)), at);
    }

    fn fill_with(&mut self, path: &Path, shader: Shader<'_>, at: Transform) {
        self.pixels
            .fill_path(path, &paint(shader), FillRule::Winding, at, None);
    }

    pub(super) fn line(&mut self, path: &Path, rgb: u32, width: f32, at: Transform) {
        self.faint_line(path, rgb, width, 1.0, at);
    }

    pub(super) fn faint_line(
        &mut self,
        path: &Path,
        rgb: u32,
        width: f32,
        alpha: f32,
        at: Transform,
    ) {
        let stroke = Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        let paint = paint(Shader::SolidColor(color(rgb, alpha)));
        self.pixels.stroke_path(path, &paint, &stroke, at, None);
    }
}

/// The shape of a closed pistachio, for patterns.
pub fn outline() -> [Path; 2] {
    [
        path(
            "M0,-205 C92,-186 152,-76 152,38 C152,142 88,204 0,204 C-88,204 -152,142 -152,38 \
              C-152,-76 -92,-186 0,-205 Z",
        ),
        path("M0,-205 C30,-70 30,120 0,204 C-30,120 -30,-70 0,-205 Z"),
    ]
}

/// Draws one picture with `size` pixels on each side. `t` is the time in seconds, for things that
/// move by themselves. The result has straight (not premultiplied) colours.
pub fn draw(pose: &Pose, t: f32, size: u32) -> Vec<u8> {
    let Some(pixels) = Pixmap::new(size.max(1), size.max(1)) else {
        return Vec::new();
    };
    let mut pen = Pen::new(pixels);
    let scale = size as f32 / 512.0;
    let screen = Transform::from_scale(scale, scale).pre_translate(256.0, 256.0);
    pista(&mut pen, pose, t, screen);
    pen.finish()
}

fn pista(pen: &mut Pen, pose: &Pose, t: f32, screen: Transform) {
    // The shadow stays on the ground and gets smaller when the pista jumps.
    let up = (-pose.y / 120.0).clamp(0.0, 1.0);
    let ground = screen.pre_translate(pose.x, 222.0);
    pen.faint(
        &oval(0.0, 0.0, 104.0 * (1.0 - up * 0.45), 13.0),
        0,
        0.35 * (1.0 - up * 0.5),
        ground,
    );

    let feet = screen.pre_translate(pose.x, pose.y);
    for (side, lift) in [(-1.0, pose.feet.0), (1.0, pose.feet.1)] {
        let y = 212.0 - lift;
        pen.line(
            &path(&format!("M{},170 L{},{}", side * 34.0, side * 38.0, y)),
            LIMB,
            19.0,
            feet,
        );
        pen.fill(&oval(side * 47.0, y + 3.0, 25.0, 13.0), LIMB, feet);
    }

    let wide = 1.0 / pose.stretch.max(0.5);
    let body = screen
        .pre_translate(pose.x, pose.y + 196.0)
        .pre_concat(Transform::from_rotate(pose.tilt))
        .pre_scale(0.76 * wide, 0.76 * pose.stretch)
        .pre_translate(0.0, -196.0);
    nut(pen, pose, body);
    for side in [1.0, -1.0] {
        let at = body
            .pre_translate(0.0, 190.0)
            .pre_concat(Transform::from_rotate(side * pose.shell))
            .pre_translate(0.0, -190.0)
            .pre_scale(-side, 1.0);
        shell(pen, at);
    }

    let grown = |x: f32, y: f32| {
        body.pre_translate(x, y)
            .pre_scale(pose.extra.max(0.01), pose.extra.max(0.01))
    };
    let shows = pose.extra > 0.02;
    if shows {
        held(pen, pose, t, &grown);
    }
    for (side, hand) in [(-1.0, pose.left), (1.0, pose.right)] {
        arm(pen, side, hand, body);
    }
    if shows {
        in_front(pen, pose, t, &grown);
        let head = screen
            .pre_translate(pose.x, pose.y.min(0.0) * 0.6)
            .pre_scale(1.0, 1.0);
        above(pen, pose, t, head);
    }
}

fn nut(pen: &mut Pen, pose: &Pose, body: Transform) {
    pen.fill(&oval(0.0, 70.0, 100.0, 128.0), 0x8d_71_42, body);
    let at = body.pre_translate(0.0, -10.0).pre_scale(0.92, 0.92);
    let whole = path(
        "M0,-205 C80,-190 122,-80 122,30 C122,130 72,196 0,196 C-72,196 -122,130 -122,30 \
         C-122,-80 -80,-190 0,-205 Z",
    );
    let green = gradient(
        (-90.0, -205.0),
        (80.0, 196.0),
        [0xc7_de_7d, 0x9d_c2_4f, 0x6f_94_33],
    );
    pen.fill_with(&whole, green, at);
    pen.faint(
        &path("M10,-203 C84,-184 122,-80 122,30 C122,56 119,80 112,100 C112,-20 88,-130 10,-203 Z"),
        0xa8_59_6b,
        0.9,
        at,
    );
    pen.faint_line(
        &path("M-52,-140 C-74,-104 -86,-64 -90,-24"),
        0xe9_f5_bd,
        11.0,
        0.8,
        at,
    );

    // The face is a little bigger than in the logo, because the pista is small on the screen.
    let face = at.pre_translate(pose.look.0 * 10.0, pose.look.1 * 9.0 - 62.0);
    for side in [-1.0, 1.0] {
        let x = side * 36.0;
        match pose.eyes {
            Eyes::Open if pose.lids > 0.12 => {
                let height = 29.0 * pose.lids.min(1.25);
                pen.fill(&oval(x, 0.0, 17.0, height), DARK, face);
                let (dx, dy) = (pose.look.0 * 6.0, pose.look.1 * 10.0);
                pen.fill(
                    &oval(x + 5.0 + dx, (dy - 10.0) * pose.lids, 6.5, 6.5),
                    WHITE,
                    face,
                );
            }
            Eyes::Open => pen.line(
                &path(&format!("M{},4 Q{x},12 {},4", x - 17.0, x + 17.0)),
                DARK,
                8.0,
                face,
            ),
            Eyes::Happy => pen.line(
                &path(&format!("M{},8 Q{x},-22 {},8", x - 18.0, x + 18.0)),
                DARK,
                9.0,
                face,
            ),
            Eyes::Dizzy => {
                for (a, b) in [(-1.0, 1.0), (1.0, -1.0)] {
                    pen.line(
                        &path(&format!(
                            "M{},{} L{},{}",
                            x - 14.0,
                            a * 14.0,
                            x + 14.0,
                            b * 14.0
                        )),
                        DARK,
                        8.0,
                        face,
                    );
                }
            }
        }
        if pose.worry.abs() > 0.08 {
            let (inner, outer) = (-44.0 - pose.worry * 9.0, -44.0 + pose.worry * 9.0);
            pen.line(
                &path(&format!(
                    "M{},{inner} L{},{outer}",
                    x - side * 15.0,
                    x + side * 17.0
                )),
                DARK,
                8.0,
                face,
            );
        }
    }
    pen.faint(&oval(-70.0, 26.0, 13.0, 8.0), 0xe8_8f_7a, 0.45, face);
    pen.faint(&oval(70.0, 26.0, 13.0, 8.0), 0xe8_8f_7a, 0.45, face);
    match pose.mouth {
        Mouth::Smile => pen.line(&path("M-17,34 Q0,54 17,34"), DARK, 8.0, face),
        Mouth::Flat => pen.line(&path("M-13,42 L13,42"), DARK, 8.0, face),
        Mouth::Wavy => pen.line(
            &path("M-22,43 Q-13,33 -5,42 Q4,52 12,42 Q17,36 22,41"),
            DARK,
            7.5,
            face,
        ),
        Mouth::Open(open) => {
            let open = open.clamp(0.12, 1.0);
            let y = 40.0 + open * 6.0;
            pen.fill(&oval(0.0, y, 14.0 + open * 6.0, 25.0 * open), DARK, face);
            if open > 0.45 {
                pen.fill(
                    &oval(0.0, y + 14.0 * open, 10.0, 9.0 * open),
                    0xe0_6f_6f,
                    face,
                );
            }
        }
    }
    if pose.sweat > 0.05 {
        let drop = path("M0,-20 Q17,6 0,15 Q-17,6 0,-20 Z");
        pen.faint(
            &drop,
            BLUE,
            pose.sweat,
            face.pre_translate(-86.0, -34.0 + (1.0 - pose.sweat) * 40.0),
        );
    }
}

fn shell(pen: &mut Pen, at: Transform) {
    let half = path(
        "M0,-205 C-92,-186 -152,-76 -152,38 C-152,142 -88,204 0,204 C-30,120 -30,-70 0,-205 Z",
    );
    let cream = gradient(
        (-152.0, -205.0),
        (0.0, -100.0),
        [0xe3_cd_9d, 0xf5_e8_c9, 0xdf_c7_91],
    );
    pen.fill_with(&half, cream, at);
    pen.fill(
        &path("M0,-205 C-30,-70 -30,120 0,204 C-13,118 -13,-68 0,-205 Z"),
        0xb9_9b_63,
        at,
    );
    pen.faint_line(
        &path("M-112,-62 C-134,10 -128,96 -92,146"),
        0xff_f8_e6,
        13.0,
        0.75,
        at,
    );
    pen.faint_line(
        &path("M-66,-128 C-86,-40 -84,80 -56,160"),
        0xc9_ad_76,
        5.0,
        0.55,
        at,
    );
}

fn arm(pen: &mut Pen, side: f32, hand: (f32, f32), body: Transform) {
    let shoulder = (side * 82.0, 62.0);
    // The elbow points down and away from the body.
    let middle = point(shoulder, hand, 0.5);
    let length = (hand.0 - shoulder.0).hypot(hand.1 - shoulder.1);
    let bend = (150.0 - length).clamp(0.0, 90.0);
    let elbow = (middle.0 + side * bend * 0.75, middle.1 + bend * 0.45);
    let arm = path(&format!(
        "M{},{} Q{},{} {},{}",
        shoulder.0, shoulder.1, elbow.0, elbow.1, hand.0, hand.1
    ));
    // A dark edge, so that the arms can be seen in front of the shell.
    pen.line(&arm, 0x4c_67_20, 29.0, body);
    pen.fill(&oval(hand.0, hand.1, 23.5, 23.5), 0x4c_67_20, body);
    pen.line(&arm, LIMB, 20.0, body);
    pen.fill(&oval(hand.0, hand.1, 19.0, 19.0), HAND, body);
}

/// Things that the hands are in front of.
fn held(pen: &mut Pen, pose: &Pose, t: f32, at: &impl Fn(f32, f32) -> Transform) {
    match pose.prop {
        Prop::Book => {
            let at = at(0.0, 110.0);
            for side in [-1.0, 1.0] {
                let page = |far: f32, high: f32| {
                    path(&format!(
                        "M0,{0} Q{1},{2} {3},{0} L{3},{4} Q{1},{5} 0,{4} Z",
                        -52.0 - high,
                        side * far * 0.5,
                        -74.0 - high,
                        side * far,
                        44.0 - high,
                        22.0 - high
                    ))
                };
                pen.fill(&page(122.0, -8.0), ORANGE, at);
                pen.fill(&page(112.0, 0.0), PAPER, at);
                for i in 0..3 {
                    let y = -36.0 + i as f32 * 22.0;
                    pen.line(
                        &path(&format!(
                            "M{},{} Q{},{} {},{}",
                            side * 20.0,
                            y - 3.0,
                            side * 56.0,
                            y - 14.0,
                            side * 92.0,
                            y - 2.0
                        )),
                        0xb7_ad_95,
                        6.0,
                        at,
                    );
                }
            }
            // A page turns now and then.
            let turn = (t % 2.8) / 0.7;
            if turn < 1.0 {
                let x = 112.0 * (turn * PI).cos();
                let lift = 26.0 * (turn * PI).sin();
                let page = path(&format!(
                    "M0,-52 Q{},{} {x},{} L{x},{} Q{},{} 0,44 Z",
                    x * 0.5,
                    -74.0 - lift,
                    -52.0 - lift,
                    44.0 - lift,
                    x * 0.5,
                    22.0 - lift
                ));
                pen.fill(&page, WHITE, at);
                pen.line(&page, 0xd8_ce_b4, 3.0, at);
            }
        }
        Prop::Checklist => {
            let at = at(0.0, 96.0);
            pen.fill(&boxed(-72.0, -86.0, 144.0, 176.0, 14.0), 0x9a_6b_3c, at);
            pen.fill(&boxed(-60.0, -68.0, 120.0, 148.0, 6.0), PAPER, at);
            pen.fill(&boxed(-26.0, -98.0, 52.0, 26.0, 8.0), GREY, at);
            let done = (t % 4.0) / 1.0;
            for i in 0..3 {
                let y = -38.0 + i as f32 * 42.0;
                pen.line(&path(&format!("M-4,{y} L42,{y}")), 0xb7_ad_95, 9.0, at);
                pen.line(&boxed(-46.0, y - 12.0, 24.0, 24.0, 4.0), GREY, 5.0, at);
                if done > i as f32 + 0.4 {
                    pen.line(
                        &path(&format!(
                            "M-42,{} L-34,{} L-20,{}",
                            y - 1.0,
                            y + 8.0,
                            y - 14.0
                        )),
                        0x4f_9a_3a,
                        9.0,
                        at,
                    );
                }
            }
        }
        Prop::Abacus => {
            let at = at(0.0, 104.0);
            pen.line(
                &boxed(-92.0, -66.0, 184.0, 128.0, 12.0),
                0x9a_6b_3c,
                14.0,
                at,
            );
            for row in 0..3 {
                let y = -36.0 + row as f32 * 34.0;
                pen.line(&path(&format!("M-86,{y} L86,{y}")), GREY, 5.0, at);
                let slide = ((t * 1.7 + row as f32 * 1.3).sin() * 1.6).clamp(-1.0, 1.0);
                for bead in 0..4 {
                    // The last one on each side goes over to the other.
                    let x = -70.0
                        + bead as f32 * 25.0
                        + if bead > 1 { slide * 20.0 + 46.0 } else { 0.0 };
                    let rgb = [ORANGE, HAND, BLUE][row];
                    pen.fill(&oval(x.min(76.0), y, 11.0, 14.0), rgb, at);
                }
            }
        }
        Prop::Cup => {
            let at = at(pose.right.0 - 6.0, pose.right.1 - 6.0);
            pen.line(&path("M22,-22 Q50,-18 22,14"), PAPER, 9.0, at);
            pen.fill(&boxed(-26.0, -34.0, 52.0, 56.0, 10.0), PAPER, at);
            pen.fill(&oval(0.0, -33.0, 24.0, 7.0), 0x7a_4b_2a, at);
            for i in 0..2 {
                let x = -9.0 + i as f32 * 18.0;
                let sway = (t * 3.0 + i as f32).sin() * 7.0;
                pen.faint_line(
                    &path(&format!("M{x},-50 Q{},-66 {x},-82", x + sway)),
                    WHITE,
                    6.0,
                    0.5,
                    at,
                );
            }
        }
        Prop::Weight => {
            let y = (pose.left.1 + pose.right.1) / 2.0;
            let at = at(0.0, y);
            pen.line(&path("M-150,0 L150,0"), GREY, 13.0, at);
            for side in [-1.0, 1.0] {
                pen.fill(
                    &boxed(side * 158.0 - 14.0, -48.0, 28.0, 96.0, 10.0),
                    STEEL,
                    at,
                );
                pen.fill(
                    &boxed(side * 184.0 - 10.0, -34.0, 20.0, 68.0, 8.0),
                    ORANGE,
                    at,
                );
            }
        }
        Prop::None | Prop::Laptop | Prop::Pencil | Prop::Glass => {}
    }
}

/// Things that are in front of the hands.
fn in_front(pen: &mut Pen, pose: &Pose, t: f32, at: &impl Fn(f32, f32) -> Transform) {
    match pose.prop {
        Prop::Laptop => {
            let at = at(0.0, 132.0);
            pen.fill(&boxed(-106.0, -84.0, 212.0, 138.0, 14.0), STEEL, at);
            pen.line(
                &boxed(-106.0, -84.0, 212.0, 138.0, 14.0),
                0x5a_5e_69,
                5.0,
                at,
            );
            pen.fill(&boxed(-124.0, 50.0, 248.0, 20.0, 9.0), GREY, at);
            // The lid has a small pista on it.
            pen.fill(&oval(0.0, -16.0, 15.0, 21.0), HAND, at);
            let glow = 0.5 + 0.2 * (t * 9.0).sin();
            pen.faint_line(&path("M-94,-90 L94,-90"), BLUE, 6.0, glow, at);
        }
        Prop::Pencil => {
            let paper = at(0.0, 158.0);
            pen.fill(&path("M-104,-26 L92,-26 L112,40 L-124,40 Z"), PAPER, paper);
            let (hand_x, _) = pose.right;
            let share = ((hand_x + 60.0) / 120.0).clamp(0.05, 1.0);
            pen.line(&path("M-78,-8 L72,-8"), 0xb7_ad_95, 7.0, paper);
            let words = path(&format!("M-82,14 L{},14", -82.0 + 156.0 * share));
            pen.line(&words, 0x6b_70_7a, 7.0, paper);
            let at = at(pose.right.0, pose.right.1).pre_concat(Transform::from_rotate(24.0));
            pen.fill(&boxed(-9.0, -84.0, 18.0, 98.0, 3.0), ORANGE, at);
            pen.fill(&boxed(-9.0, -96.0, 18.0, 16.0, 5.0), 0xe8_8f_7a, at);
            pen.fill(&path("M-9,14 L9,14 L0,38 Z"), PAPER, at);
            pen.fill(&path("M-4,28 L4,28 L0,40 Z"), DARK, at);
            pen.fill(&oval(0.0, 0.0, 17.0, 15.0), HAND, at);
        }
        Prop::Glass => {
            let at = at(pose.right.0, pose.right.1).pre_concat(Transform::from_rotate(-28.0));
            pen.line(&path("M0,14 L0,-36"), 0x9a_6b_3c, 17.0, at);
            pen.faint(&oval(0.0, -88.0, 48.0, 48.0), 0xcf_e9_ff, 0.42, at);
            pen.line(&oval(0.0, -88.0, 48.0, 48.0), PAPER, 12.0, at);
            pen.faint_line(&path("M-26,-104 Q-18,-122 0,-124"), WHITE, 8.0, 0.9, at);
        }
        _ => {}
    }
}

fn above(pen: &mut Pen, pose: &Pose, t: f32, head: Transform) {
    let size = pose.extra.max(0.01);
    let at = |x: f32, y: f32, scale: f32| {
        head.pre_translate(x, y)
            .pre_scale(scale * size, scale * size)
    };
    match pose.above {
        Above::None => {}
        Above::Dots => {
            let bubble = at(116.0, -178.0, 1.0);
            pen.fill(&oval(0.0, 0.0, 84.0, 52.0), PAPER, bubble);
            pen.fill(&oval(-62.0, 58.0, 15.0, 13.0), PAPER, bubble);
            pen.fill(&oval(-84.0, 86.0, 9.0, 8.0), PAPER, bubble);
            for i in 0..3 {
                let up = ((t * 1.1 - i as f32 * 0.16) * TAU).sin().max(0.0);
                pen.fill(
                    &oval(-38.0 + i as f32 * 38.0, -up * 13.0, 11.0, 11.0),
                    if up > 0.3 { 0x6f_94_33 } else { GREY },
                    bubble,
                );
            }
        }
        Above::Question => {
            for (i, (x, y, scale)) in [(112.0, -172.0, 1.25), (-124.0, -156.0, 0.8)]
                .into_iter()
                .enumerate()
            {
                let turn = (t * 3.0 + i as f32 * 2.0).sin() * 13.0;
                let at = at(x, y + (t * 2.2 + i as f32).sin() * 7.0, scale)
                    .pre_concat(Transform::from_rotate(turn));
                pen.line(
                    &path("M-24,-22 C-24,-58 26,-58 24,-22 C22,-2 0,0 0,24"),
                    ORANGE,
                    15.0,
                    at,
                );
                pen.fill(&oval(0.0, 48.0, 10.0, 10.0), ORANGE, at);
            }
        }
        Above::Bulb => {
            let glow = 0.75 + 0.25 * (t * 7.0).sin();
            let at = at(0.0, -172.0, 0.86);
            for i in 0..7 {
                let angle = PI + i as f32 * PI / 6.0;
                let (y, x) = angle.sin_cos();
                let far = 74.0 + glow * 10.0;
                pen.faint_line(
                    &path(&format!(
                        "M{},{} L{},{}",
                        x * 56.0,
                        y * 56.0,
                        x * far,
                        y * far
                    )),
                    YELLOW,
                    9.0,
                    glow,
                    at,
                );
            }
            pen.fill(
                &path("M-20,38 C-20,20 -40,14 -40,-12 C-40,-62 40,-62 40,-12 C40,14 20,20 20,38 Z"),
                YELLOW,
                at,
            );
            pen.line(&path("M-11,16 L-5,-8 L5,-8 L11,16"), ORANGE, 6.0, at);
            pen.line(&path("M-15,46 L15,46"), GREY, 11.0, at);
        }
        Above::Maths => {
            let signs = [
                ("M-20,0 L20,0 M0,-20 L0,20", ORANGE),
                ("M-16,-16 L16,16 M16,-16 L-16,16", BLUE),
                ("M-20,-9 L20,-9 M-20,10 L20,10", HAND),
                ("M-20,0 L20,0", YELLOW),
            ];
            for (i, (sign, rgb)) in signs.into_iter().enumerate() {
                let i = i as f32;
                let way = (t * 0.32 + i * 0.25).fract();
                let angle = PI * (1.06 - way * 1.12);
                let (y, x) = angle.sin_cos();
                let at = at(x * 176.0, -52.0 - y * 142.0, 1.2);
                pen.faint_line(
                    &path(sign),
                    rgb,
                    11.0,
                    (way * (1.0 - way) * 9.0).min(1.0),
                    at,
                );
            }
        }
        Above::Code => {
            let signs = [
                ("M10,-24 L-14,0 L10,24", BLUE),
                ("M12,-26 L-12,26", ORANGE),
                ("M-10,-24 L14,0 L-10,24", HAND),
            ];
            for (i, (sign, rgb)) in signs.into_iter().enumerate() {
                let i = i as f32;
                let up = (t * 2.6 - i * 0.7).sin() * 13.0;
                pen.line(
                    &path(sign),
                    rgb,
                    12.0,
                    at(-66.0 + i * 66.0, -186.0 - up, 1.25),
                );
            }
        }
        Above::Sleep => {
            for i in 0..3 {
                let way = (t * 0.33 + i as f32 / 3.0).fract();
                let at = at(
                    70.0 + way * 84.0 + (way * 9.0).sin() * 9.0,
                    -92.0 - way * 128.0,
                    0.55 + way * 0.75,
                );
                pen.faint_line(
                    &path("M-18,-20 L18,-20 L-18,20 L18,20"),
                    BLUE,
                    10.0,
                    (way * (1.0 - way) * 6.0).min(1.0),
                    at,
                );
            }
        }
        Above::Confetti => {
            for i in 0..14 {
                let i = i as f32;
                let way = (t * 0.55 + i * 0.37).fract();
                let x = (i * 2.399).sin() * 205.0 + (t * 3.0 + i).sin() * 12.0;
                let rgb = [ORANGE, HAND, BLUE, YELLOW, 0xe8_8f_7a][i as usize % 5];
                let at = at(x, -236.0 + way * 330.0, 1.0)
                    .pre_concat(Transform::from_rotate(t * 220.0 + i * 50.0));
                pen.faint(
                    &boxed(-11.0, -6.0, 22.0, 12.0, 3.0),
                    rgb,
                    ((1.0 - way) * 3.0).min(1.0),
                    at,
                );
            }
        }
        Above::Stars => {
            for i in 0..3 {
                let angle = t * 3.4 + i as f32 * TAU / 3.0;
                let (y, x) = angle.sin_cos();
                let at = at(x * 118.0, -152.0 + y * 26.0, 0.8 + y * 0.22);
                pen.fill(
                    &path("M0,-26 L8,-8 L27,-7 L12,6 L17,25 L0,14 L-17,25 L-12,6 L-27,-7 L-8,-8 Z"),
                    YELLOW,
                    at,
                );
            }
        }
        Above::Nuts => {
            for i in 0..3 {
                let way = (t * 0.75 + i as f32 / 3.0).fract();
                let x = between(-96.0, 96.0, way);
                let y = -40.0 - (way * PI).sin() * 176.0;
                let at = at(x, y, 1.0).pre_concat(Transform::from_rotate(t * 260.0));
                pen.fill(&oval(0.0, 0.0, 19.0, 25.0), 0xe3_cd_9d, at);
                pen.fill(&oval(3.0, 0.0, 9.0, 19.0), 0x9d_c2_4f, at);
            }
        }
        Above::Notes => {
            for i in 0..3 {
                let way = (t * 0.4 + i as f32 / 3.0).fract();
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                let at = at(
                    side * (96.0 + way * 60.0),
                    -70.0 - way * 140.0 + (t * 6.0).sin() * 5.0,
                    0.9,
                );
                let alpha = (way * (1.0 - way) * 6.0).min(1.0);
                let rgb = [ORANGE, HAND, BLUE][i];
                pen.faint_line(&path("M12,18 L12,-30 Q22,-26 32,-10"), rgb, 8.0, alpha, at);
                pen.faint(&oval(0.0, 20.0, 15.0, 11.0), rgb, alpha, at);
            }
        }
        Above::Exclamation => {
            let at = at(0.0, -198.0, 1.0 + 0.08 * (t * 12.0).sin());
            pen.line(&path("M0,-42 L0,10"), ORANGE, 19.0, at);
            pen.fill(&oval(0.0, 38.0, 11.0, 11.0), ORANGE, at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_has_colors_and_a_clear_background() {
        let pixels = draw(&Pose::default(), 0.0, 96);
        assert_eq!(pixels.len(), 96 * 96 * 4);
        assert_eq!(pixels[3], 0, "the corner is empty");
        let solid = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[3] == 255)
            .count();
        assert!(solid > 1500, "{solid}");
    }

    #[test]
    fn poses_blend_without_jumps() {
        let next = Pose {
            y: -50.0,
            prop: Prop::Book,
            ..Pose::default()
        };
        assert_eq!(Pose::default().towards(next, 1.0), next);
        let half = Pose::default().towards(next, 0.5);
        assert_eq!(half.y, -25.0);
        assert!(half.extra < 0.01, "the book starts small");
    }
}
