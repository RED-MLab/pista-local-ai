//! What the pista does: its moods, how it moves in each of them, and how to tell from the thoughts
//! of a model which one fits.

use super::draw::{Above, Eyes, Mouth, Pose, Prop};
use std::f32::consts::TAU;

/// What the pista is busy with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Mood {
    /// Stands around, breathes and blinks.
    #[default]
    Idle,
    // What a model can be doing.
    Loading,
    Reading,
    Looking,
    Thinking,
    Puzzled,
    Counting,
    Coding,
    Planning,
    Idea,
    Writing,
    Done,
    Oops,
    // What the one in the corner does for fun.
    Wave,
    LookAround,
    Dance,
    Juggle,
    Drink,
    Stretch,
    Hide,
    Sleep,
    Surprised,
    /// Worried, but it goes on talking.
    Nervous,
    /// Points at what the mouse is over.
    Point,
}

impl Mood {
    pub const ALL: [Mood; 24] = [
        Mood::Idle,
        Mood::Loading,
        Mood::Reading,
        Mood::Looking,
        Mood::Thinking,
        Mood::Puzzled,
        Mood::Counting,
        Mood::Coding,
        Mood::Planning,
        Mood::Idea,
        Mood::Writing,
        Mood::Done,
        Mood::Oops,
        Mood::Wave,
        Mood::LookAround,
        Mood::Dance,
        Mood::Juggle,
        Mood::Drink,
        Mood::Stretch,
        Mood::Hide,
        Mood::Sleep,
        Mood::Surprised,
        Mood::Nervous,
        Mood::Point,
    ];

    /// Things to do while nothing happens, and how many seconds each takes.
    pub const PASTIMES: [(Mood, f32); 8] = [
        (Mood::LookAround, 4.0),
        (Mood::Dance, 5.0),
        (Mood::Juggle, 5.5),
        (Mood::Drink, 5.0),
        (Mood::Stretch, 3.0),
        (Mood::Hide, 4.0),
        (Mood::Wave, 2.5),
        (Mood::Reading, 6.0),
    ];

    /// Whether it belongs to a model that thinks.
    pub fn is_thinking(self) -> bool {
        matches!(
            self,
            Mood::Thinking
                | Mood::Puzzled
                | Mood::Counting
                | Mood::Coding
                | Mood::Planning
                | Mood::Idea
        )
    }

    /// How many pictures it needs in a second. Fewer save power.
    pub fn frames(self) -> f32 {
        match self {
            Mood::Idle | Mood::Sleep => 10.0,
            Mood::Thinking | Mood::Reading | Mood::Planning | Mood::Drink => 14.0,
            _ => 20.0,
        }
    }

