//! The small figure next to the send button. It shows what the model is doing in its think bubble.

use super::{
    draw::{Pen, boxed, oval, path},
    mood::Mood,
};
use serde::{Deserialize, Serialize};
use std::{
    f32::consts::{PI, TAU},
    fmt,
};
use tiny_skia::{Pixmap, Transform};

/// Who does the work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Worker {
    Robot,
    Professor,
    Alien,
    #[default]
    Suit,
    Brain,
    Ring,
}

impl Worker {
    pub const ALL: [Worker; 6] = [
        Worker::Robot,
        Worker::Professor,
        Worker::Alien,
        Worker::Suit,
        Worker::Brain,
        Worker::Ring,
    ];
}

impl fmt::Display for Worker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Worker::Robot => "Robot",
            Worker::Professor => "Professor",
            Worker::Alien => "Alien",
            Worker::Suit => "Space suit",
            Worker::Brain => "Brain",
            Worker::Ring => "Symbol",
        })
    }
}

/// The colours of the think bubble, which come from the theme.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ink {
    pub paper: u32,
    pub edge: u32,
    pub sign: u32,
}

const DARK: u32 = 0x17_18_1c;
const WHITE: u32 = 0xff_ff_ff;
const ORANGE: u32 = 0xf0_8c_3a;

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// How the face and the body are at one moment.
struct Act {
    hop: f32,
    tilt: f32,
    squash: f32,
    look: (f32, f32),
    lids: f32,
    happy: bool,
    /// From -1 (sad) to 1 (happy), and how far the mouth is open.
    smile: f32,
    open: f32,
    /// How fast lamps blink.
    glow: f32,
}

fn act(mood: Mood, t: f32) -> Act {
    let wave = |s: f32| (t / s * TAU).sin();
    let bounce = |s: f32| (t / s * PI).sin().abs();
    let blink = if (t % 3.3) > 3.16 { 0.1 } else { 1.0 };
    let calm = Act {
        hop: 0.0,
        tilt: 1.5 * wave(3.1),
        squash: 1.0 + 0.02 * wave(1.9),
        look: (-0.5, -0.6),
        lids: blink,
        happy: false,
        smile: 0.5,
        open: 0.0,
        glow: 0.5 + 0.5 * wave(1.6),
    };
    match mood {
        Mood::Loading => Act {
            squash: 1.0 + 0.07 * wave(0.7),
            look: (0.0, -0.2),
            smile: 0.0,
            glow: 0.5 + 0.5 * wave(0.5),
            ..calm
        },
        Mood::Reading | Mood::Looking => Act {
            look: ((t % 1.3) / 1.3 * 1.8 - 0.9, 0.1),
            smile: 0.2,
            ..calm
        },
        Mood::Puzzled => Act {
            tilt: -9.0 + 4.0 * wave(1.8),
            look: (-0.7 + 0.4 * wave(1.4), -0.7),
            smile: -0.6,
            ..calm
        },
        Mood::Counting | Mood::Coding => Act {
            hop: 7.0 * bounce(0.36),
            look: (-0.6 + 0.3 * wave(1.1), -0.5),
            smile: 0.3,
            glow: 0.5 + 0.5 * wave(0.36),
            ..calm
        },
        Mood::Idea => Act {
            hop: 34.0 * bounce(0.55),
            squash: 0.96 + 0.08 * bounce(0.55),
            lids: 1.2,
            smile: 1.0,
            open: 0.8,
            glow: 1.0,
            ..calm
        },
        Mood::Writing => Act {
            hop: 4.0 * bounce(0.3),
            tilt: 4.0 * wave(1.2),
            look: (0.6 * wave(1.2), 0.7),
            ..calm
        },
        Mood::Done => Act {
            hop: 42.0 * bounce(0.5),
            squash: 0.95 + 0.1 * bounce(0.5),
            happy: true,
            smile: 1.0,
            open: 0.7,
            glow: 1.0,
            ..calm
        },
        Mood::Oops => Act {
            tilt: 7.0 * wave(0.9),
            look: (0.0, 0.5),
            smile: -1.0,
            glow: 0.0,
            ..calm
        },
        _ => calm,
    }
}

