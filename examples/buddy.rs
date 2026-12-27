//! Saves pictures of every mood of the pista: `cargo run --example buddy -- <folder>`

use pista_local_ai::buddy::{
    draw::draw,
    mood::{Mood, chatter, talking},
};

fn main() {
    let folder = std::env::args().nth(1).unwrap_or_else(|| ".".to_owned());
    for mood in Mood::ALL {
        for frame in 0..24 {
            let t = frame as f32 / 8.0;
            let mut pose = mood.pose(t);
            if matches!(mood, Mood::Point | Mood::Nervous) {
                pose = talking(pose, t, chatter(t));
            }
            let size = 192;
            let picture = image::RgbaImage::from_raw(size, size, draw(&pose, t, size));
            let name = format!("{folder}/{mood:?}-{frame:02}.png");
            picture
                .expect("the size fits")
                .save(name)
                .expect("it can be saved");
        }
    }
}