    /// Where every part is after `t` seconds in this mood.
    pub fn pose(self, t: f32) -> Pose {
        let wave = |seconds: f32| (t / seconds * TAU).sin();
        // Goes up and down like a ball.
        let hop = |seconds: f32| (t / seconds * TAU / 2.0).sin().abs();
        let breath = Pose {
            stretch: 1.0 + 0.012 * wave(2.8),
            lids: blink(t),
            left: (-118.0, 128.0 + 3.0 * wave(2.8)),
            right: (118.0, 128.0 + 3.0 * wave(2.8)),
            ..Pose::default()
        };
        match self {
            Mood::Idle => Pose {
                tilt: 1.6 * wave(5.6),
                look: (0.35 * wave(7.3), 0.12 * wave(4.1)),
                ..breath
            },
            Mood::Loading => {
                // Lifts a weight, slowly up and quickly down.
                let round = (t % 1.9) / 1.9;
                let up = if round < 0.6 {
                    smooth(round / 0.6)
                } else {
                    1.0 - smooth((round - 0.6) / 0.4)
                };
                let y = 70.0 - 250.0 * up;
                let shake = if (0.35..0.7).contains(&round) {
                    (t * 46.0).sin() * 3.0
                } else {
                    0.0
                };
                Pose {
                    x: shake,
                    stretch: 0.95 + 0.07 * up,
                    left: (-112.0, y),
                    right: (112.0, y),
                    prop: Prop::Weight,
                    worry: 0.25 - 0.9 * up,
                    sweat: (round * 1.6).min(1.0) * 0.9,
                    mouth: if up > 0.3 {
                        Mouth::Open(0.35)
                    } else {
                        Mouth::Flat
                    },
                    lids: 1.0 - 0.5 * up,
                    ..breath
                }
            }
            Mood::Reading => Pose {
                // The eyes go along the lines and jump back.
                look: ((t % 1.4) / 1.4 * 1.6 - 0.8, 0.95),
                tilt: 1.5 * wave(4.2),
                left: (-104.0, 128.0),
                right: (104.0, 128.0),
                prop: Prop::Book,
                mouth: Mouth::Flat,
                ..breath
            },
            Mood::Looking => {
                let x = 40.0 * wave(3.0);
                Pose {
                    tilt: 7.0 * wave(3.0),
                    look: (0.9 * wave(3.0), 0.2),
                    right: (72.0 + x, 40.0 + 10.0 * wave(1.5)),
                    lids: 1.2,
                    prop: Prop::Glass,
                    mouth: Mouth::Open(0.2),
                    ..breath
                }
            }
            Mood::Thinking => Pose {
                tilt: 5.0 * wave(5.0),
                look: (0.65, -0.95),
                right: (46.0 + 4.0 * wave(1.3), 14.0 + 3.0 * wave(1.3)),
                left: (-30.0, 104.0),
                above: Above::Dots,
                mouth: Mouth::Flat,
                worry: 0.25,
                feet: (0.0, 13.0 * (wave(0.7)).max(0.0)),
                ..breath
            },
            Mood::Puzzled => Pose {
                tilt: -9.0 + 3.0 * wave(2.4),
                look: (-0.7 + 0.3 * wave(1.7), -0.7),
                // It scratches its head.
                left: (-72.0 + 11.0 * wave(0.34), -158.0 + 5.0 * wave(0.34)),
                above: Above::Question,
                mouth: Mouth::Wavy,
                worry: 0.85,
                sweat: 0.7,
                ..breath
            },
            Mood::Counting => Pose {
                look: (0.7 * wave(1.9), 0.7),
                left: (-72.0 + 14.0 * wave(0.9), 92.0),
                right: (72.0 + 14.0 * wave(0.75), 122.0),
                prop: Prop::Abacus,
                above: Above::Maths,
                mouth: Mouth::Open(0.15 + 0.25 * hop(0.5)),
                ..breath
            },
            Mood::Coding => Pose {
                look: (0.5 * wave(2.1), 0.75),
                left: (-62.0, 108.0 - 17.0 * hop(0.31)),
                right: (62.0, 108.0 - 17.0 * hop(0.23)),
                prop: Prop::Laptop,
                above: Above::Code,
                mouth: Mouth::Smile,
                worry: -0.35,
                ..breath
            },
            Mood::Planning => Pose {
                look: (0.1, 0.8),
                left: (-84.0, 112.0),
                right: (62.0 + 8.0 * wave(0.9), 92.0 + 15.0 * wave(2.0)),
                prop: Prop::Checklist,
                mouth: Mouth::Smile,
                ..breath
            },
            Mood::Idea => Pose {
                y: -36.0 * hop(0.62),
                stretch: 0.97 + 0.08 * hop(0.62),
                left: (-128.0, -78.0 - 12.0 * hop(0.62)),
                right: (128.0, -78.0 - 12.0 * hop(0.62)),
                lids: 1.2,
                above: Above::Bulb,
                mouth: Mouth::Open(0.75),
                shell: 25.0,
                ..breath
            },
            Mood::Writing => {
                // The hand goes along the line and back to its start.
                let line = (t % 1.7) / 1.7;
                let x = if line < 0.86 {
                    -60.0 + 120.0 * line / 0.86
                } else {
                    60.0 - 120.0 * (line - 0.86) / 0.14
                };
                Pose {
                    look: (x / 75.0, 0.95),
                    tilt: x * 0.035,
                    right: (x, 132.0 + 5.0 * (t * 21.0).sin()),
                    left: (-104.0, 146.0),
                    prop: Prop::Pencil,
                    ..breath
                }
            }
            Mood::Done => Pose {
                y: -52.0 * hop(0.56),
                stretch: 0.94 + 0.12 * hop(0.56),
                left: (-126.0, -96.0 + 16.0 * wave(0.28)),
                right: (126.0, -96.0 - 16.0 * wave(0.28)),
                eyes: Eyes::Happy,
                above: Above::Confetti,
                mouth: Mouth::Open(0.8),
                shell: 27.0,
                ..breath
            },
            Mood::Oops => Pose {
                tilt: 8.0 * wave(1.5),
                x: 7.0 * wave(1.5),
                eyes: Eyes::Dizzy,
                above: Above::Stars,
                mouth: Mouth::Wavy,
                left: (-124.0, 146.0),
                right: (124.0, 146.0),
                shell: 28.0,
                ..breath
            },
            Mood::Wave => Pose {
                tilt: -4.0 + 2.0 * wave(1.0),
                right: (142.0 + 30.0 * wave(0.42), -92.0 + 7.0 * wave(0.21)),
                eyes: Eyes::Happy,
                mouth: Mouth::Open(0.6),
                ..breath
            },
            Mood::LookAround => Pose {
                look: (wave(3.2), -0.25),
                tilt: 9.0 * wave(3.2),
                // A hand above the eyes keeps the sun away.
                left: (-74.0, -128.0),
                mouth: Mouth::Flat,
                lids: 1.0,
                ..breath
            },
            Mood::Dance => Pose {
                x: 20.0 * wave(0.96),
                y: -15.0 * hop(0.48),
                tilt: 12.0 * wave(0.96),
                left: (-122.0, 20.0 - 90.0 * wave(0.96)),
                right: (122.0, 20.0 + 90.0 * wave(0.96)),
                feet: (22.0 * wave(0.96).max(0.0), 22.0 * (-wave(0.96)).max(0.0)),
                eyes: Eyes::Happy,
                above: Above::Notes,
                shell: 21.0 + 6.0 * hop(0.48),
                ..breath
            },
            Mood::Juggle => Pose {
                look: (0.8 * wave(1.33), -0.9),
                left: (-118.0, 4.0 + 22.0 * wave(0.44)),
                right: (118.0, 4.0 - 22.0 * wave(0.44)),
                above: Above::Nuts,
                mouth: Mouth::Open(0.25),
                feet: (0.0, 9.0 * hop(0.8)),
                ..breath
            },
            Mood::Drink => {
                let sip = smooth(((t % 3.4) - 1.2).clamp(0.0, 0.5) * 2.0)
                    * (1.0 - smooth(((t % 3.4) - 2.3).clamp(0.0, 0.5) * 2.0));
                Pose {
                    right: (112.0 - 62.0 * sip, 76.0 - 82.0 * sip),
                    tilt: -5.0 * sip,
                    lids: 1.0 - sip,
                    prop: Prop::Cup,
                    ..breath
                }
            }
            Mood::Stretch => {
                let up =
                    smooth((t / 0.9).min(1.0)) * (1.0 - smooth(((t - 2.1) / 0.8).clamp(0.0, 1.0)));
                Pose {
                    stretch: 1.0 + 0.12 * up,
                    left: (-118.0 + 34.0 * up, 128.0 - 312.0 * up),
                    right: (118.0 - 34.0 * up, 128.0 - 312.0 * up),
                    lids: 1.0 - up,
                    mouth: Mouth::Open(0.15 + 0.75 * up),
                    ..breath
                }
            }
            Mood::Hide => {
                // It closes its shell, waits, peeks and comes out again.
                let closed =
                    smooth((t / 0.35).min(1.0)) * (1.0 - smooth(((t - 3.2) / 0.5).clamp(0.0, 1.0)));
                let peek = smooth(((t - 1.5) / 0.4).clamp(0.0, 1.0));
                Pose {
                    shell: 21.0 - 24.0 * closed + 9.0 * peek * closed,
                    stretch: 1.0 - 0.08 * closed,
                    left: (-118.0 + 40.0 * closed, 128.0 - 40.0 * closed),
                    right: (118.0 - 40.0 * closed, 128.0 - 40.0 * closed),
                    look: (peek * wave(1.1), 0.0),
                    lids: 1.15,
                    x: if peek < 0.1 {
                        closed * (t * 40.0).sin() * 2.5
                    } else {
                        0.0
                    },
                    mouth: Mouth::Flat,
                    worry: 0.6 * closed,
                    ..breath
                }
            }
            Mood::Sleep => Pose {
                stretch: 0.94 + 0.028 * wave(3.6),
                tilt: 6.0 + 1.5 * wave(3.6),
                lids: 0.0,
                above: Above::Sleep,
                mouth: Mouth::Open(0.13 + 0.1 * (wave(3.6) + 1.0)),
                shell: 14.0,
                left: (-60.0, 122.0),
                right: (60.0, 122.0),
                ..breath
            },
            Mood::Surprised => Pose {
                y: -40.0 * (1.0 - (t / 0.45 * 2.0 - 1.0).powi(2)).max(0.0) * f32::from(t < 0.45),
                lids: 1.25,
                worry: 0.8,
                left: (-122.0, -40.0),
                right: (122.0, -40.0),
                above: Above::Exclamation,
                mouth: Mouth::Open(0.65),
                shell: 26.0,
                ..breath
            },
            Mood::Nervous => Pose {
                x: 2.5 * (t * 34.0).sin(),
                tilt: 3.0 * wave(1.9),
                look: (0.7 * wave(1.3), 0.1),
                left: (-34.0 - 7.0 * wave(0.3), 96.0),
                right: (34.0 + 7.0 * wave(0.3), 96.0),
                worry: 0.95,
                sweat: 0.55 + 0.45 * wave(1.6),
                mouth: Mouth::Wavy,
                ..breath
            },
            Mood::Point => Pose {
                tilt: -7.0 + 1.5 * wave(1.8),
                look: (-0.95, 0.35),
                left: (-172.0 - 9.0 * hop(0.6), 36.0),
                right: (92.0, 92.0),
                mouth: Mouth::Smile,
                ..breath
            },
        }
    }
}