/// Draws one picture, like the function with the same name for the pista.
pub fn draw(worker: Worker, mood: Mood, ink: Ink, t: f32, size: u32) -> Vec<u8> {
    let Some(pixels) = Pixmap::new(size.max(1), size.max(1)) else {
        return Vec::new();
    };
    let mut pen = Pen::new(pixels);
    let scale = size as f32 / 512.0;
    let screen = Transform::from_scale(scale, scale).pre_translate(256.0, 256.0);
    let act = act(mood, t);

    pen.faint(
        &oval(92.0, 236.0, 88.0 * (1.0 - act.hop / 110.0), 11.0),
        0,
        0.3,
        screen,
    );
    let body = screen
        .pre_translate(92.0, 232.0 - act.hop)
        .pre_concat(Transform::from_rotate(act.tilt))
        .pre_scale(1.0 / act.squash, act.squash);
    // The ground is at 0, and a figure is about 300 high and 260 wide.
    match worker {
        Worker::Robot => robot(&mut pen, &act, body),
        Worker::Professor => professor(&mut pen, &act, body.pre_scale(0.93, 0.93)),
        Worker::Alien => alien(&mut pen, &act, t, body),
        Worker::Suit => suit(&mut pen, &act, body),
        Worker::Brain => brain(&mut pen, &act, body),
        Worker::Ring => ring(&mut pen, &act, t, body.pre_scale(0.93, 0.93)),
    }

    bubble(&mut pen, mood, ink, t, screen);
    pen.finish()
}

fn feet(pen: &mut Pen, x: f32, color: u32, at: Transform) {
    for side in [-1.0, 1.0] {
        pen.fill(&oval(side * x, -14.0, 31.0, 17.0), color, at);
    }
}

fn eyes(pen: &mut Pen, act: &Act, x: f32, size: f32, color: u32, shine: bool, at: Transform) {
    let at = at.pre_translate(act.look.0 * size * 0.55, act.look.1 * size * 0.45);
    for side in [-1.0, 1.0] {
        let x = side * x;
        if act.happy || act.lids < 0.2 {
            let up = if act.happy { -size * 1.1 } else { size * 0.3 };
            pen.line(
                &path(&format!("M{},0 Q{x},{up} {},0", x - size, x + size)),
                color,
                size * 0.5,
                at,
            );
            continue;
        }
        pen.fill(&oval(x, 0.0, size, size * 1.3 * act.lids), color, at);
        if shine {
            pen.fill(
                &oval(x + size * 0.3, -size * 0.5, size * 0.36, size * 0.36),
                WHITE,
                at,
            );
        }
    }
}

fn mouth(pen: &mut Pen, act: &Act, width: f32, color: u32, at: Transform) {
    if act.open > 0.3 {
        pen.fill(
            &path(&format!(
                "M{0},0 L{width},0 Q{width},{1} 0,{1} Q{0},{1} {0},0 Z",
                -width,
                width * 1.3 * act.open
            )),
            color,
            at,
        );
        return;
    }
    let bend = act.smile * width * 0.9;
    pen.line(
        &path(&format!(
            "M{},{1} Q0,{2} {width},{1}",
            -width,
            -bend * 0.4,
            bend
        )),
        color,
        width * 0.42,
        at,
    );
}

fn robot(pen: &mut Pen, act: &Act, at: Transform) {
    feet(pen, 52.0, 0x7d_84_94, at);
    pen.line(&path("M0,-226 L0,-276"), 0x9a_a1_b0, 13.0, at);
    pen.faint(&oval(0.0, -286.0, 42.0, 42.0), ORANGE, 0.35 * act.glow, at);
    pen.fill(&oval(0.0, -286.0, 22.0, 22.0), ORANGE, at);
    for side in [-1.0, 1.0] {
        pen.fill(
            &boxed(side * 126.0 - 16.0, -156.0, 32.0, 62.0, 14.0),
            0x9a_a1_b0,
            at,
        );
    }
    pen.fill(&boxed(-122.0, -232.0, 244.0, 212.0, 74.0), 0xc3_c9_d6, at);
    pen.fill(&boxed(-122.0, -238.0, 244.0, 204.0, 74.0), 0xee_f1_f7, at);
    pen.fill(&boxed(-94.0, -204.0, 188.0, 132.0, 50.0), DARK, at);
    let face = at.pre_translate(0.0, -146.0);
    eyes(pen, act, 40.0, 19.0, ORANGE, false, face);
    mouth(pen, act, 17.0, ORANGE, face.pre_translate(0.0, 38.0));
}

