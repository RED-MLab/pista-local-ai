//! Saves pictures of every worker: `cargo run --example worker -- <folder>`

use pista_local_ai::buddy::{
    mood::Mood,
    worker::{Ink, Worker, draw},
};

fn main() {
    let folder = std::env::args().nth(1).unwrap_or_else(|| ".".to_owned());
    let ink = Ink {
        paper: 0x1e_1e_21,
        edge: 0x8a_8a_92,
        sign: 0xf0_8c_3a,
    };
    for worker in Worker::ALL {
        for mood in &Mood::ALL[1..13] {
            for frame in 0..30 {
                let t = frame as f32 / 15.0;
                let picture =
                    image::RgbaImage::from_raw(320, 320, draw(worker, *mood, ink, t, 320));
                let name = format!("{folder}/{worker:?}-{mood:?}-{frame:02}.png");
                picture
                    .expect("the size fits")
                    .save(name)
                    .expect("it can be saved");
            }
        }
    }
}