/// Lets a pose talk. `loud` is how far the mouth is open right now.
pub fn talking(mut pose: Pose, t: f32, loud: f32) -> Pose {
    pose.mouth = Mouth::Open(0.12 + 0.88 * loud);
    pose.tilt += 2.5 * (t * 4.1).sin();
    pose.stretch += 0.02 * loud;
    // A free hand helps to explain.
    if pose.prop == Prop::None && pose.right.1 > 60.0 {
        pose.right = (
            126.0 + 14.0 * (t * 3.3).sin(),
            30.0 + 34.0 * (t * 5.2).sin(),
        );
    }
    pose
}

/// How far the mouth is open when there is no sound to follow.
pub fn chatter(t: f32) -> f32 {
    let syllable = (t * 17.0).sin() * 0.5 + 0.5;
    let word = ((t * 3.1).sin() + (t * 4.7 + 1.0).sin()) * 0.35 + 0.6;
    (syllable * word).clamp(0.0, 1.0)
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The eyes close for a moment every few seconds, sometimes twice.
fn blink(t: f32) -> f32 {
    let t = t % 6.1;
    let near = |when: f32| ((t - when).abs() / 0.11).min(1.0);
    near(2.4).min(near(5.2)).min(near(5.5))
}

/// Words that tell what a thought is about. The first ones are checked first.
const SIGNS: [(Mood, &[&str]); 5] = [
    (
        Mood::Idea,
        &[
            "aha",
            "got it",
            "i see!",
            "that works",
            "makes sense",
            "the answer is",
            "so the answer",
            "great, ",
            "perfect",
            "found it",
            "eureka",
            "that's it",
            "this confirms",
        ],
    ),
    (
        Mood::Puzzled,
        &[
            "wait",
            "hmm",
            "actually,",
            "not sure",
            "confus",
            "unclear",
            "mistake",
            "that's wrong",
            "incorrect",
            "ambiguous",
            "strange",
            "doesn't make sense",
            "contradict",
            "let me re",
            "double-check",
            "double check",
            "perhaps i ",
        ],
    ),
    (
        Mood::Coding,
        &[
            "```",
            "function",
            "def ",
            "variable",
            "compile",
            "syntax",
            "python",
            "javascript",
            "rust",
            "html",
            "css",
            " code",
            "import ",
            "return ",
            "algorithm",
            "();",
            " api",
            "class ",
            "loop",
            "bug",
        ],
    ),
    (
        Mood::Counting,
        &[
            "calculat",
            "multipl",
            "divid",
            "subtract",
            " plus ",
            " minus ",
            " times ",
            "equation",
            " sum ",
            "percent",
            "square",
            "fraction",
            " = ",
            " + ",
            " × ",
            " * ",
            "derivative",
            "integral",
            "probabilit",
        ],
    ),
    (
        Mood::Planning,
        &[
            "first,",
            "step ",
            "steps",
            "plan",
            "outline",
            "structure",
            "bullet",
            "list of",
            "1. ",
            "2. ",
            "next,",
            "then i",
            "finally",
            "organi",
            "sections",
            "format the",
        ],
    ),
];

/// What the newest thoughts of a model are about.
pub fn from_thoughts(thoughts: &str) -> Mood {
    let start = thoughts.char_indices().rev().nth(170).map_or(0, |(i, _)| i);
    let text = thoughts[start..].to_lowercase();
    let mut best = (0, Mood::Thinking);
    for (mood, words) in SIGNS {
        let mut points: usize = words.iter().map(|w| text.matches(w).count()).sum();
        // Feelings are said once, but code and numbers are everywhere in the text.
        if points > 0 && matches!(mood, Mood::Idea | Mood::Puzzled) {
            points += 2;
        }
        if points > best.0 {
            best = (points, mood);
        }
    }
    // One word like "step" can be about anything.
    if best.0 < 2 { Mood::Thinking } else { best.1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thoughts_change_the_mood() {
        for (thoughts, mood) in [
            (
                "Okay, the user says hello. I should be friendly.",
                Mood::Thinking,
            ),
            ("Wait, that can't be right. Let me check.", Mood::Puzzled),
            ("So 12 * 4 = 48, and then 48 + 7 = 55", Mood::Counting),
            (
                "I'll write a Python function that will return the list",
                Mood::Coding,
            ),
            (
                "First, an intro. Next, the main steps, then I add an outline",
                Mood::Planning,
            ),
            ("Aha, so the answer is simple", Mood::Idea),
            ("", Mood::Thinking),
        ] {
            assert_eq!(from_thoughts(thoughts), mood, "{thoughts}");
        }
        let long = format!("Wait, hmm. {}", "the weather is nice today ".repeat(20));
        assert_eq!(
            from_thoughts(&long),
            Mood::Thinking,
            "old thoughts are over"
        );
    }

    #[test]
    fn every_mood_moves_and_stays_in_the_picture() {
        for mood in Mood::ALL {
            let poses: Vec<_> = (0..120).map(|i| mood.pose(i as f32 * 0.05)).collect();
            assert!(poses.windows(2).any(|p| p[0] != p[1]), "{mood:?}");
            for pose in poses {
                for (x, y) in [pose.left, pose.right] {
                    assert!(
                        x.abs() < 200.0 && (-200.0..180.0).contains(&y),
                        "{mood:?} {x} {y}"
                    );
                }
                assert!((0.8..1.2).contains(&pose.stretch), "{mood:?}");
            }
        }
    }
}