fn professor(pen: &mut Pen, act: &Act, at: Transform) {
    feet(pen, 40.0, 0x4a_3a_30, at);
    // The coat, the shirt and a bow tie.
    pen.fill(
        &path("M-74,-20 Q-86,-96 -46,-116 L46,-116 Q86,-96 74,-20 Z"),
        0xf1_f3_f7,
        at,
    );
    pen.fill(&path("M-22,-118 L22,-118 L0,-44 Z"), 0x8f_b8_e8, at);
    pen.line(&path("M0,-44 L0,-20"), 0xc6_cc_d8, 6.0, at);
    pen.fill(
        &path("M0,-96 L-30,-112 L-30,-80 Z M0,-96 L30,-112 L30,-80 Z"),
        ORANGE,
        at,
    );
    // Wild white hair on both sides of a big head.
    for side in [-1.0, 1.0] {
        for (x, y, r) in [
            (102.0, -196.0, 32.0),
            (108.0, -232.0, 28.0),
            (98.0, -164.0, 26.0),
            (94.0, -264.0, 24.0),
        ] {
            pen.fill(&oval(side * x, y, r, r), 0xe6_e9_f0, at);
        }
    }
    pen.fill(&oval(0.0, -204.0, 108.0, 100.0), 0xf5_c9_a3, at);
    pen.faint(&oval(-34.0, -274.0, 34.0, 14.0), WHITE, 0.45, at);
    let face = at.pre_translate(act.look.0 * 6.0, -200.0 + act.look.1 * 5.0);
    for side in [-1.0, 1.0] {
        pen.fill(&oval(side * 44.0, 0.0, 38.0, 38.0), WHITE, face);
    }
    eyes(pen, act, 44.0, 15.0, DARK, true, face);
    for side in [-1.0, 1.0] {
        pen.line(&oval(side * 44.0, 0.0, 38.0, 38.0), 0x3a_3d_48, 9.0, face);
        pen.line(
            &path(&format!(
                "M{},-54 Q{},-68 {},-56",
                side * 24.0,
                side * 44.0,
                side * 66.0
            )),
            0xe6_e9_f0,
            13.0,
            face,
        );
    }
    pen.line(&path("M-6,-4 L6,-4"), 0x3a_3d_48, 9.0, face);
    pen.fill(&oval(0.0, 22.0, 13.0, 11.0), 0xe8_a8_80, face);
    mouth(pen, act, 18.0, 0x7a_3b_33, face.pre_translate(0.0, 52.0));
}

fn alien(pen: &mut Pen, act: &Act, t: f32, at: Transform) {
    feet(pen, 54.0, 0x6a_4f_c4, at);
    let sway = 9.0 * (t * 3.0).sin();
    for side in [-1.0, 1.0] {
        let tip = side * 82.0 + sway;
        pen.line(
            &path(&format!(
                "M{},-200 Q{},-250 {tip},-272",
                side * 44.0,
                side * 52.0
            )),
            0x8b_6c_ea,
            15.0,
            at,
        );
        pen.fill(&oval(tip, -276.0, 20.0, 20.0), 0xff_c8_5a, at);
    }
    pen.fill(
        &path("M0,-232 C86,-232 126,-160 122,-84 C119,-34 78,-14 0,-14 C-78,-14 -119,-34 -122,-84 C-126,-160 -86,-232 0,-232 Z"),
        0x8b_6c_ea,
        at,
    );
    pen.faint(&oval(0.0, -56.0, 74.0, 36.0), 0xc9_b8_ff, 0.45, at);
    for (x, y, r) in [
        (-88.0, -120.0, 9.0),
        (92.0, -104.0, 11.0),
        (80.0, -140.0, 6.0),
    ] {
        pen.faint(&oval(x, y, r, r), 0x5c_41_b8, 0.5, at);
    }
    let face = at.pre_translate(0.0, -144.0);
    if act.happy || act.lids < 0.2 {
        let up = if act.happy { -62.0 } else { 18.0 };
        pen.line(&path(&format!("M-46,4 Q0,{up} 46,4")), DARK, 16.0, face);
    } else {
        pen.fill(&oval(0.0, 0.0, 58.0, 56.0), WHITE, face);
        let (x, y) = (act.look.0 * 22.0, act.look.1 * 20.0);
        pen.fill(&oval(x, y, 30.0, 31.0), 0x2b_1d_5c, face);
        pen.fill(&oval(x + 10.0, y - 12.0, 10.0, 10.0), WHITE, face);
    }
    let lips = at.pre_translate(0.0, -66.0);
    mouth(pen, act, 24.0, DARK, lips);
}

fn suit(pen: &mut Pen, act: &Act, at: Transform) {
    feet(pen, 48.0, 0x4d_52_5e, at);
    pen.fill(&boxed(-84.0, -112.0, 168.0, 96.0, 38.0), ORANGE, at);
    pen.fill(&boxed(-84.0, -48.0, 168.0, 18.0, 8.0), 0x4d_52_5e, at);
    for side in [-1.0, 1.0] {
        pen.fill(&oval(side * 90.0, -74.0, 24.0, 30.0), 0x6a_70_7e, at);
    }
    // A lamp on the chest.
    pen.faint(
        &oval(0.0, -72.0, 24.0, 24.0),
        0x6f_e3_ff,
        0.4 * act.glow,
        at,
    );
    pen.fill(&oval(0.0, -72.0, 13.0, 13.0), 0x6f_e3_ff, at);
    pen.fill(&boxed(-74.0, -122.0, 148.0, 24.0, 12.0), 0x6a_70_7e, at);
    pen.fill(&oval(0.0, -198.0, 118.0, 102.0), 0xd9_74_26, at);
    pen.fill(&oval(0.0, -204.0, 114.0, 97.0), ORANGE, at);
    pen.fill(&boxed(-14.0, -304.0, 28.0, 38.0, 12.0), 0x4d_52_5e, at);
    pen.fill(&boxed(-92.0, -246.0, 184.0, 102.0, 48.0), 0x4d_52_5e, at);
    pen.fill(&boxed(-82.0, -237.0, 164.0, 84.0, 40.0), 0x10_2a_38, at);
    let face = at.pre_translate(0.0, -200.0);
    eyes(pen, act, 34.0, 16.0, 0x8f_ec_ff, false, face);
    mouth(pen, act, 13.0, 0x8f_ec_ff, face.pre_translate(0.0, 28.0));
    pen.faint_line(&path("M-62,-208 Q-58,-226 -38,-228"), WHITE, 9.0, 0.55, at);
}

fn brain(pen: &mut Pen, act: &Act, at: Transform) {
    feet(pen, 48.0, 0xd8_6f_8c, at);
    for (x, y, rx, ry) in [
        (-62.0, -176.0, 66.0, 62.0),
        (62.0, -176.0, 66.0, 62.0),
        (-84.0, -112.0, 56.0, 60.0),
        (84.0, -112.0, 56.0, 60.0),
        (-34.0, -214.0, 52.0, 42.0),
        (34.0, -214.0, 52.0, 42.0),
        (0.0, -102.0, 98.0, 78.0),
    ] {
        pen.fill(&oval(x, y, rx, ry), 0xf5_9a_b0, at);
    }
    for fold in [
        "M0,-250 Q-10,-222 2,-196",
        "M-94,-196 Q-70,-214 -52,-192 Q-42,-174 -20,-184",
        "M94,-196 Q70,-214 52,-192 Q42,-174 20,-184",
        "M-122,-132 Q-106,-150 -90,-134",
        "M122,-132 Q106,-150 90,-134",
        "M-54,-236 Q-38,-226 -40,-210",
        "M54,-236 Q38,-226 40,-210",
    ] {
        pen.line(&path(fold), 0xd8_6f_8c, 10.0, at);
    }
    let face = at.pre_translate(0.0, -114.0);
    eyes(pen, act, 40.0, 17.0, DARK, true, face);
    for side in [-1.0, 1.0] {
        pen.faint(&oval(side * 74.0, 28.0, 17.0, 11.0), 0xe5_54_78, 0.5, face);
    }
    mouth(pen, act, 17.0, 0x5c_1f_33, face.pre_translate(0.0, 36.0));
}

/// Only thin lines, like a sign in a game.
fn ring(pen: &mut Pen, act: &Act, t: f32, at: Transform) {
    let at = at.pre_translate(0.0, -132.0);
    pen.faint(
        &oval(0.0, 0.0, 118.0, 118.0),
        ORANGE,
        0.08 + 0.1 * act.glow,
        at,
    );
    pen.line(&oval(0.0, 0.0, 114.0, 114.0), ORANGE, 15.0, at);
    // Two arcs turn around it.
    let turn = at.pre_concat(Transform::from_rotate(t * 70.0));
    for side in [1.0, -1.0] {
        pen.line(
            &path(&format!(
                "M{},{} Q{},{} {},{}",
                side * 143.0,
                side * -42.0,
                side * 156.0,
                0.0,
                side * 143.0,
                side * 42.0
            )),
            ORANGE,
            11.0,
            turn,
        );
    }
    eyes(
        pen,
        act,
        40.0,
        17.0,
        ORANGE,
        false,
        at.pre_translate(0.0, -12.0),
    );
    mouth(pen, act, 20.0, ORANGE, at.pre_translate(0.0, 44.0));
}

/// The think bubble with a sign for the work.
fn bubble(pen: &mut Pen, mood: Mood, ink: Ink, t: f32, screen: Transform) {
    // It appears again with every new sign.
    let grown =
        0.3 + 0.7 * smooth(t / 0.22) + 0.05 * (smooth(t / 0.22) * (1.0 - smooth((t - 0.2) / 0.2)));
    let float = 5.0 * (t * 2.1).sin();
    for (x, y, r) in [(-34.0, -26.0, 13.0), (-62.0, -54.0 + float * 0.5, 20.0)] {
        pen.fill(&oval(x, y, r, r), ink.paper, screen);
        pen.line(&oval(x, y, r, r), ink.edge, 9.0, screen);
    }
    let at = screen
        .pre_translate(-128.0, -150.0 + float)
        .pre_scale(grown, grown);
    let cloud = boxed(-110.0, -82.0, 220.0, 164.0, 80.0);
    pen.fill(&cloud, ink.paper, at);
    pen.line(&cloud, ink.edge, 9.0, at);

    let c = ink.sign;
    let line = |pen: &mut Pen, text: &str, width: f32| pen.line(&path(text), c, width, at);
    match mood {
        Mood::Loading => {
            // Fills up again and again.
            let full = (t % 1.4) / 1.4;
            pen.faint(&boxed(-70.0, -16.0, 140.0, 32.0, 16.0), c, 0.25, at);
            let width = 32.0 + 108.0 * smooth(full);
            pen.fill(&boxed(-70.0, -16.0, width, 32.0, 16.0), c, at);
        }
        Mood::Reading => {
            for (i, end) in [(0, 62.0), (1, 40.0), (2, 56.0)] {
                let share = smooth(((t % 2.0) - i as f32 * 0.45) / 0.45);
                let y = -36.0 + 36.0 * i as f32;
                if share > 0.02 {
                    let x = -62.0 + (end + 62.0) * share;
                    line(pen, &format!("M-62,{y} L{x},{y}"), 16.0);
                }
            }
        }
        Mood::Looking => {
            line(pen, "M-70,0 Q0,-74 70,0 Q0,74 -70,0 Z", 14.0);
            pen.fill(&oval(26.0 * (t * 2.4).sin(), 0.0, 20.0, 20.0), c, at);
        }
        Mood::Puzzled => {
            line(pen, "M-28,-22 C-28,-66 34,-62 30,-22 C28,2 0,2 0,24", 17.0);
            pen.fill(&oval(0.0, 52.0, 11.0, 11.0), c, at);
        }
        Mood::Counting => match (t / 0.55) as u32 % 4 {
            0 => {
                line(pen, "M-40,0 L40,0", 17.0);
                line(pen, "M0,-40 L0,40", 17.0);
            }
            1 => {
                line(pen, "M-32,-32 L32,32", 17.0);
                line(pen, "M-32,32 L32,-32", 17.0);
            }
            2 => {
                line(pen, "M-42,0 L42,0", 17.0);
                pen.fill(&oval(0.0, -36.0, 12.0, 12.0), c, at);
                pen.fill(&oval(0.0, 36.0, 12.0, 12.0), c, at);
            }
            _ => {
                line(pen, "M-40,-19 L40,-19", 17.0);
                line(pen, "M-40,19 L40,19", 17.0);
            }
        },
        Mood::Coding => {
            line(pen, "M-42,-36 L-76,0 L-42,36", 16.0);
            line(pen, "M42,-36 L76,0 L42,36", 16.0);
            if t % 0.9 < 0.6 {
                line(pen, "M14,-44 L-14,44", 16.0);
            }
        }
        Mood::Planning => {
            for i in 0..2 {
                let y = -28.0 + 56.0 * i as f32;
                if t % 2.4 > 0.4 + 0.7 * i as f32 {
                    line(
                        pen,
                        &format!("M-70,{y} L-56,{} L-34,{}", y + 14.0, y - 14.0),
                        13.0,
                    );
                }
                line(pen, &format!("M0,{y} L66,{y}"), 14.0);
            }
        }
        Mood::Idea => {
            pen.fill(&oval(0.0, -18.0, 38.0, 38.0), 0xff_c9_3c, at);
            pen.fill(&boxed(-20.0, 10.0, 40.0, 24.0, 6.0), 0xff_c9_3c, at);
            line(pen, "M-16,48 L16,48", 12.0);
            for angle in [-150.0_f32, -90.0, -30.0] {
                let (y, x) = angle.to_radians().sin_cos();
                let far = 62.0 + 5.0 * (t * 9.0).sin();
                line(
                    pen,
                    &format!(
                        "M{},{} L{},{}",
                        x * 52.0,
                        y * 52.0 - 18.0,
                        x * far,
                        y * far - 18.0
                    ),
                    9.0,
                );
            }
        }
        Mood::Writing => {
            let x = -56.0 + 112.0 * ((t % 1.3) / 1.3);
            line(pen, &format!("M-62,44 L{x},44"), 13.0);
            line(pen, &format!("M{x},28 L{},-34", x * 0.6 + 30.0), 21.0);
        }
        Mood::Done => {
            let share = smooth(t / 0.4);
            line(pen, "M-46,4 L-14,36", 19.0);
            if share > 0.3 {
                line(
                    pen,
                    &format!("M-14,36 L{},{}", -14.0 + 64.0 * share, 36.0 - 72.0 * share),
                    19.0,
                );
            }
        }
        Mood::Oops => {
            line(pen, "M0,-48 L0,12", 20.0);
            pen.fill(&oval(0.0, 46.0, 12.0, 12.0), c, at);
        }
        _ => {
            for i in 0..3 {
                let x = -48.0 + 48.0 * i as f32;
                let up = (t * 5.0 - i as f32 * 0.8).sin().max(0.0);
                pen.fill(&oval(x, -16.0 * up, 16.0, 16.0), c, at);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INK: Ink = Ink {
        paper: 0x1e_1e_21,
        edge: 0x8a_8a_92,
        sign: ORANGE,
    };

    #[test]
    fn every_worker_moves_and_fits_into_its_picture() {
        for worker in Worker::ALL {
            for mood in Mood::ALL {
                let picture = |t| draw(worker, mood, INK, t, 96);
                let first = picture(0.5);
                assert_eq!(first.len(), 96 * 96 * 4);
                assert_ne!(first, picture(0.8), "{worker} stands still in {mood:?}");
                // Nothing is cut off at the sides. The feet may touch the ground.
                for t in [0.1, 0.25, 0.6, 1.1, 1.9] {
                    let picture = picture(t);
                    let empty = |x: usize, y: usize| picture[(y * 96 + x) * 4 + 3] < 90;
                    let free = (0..96).all(|i| empty(0, i) && empty(95, i) && empty(i, 0));
                    assert!(free, "{worker} is cut off in {mood:?} at {t}");
                }
            }
        }
    }

    #[test]
    fn the_bubble_shows_the_work() {
        let picture = |mood| draw(Worker::Suit, mood, INK, 1.0, 96);
        assert_ne!(picture(Mood::Counting), picture(Mood::Coding));
        assert_ne!(picture(Mood::Thinking), picture(Mood::Puzzled));
    }
}
