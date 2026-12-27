//! How the user wants the app to look: the theme, the background, the photo and the symbols of
//! projects.

use crate::buddy::draw;
use iced::{Color, widget::image::Handle};
use image::{RgbaImage, imageops::FilterType};
use serde::{Deserialize, Serialize};
use std::fmt;
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Stroke, Transform};

/// All colours of the app.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Colors {
    /// Behind the messages.
    pub black: Color,
    pub sidebar: Color,
    pub panel: Color,
    pub hover: Color,
    pub line: Color,
    /// The text, which is dark in light themes. The next ones are quieter and quieter.
    pub white: Color,
    pub light: Color,
    pub muted: Color,
    pub faint: Color,
    pub red: Color,
    /// Thin outlines around what matters.
    pub accent: Color,
}

const fn rgb(hex: u32) -> Color {
    Color::from_rgb8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

const fn colors(c: [u32; 11]) -> Colors {
    Colors {
        black: rgb(c[0]),
        sidebar: rgb(c[1]),
        panel: rgb(c[2]),
        hover: rgb(c[3]),
        line: rgb(c[4]),
        white: rgb(c[5]),
        light: rgb(c[6]),
        muted: rgb(c[7]),
        faint: rgb(c[8]),
        red: rgb(c[9]),
        accent: rgb(c[10]),
    }
}

/// A theme that is ready to use, with a background that suits it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Classic,
    Midnight,
    Forest,
    Grape,
    Rose,
    Ocean,
    Coffee,
    Terminal,
    Cream,
    Snow,
}

impl Theme {
    pub const ALL: [Theme; 10] = [
        Theme::Classic,
        Theme::Midnight,
        Theme::Forest,
        Theme::Grape,
        Theme::Rose,
        Theme::Ocean,
        Theme::Coffee,
        Theme::Terminal,
        Theme::Cream,
        Theme::Snow,
    ];

    pub fn colors(self) -> Colors {
        colors(match self {
            Theme::Classic => [
                0x0c0c0d, 0x141416, 0x1d1d20, 0x27272b, 0x2f2f34, 0xf2f2f2, 0xc9c9cd, 0x93939b,
                0x5c5c64, 0xe57373, 0xf08c3a,
            ],
            Theme::Midnight => [
                0x0b1020, 0x10172b, 0x182138, 0x212c48, 0x2b3858, 0xeef2fb, 0xc3cce2, 0x8c98b8,
                0x586587, 0xf07f86, 0x6fa8ff,
            ],
            Theme::Forest => [
                0x0b130d, 0x111c14, 0x19271c, 0x223426, 0x2c4231, 0xeef5ea, 0xc3d3c0, 0x8ba38b,
                0x587059, 0xe8817a, 0xa5cf5a,
            ],
            Theme::Grape => [
                0x130d1e, 0x1a132a, 0x251b3a, 0x31244c, 0x3d2f5d, 0xf4effb, 0xd0c5e2, 0x9d8fb8,
                0x6a5b87, 0xf07f95, 0xb78bff,
            ],
            Theme::Rose => [
                0x1a0d13, 0x23121a, 0x301a25, 0x3f2331, 0x4d2d3d, 0xfbeff3, 0xe2c5cf, 0xb58f9d,
                0x835b6b, 0xff8a7d, 0xff8fb3,
            ],
            Theme::Ocean => [
                0x07161a, 0x0c1f25, 0x132b33, 0x1b3942, 0x254751, 0xebf7f8, 0xbcd6da, 0x85a5ab,
                0x527279, 0xf08a80, 0x4fd1c5,
            ],
            Theme::Coffee => [
                0x17110d, 0x1f1813, 0x2b211a, 0x392c23, 0x46372c, 0xf8f0e6, 0xdbcab8, 0xac9785,
                0x776455, 0xee8272, 0xe0a861,
            ],
            Theme::Terminal => [
                0x000000, 0x070a07, 0x0e140e, 0x172217, 0x1f2f1f, 0xd6ffd6, 0xa3d9a3, 0x6ba06b,
                0x426642, 0xff7b72, 0x39ff7a,
            ],
            Theme::Cream => [
                0xfaf5ea, 0xf1e9d8, 0xfffdf7, 0xe8decb, 0xd8ccb5, 0x2b261d, 0x4d4638, 0x776d5b,
                0xa59a85, 0xb93f3a, 0xd9701a,
            ],
            Theme::Snow => [
                0xfbfbfd, 0xf1f2f6, 0xffffff, 0xe6e8ef, 0xd5d8e2, 0x1d2029, 0x40444f, 0x6b7080,
                0x9ca1b0, 0xc13b3b, 0x3f74e0,
            ],
        })
    }

    pub fn about(self) -> &'static str {
        match self {
            Theme::Classic => "Black and orange, the original",
            Theme::Midnight => "Dark blue, easy on the eyes",
            Theme::Forest => "Deep green with fresh pista",
            Theme::Grape => "Dark purple",
            Theme::Rose => "Dark pink, warm and soft",
            Theme::Ocean => "Dark sea with turquoise",
            Theme::Coffee => "Brown and caramel, cosy",
            Theme::Terminal => "Green on black, like old computers",
            Theme::Cream => "Light and warm, like paper",
            Theme::Snow => "Light and clean",
        }
    }

    /// The background that looks best with it.
    pub fn background(self) -> Background {
        match self {
            Theme::Classic | Theme::Snow => Background::Plain,
            Theme::Midnight => Background::Stars,
            Theme::Forest | Theme::Cream => Background::Pistachios,
            Theme::Grape | Theme::Rose => Background::Glow,
            Theme::Ocean => Background::Waves,
            Theme::Coffee => Background::Dots,
            Theme::Terminal => Background::Grid,
        }
    }
}

impl fmt::Display for Theme {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
    }
}

/// Colours for the thin outlines, for people who want another one than the theme has.
pub const ACCENTS: [u32; 10] = [
    0xf08c3a, 0xf2c14e, 0xa5cf5a, 0x4fd1c5, 0x6fa8ff, 0xb78bff, 0xff8fb3, 0xf0655d, 0xc9c9cd,
    0x8d7142,
];

/// What is behind the messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Background {
    #[default]
    Plain,
    Pistachios,
    Stars,
    Glow,
    Waves,
    Dots,
    Grid,
    /// A picture of the user.
    Own,
}

impl Background {
    pub const ALL: [Background; 8] = [
        Background::Plain,
        Background::Pistachios,
        Background::Stars,
        Background::Glow,
        Background::Waves,
        Background::Dots,
        Background::Grid,
        Background::Own,
    ];
}

impl fmt::Display for Background {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Background::Own => "My picture",
            other => return fmt::Debug::fmt(other, f),
        })
    }
}

/// Everything that can be changed about the look.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    /// Another colour than the one of the theme.
    pub accent: Option<u32>,
    pub background: Background,
    /// How much of an own picture is covered, in percent. Text is easier to read on a dark one.
    pub cover: u8,
    /// The size of everything, in percent.
    pub size: u16,
    /// Files in the folder `look`.
    pub picture: Option<String>,
    pub photo: Option<String>,
}

impl Default for Look {
    fn default() -> Self {
        Look {
            theme: Theme::default(),
            accent: None,
            background: Background::default(),
            cover: 70,
            size: 100,
            picture: None,
            photo: None,
        }
    }
}

impl Look {
    /// How much bigger everything is than normal.
    pub fn zoom(&self) -> f32 {
        f32::from(self.size.clamp(50, 300)) / 100.0
    }

    pub const SIZES: [u16; 5] = [90, 100, 110, 125, 150];
    pub const COVERS: [u8; 5] = [40, 55, 70, 80, 90];

    pub fn colors(&self) -> Colors {
        let mut colors = self.theme.colors();
        if let Some(accent) = self.accent {
            colors.accent = rgb(accent);
        }
        colors
    }
}

/// Symbols for projects: their name and their letter in the font with the icons.
pub const SYMBOLS: [(&str, char); 70] = [
    ("folder", '\u{e0d7}'),
    ("book-open", '\u{e05f}'),
    ("graduation-cap", '\u{e234}'),
    ("briefcase", '\u{e062}'),
    ("code", '\u{e093}'),
    ("terminal", '\u{e181}'),
    ("bug", '\u{e20c}'),
    ("database", '\u{e0ad}'),
    ("bot", '\u{e1bb}'),
    ("brain", '\u{e3c6}'),
    ("lightbulb", '\u{e1c2}'),
    ("rocket", '\u{e286}'),
    ("star", '\u{e176}'),
    ("heart", '\u{e0f2}'),
    ("flame", '\u{e0d2}'),
    ("zap", '\u{e1b4}'),
    ("sparkles", '\u{e412}'),
    ("crown", '\u{e1d6}'),
    ("trophy", '\u{e373}'),
    ("flag", '\u{e0d1}'),
    ("gem", '\u{e242}'),
    ("atom", '\u{e3d7}'),
    ("flask-conical", '\u{e0d5}'),
    ("calculator", '\u{e1bc}'),
    ("languages", '\u{e0fe}'),
    ("feather", '\u{e0be}'),
    ("pen-tool", '\u{e131}'),
    ("palette", '\u{e1dd}'),
    ("camera", '\u{e064}'),
    ("film", '\u{e0d0}'),
    ("mic", '\u{e118}'),
    ("headphones", '\u{e0f1}'),
    ("music-4", '\u{e34c}'),
    ("gamepad-2", '\u{e0df}'),
    ("dumbbell", '\u{e3a1}'),
    ("bike", '\u{e1d2}'),
    ("car", '\u{e1d5}'),
    ("plane", '\u{e1de}'),
    ("globe", '\u{e0e8}'),
    ("map-pin", '\u{e111}'),
    ("tent", '\u{e227}'),
    ("home", '\u{e0f5}'),
    ("leaf", '\u{e2de}'),
    ("flower-2", '\u{e2d4}'),
    ("cat", '\u{e38c}'),
    ("dog", '\u{e38d}'),
    ("ghost", '\u{e20e}'),
    ("moon", '\u{e11e}'),
    ("sun", '\u{e178}'),
    ("cloud", '\u{e088}'),
    ("coffee", '\u{e096}'),
    ("pizza", '\u{e354}'),
    ("chef-hat", '\u{e2ac}'),
    ("shopping-cart", '\u{e15c}'),
    ("wallet", '\u{e204}'),
    ("chart-line", '\u{e2a5}'),
    ("newspaper", '\u{e348}'),
    ("stethoscope", '\u{e2f1}'),
    ("scale", '\u{e212}'),
    ("wrench", '\u{e1b1}'),
    ("hammer", '\u{e0ec}'),
    ("building-2", '\u{e290}'),
    ("calendar", '\u{e063}'),
    ("users", '\u{e1a4}'),
    ("baby", '\u{e2ce}'),
    ("gift", '\u{e0e1}'),
    ("key", '\u{e0fd}'),
    ("shield", '\u{e158}'),
    ("anchor", '\u{e03f}'),
    ("puzzle", '\u{e29c}'),
];

/// The letter of a symbol. Unknown ones look like a folder.
pub fn symbol(name: Option<&str>) -> char {
    let found = name.and_then(|name| SYMBOLS.iter().find(|(n, _)| *n == name));
    found.unwrap_or(&SYMBOLS[0]).1
}

/// Reads a picture of the user and makes it at most `side` pixels wide and high.
pub fn shrink(bytes: &[u8], side: u32) -> Result<Vec<u8>, String> {
    let picture = open(bytes)?;
    let small = if picture.width().max(picture.height()) > side {
        picture.resize(side, side, FilterType::Triangle)
    } else {
        picture
    };
    jpeg(&small.into_rgb8())
}

/// Cuts out the middle of a picture as a square.
pub fn square(bytes: &[u8], side: u32) -> Result<Vec<u8>, String> {
    let small = open(bytes)?.resize_to_fill(side, side, FilterType::Triangle);
    let mut png = std::io::Cursor::new(Vec::new());
    small
        .into_rgba8()
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(png.into_inner())
}

fn open(bytes: &[u8]) -> Result<image::DynamicImage, String> {
    image::load_from_memory(bytes).map_err(|e| format!("This picture can't be read: {e}"))
}

fn jpeg(picture: &image::RgbImage) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 88)
        .encode_image(picture)
        .map_err(|e| e.to_string())?;
    Ok(bytes)
}

/// A round picture, or one with round corners, for the screen.
pub fn rounded(bytes: &[u8], radius: f32) -> Option<Handle> {
    let mut picture = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (width, height) = picture.dimensions();
    let radius = radius * width.min(height) as f32;
    for (x, y, pixel) in picture.enumerate_pixels_mut() {
        // How far the pixel is outside of the round corner next to it.
        let past = |at: u32, size: u32| {
            let at = at as f32 + 0.5;
            (radius - at).max(at - (size as f32 - radius)).max(0.0)
        };
        let far = past(x, width).hypot(past(y, height));
        let share = (radius - far + 0.5).clamp(0.0, 1.0);
        pixel.0[3] = (f32::from(pixel.0[3]) * share) as u8;
    }
    Some(Handle::from_rgba(width, height, picture.into_raw()))
}

/// Paints the background in the size of the window.
pub fn paint(look: &Look, own: Option<&[u8]>, width: u32, height: u32) -> Option<Handle> {
    let (width, height) = (width.clamp(1, 7680), height.clamp(1, 4320));
    let colors = look.colors();
    let pixels = match look.background {
        Background::Plain => return None,
        Background::Own => {
            let picture = image::load_from_memory(own?).ok()?;
            let mut picture = picture
                .resize_to_fill(width, height, FilterType::Triangle)
                .into_rgba8();
            cover(&mut picture, colors.black, f32::from(look.cover) / 100.0);
            picture.into_raw()
        }
        pattern => draw_pattern(pattern, &colors, width, height)?,
    };
    Some(Handle::from_rgba(width, height, pixels))
}

/// Mixes a picture with one colour.
fn cover(picture: &mut RgbaImage, color: Color, share: f32) {
    let [r, g, b, _] = color.into_rgba8();
    // Every value is mixed only once.
    let tables = [r, g, b].map(|to| {
        let mix = |from: u8| f32::from(from) * (1.0 - share) + f32::from(to) * share;
        std::array::from_fn::<u8, 256, _>(|from| mix(from as u8) as u8)
    });
    for pixel in picture.pixels_mut() {
        for (value, table) in pixel.0.iter_mut().zip(&tables) {
            *value = table[usize::from(*value)];
        }
        pixel.0[3] = 255;
    }
}

/// Numbers that look random but are the same every time, from 0 to 1.
fn dice(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    (*seed % 10_000) as f32 / 10_000.0
}

fn draw_pattern(pattern: Background, colors: &Colors, width: u32, height: u32) -> Option<Vec<u8>> {
    let mut pixels = Pixmap::new(width, height)?;
    let skia = |color: Color, alpha: f32| {
        let mut skia = tiny_skia::Color::from_rgba(color.r, color.g, color.b, 1.0)
            .unwrap_or(tiny_skia::Color::BLACK);
        skia.set_alpha(alpha);
        skia
    };
    let paint = |color: Color, alpha: f32| Paint {
        shader: tiny_skia::Shader::SolidColor(skia(color, alpha)),
        anti_alias: true,
        ..Paint::default()
    };
    pixels.fill(skia(colors.black, 1.0));
    let (w, h) = (width as f32, height as f32);
    let mut seed = 2_463_534_242;
    match pattern {
        Background::Pistachios => {
            let line = Stroke {
                width: 1.6,
                ..Stroke::default()
            };
            let step = 118.0;
            for row in 0..(h / step) as i32 + 2 {
                for column in 0..(w / step) as i32 + 2 {
                    let shift = if row % 2 == 0 { 0.0 } else { step / 2.0 };
                    let at = Transform::from_translate(
                        column as f32 * step - shift + dice(&mut seed) * 22.0,
                        row as f32 * step + dice(&mut seed) * 22.0,
                    )
                    .pre_concat(Transform::from_rotate(dice(&mut seed) * 360.0))
                    .pre_scale(0.085, 0.085);
                    for path in draw::outline() {
                        let line = Stroke {
                            width: line.width / 0.085,
                            ..line.clone()
                        };
                        pixels.stroke_path(&path, &paint(colors.accent, 0.13), &line, at, None);
                    }
                }
            }
        }
        Background::Stars => {
            for i in 0..(w * h / 5200.0) as u32 {
                let (x, y) = (dice(&mut seed) * w, dice(&mut seed) * h);
                let size = 0.5 + dice(&mut seed).powi(4) * 1.7;
                let alpha = 0.12 + dice(&mut seed) * 0.42;
                let color = if i % 9 == 0 {
                    colors.accent
                } else {
                    colors.white
                };
                let mut builder = PathBuilder::new();
                builder.push_circle(x, y, size);
                let star = builder.finish()?;
                pixels.fill_path(
                    &star,
                    &paint(color, alpha),
                    FillRule::Winding,
                    Transform::identity(),
                    None,
                );
            }
        }
        Background::Glow => {
            // Soft light from two corners. It is mixed by hand, because it has no edges.
            let [r, g, b, _] = colors.accent.into_rgba8().map(f32::from);
            let reach = w.hypot(h) * 0.62;
            for (i, pixel) in pixels
                .data_mut()
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .enumerate()
            {
                let (x, y) = ((i as u32 % width) as f32, (i as u32 / width) as f32);
                let near = |cx: f32, cy: f32| (1.0 - (x - cx).hypot(y - cy) / reach).max(0.0);
                let light = near(w, 0.0).powi(2) * 0.17 + near(0.0, h).powi(2) * 0.12;
                // A little noise, so that no steps can be seen.
                let noise = dice(&mut seed) - 0.5;
                for (value, to) in pixel.iter_mut().zip([r, g, b]) {
                    let mixed = f32::from(*value) * (1.0 - light) + to * light + noise;
                    *value = mixed.round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        Background::Waves => {
            for i in 0..7 {
                let i = i as f32;
                let base = h * (0.44 + i * 0.09);
                let mut builder = PathBuilder::new();
                builder.move_to(0.0, h);
                builder.line_to(0.0, base);
                let mut x = 0.0;
                while x < w + 24.0 {
                    let y = (x / (190.0 + i * 23.0) + i * 1.7).sin() * (24.0 - i)
                        + (x / 97.0 + i).sin() * 5.0;
                    builder.line_to(x, base + y);
                    x += 12.0;
                }
                builder.line_to(w, h);
                builder.close();
                pixels.fill_path(
                    &builder.finish()?,
                    &paint(colors.accent, 0.028),
                    FillRule::Winding,
                    Transform::identity(),
                    None,
                );
            }
        }
        Background::Dots | Background::Grid => {
            let step = 30.0;
            let mut builder = PathBuilder::new();
            let (columns, rows) = ((w / step) as i32 + 1, (h / step) as i32 + 1);
            if pattern == Background::Dots {
                for row in 0..=rows {
                    for column in 0..=columns {
                        builder.push_circle(column as f32 * step, row as f32 * step, 1.3);
                    }
                }
            } else {
                for column in 0..=columns {
                    let x = column as f32 * step;
                    builder.push_rect(tiny_skia::Rect::from_ltrb(x, 0.0, x + 1.0, h)?);
                }
                for row in 0..=rows {
                    let y = row as f32 * step;
                    builder.push_rect(tiny_skia::Rect::from_ltrb(0.0, y, w, y + 1.0)?);
                }
            }
            let alpha = if pattern == Background::Dots {
                0.8
            } else {
                0.42
            };
            pixels.fill_path(
                &builder.finish()?,
                &paint(colors.line, alpha),
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
        Background::Plain | Background::Own => {}
    }
    // Nothing is see-through, so the colours are the same with and without premultiplying.
    Some(pixels.take())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brightness(color: Color) -> f32 {
        let part = |c: f32| {
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(color.r) + 0.7152 * part(color.g) + 0.0722 * part(color.b)
    }

    fn contrast(a: Color, b: Color) -> f32 {
        let (a, b) = (brightness(a) + 0.05, brightness(b) + 0.05);
        a.max(b) / a.min(b)
    }

    #[test]
    fn text_is_easy_to_read_in_every_theme() {
        for theme in Theme::ALL {
            let c = theme.colors();
            for back in [c.black, c.sidebar, c.panel] {
                assert!(contrast(c.white, back) > 11.0, "{theme} text");
                assert!(contrast(c.light, back) > 7.0, "{theme} light");
                assert!(
                    contrast(c.muted, back) > 4.0,
                    "{theme} muted {}",
                    contrast(c.muted, back)
                );
                assert!(contrast(c.red, back) > 4.0, "{theme} red");
                assert!(
                    contrast(c.accent, back) > 2.6,
                    "{theme} accent {}",
                    contrast(c.accent, back)
                );
            }
        }
    }

    #[test]
    fn backgrounds_are_quiet() {
        for theme in Theme::ALL {
            for background in Background::ALL {
                let look = Look {
                    theme,
                    background,
                    ..Look::default()
                };
                let Some(Handle::Rgba { pixels, .. }) = paint(&look, None, 320, 200) else {
                    assert!(matches!(background, Background::Plain | Background::Own));
                    continue;
                };
                assert_eq!(pixels.len(), 320 * 200 * 4);
                let c = theme.colors();
                // Text must stay readable on every pixel, except on the tiny stars.
                let bad = pixels.as_chunks::<4>().0.iter().filter(|p| {
                    p[3] != 255 || contrast(Color::from_rgb8(p[0], p[1], p[2]), c.white) < 7.0
                });
                let bad = bad.count();
                assert!(bad < 320 * 2, "{theme} {background}: {bad}");
            }
        }
    }

    #[test]
    fn own_pictures_are_cut_and_covered() {
        let red = RgbaImage::from_pixel(400, 100, image::Rgba([255, 0, 0, 255]));
        let mut png = std::io::Cursor::new(Vec::new());
        red.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let png = png.into_inner();
        let photo = square(&png, 64).unwrap();
        let Some(Handle::Rgba {
            width,
            height,
            pixels,
            ..
        }) = rounded(&photo, 0.5)
        else {
            panic!("no photo");
        };
        assert_eq!((width, height), (64, 64));
        assert_eq!(pixels[3], 0, "the corner is empty");
        assert_eq!(pixels[(32 * 64 + 32) * 4 + 3], 255);

        let look = Look {
            background: Background::Own,
            cover: 70,
            ..Look::default()
        };
        let small = shrink(&png, 200).unwrap();
        let Some(Handle::Rgba { pixels, .. }) = paint(&look, Some(&small), 50, 50) else {
            panic!("no background");
        };
        assert!((60..110).contains(&pixels[0]), "{}", pixels[0]);
        assert!(shrink(b"no picture", 100).is_err());
    }

    #[test]
    fn symbols_are_in_the_font() {
        let font = crate::theme::FONT_FILES[4];
        let face = letters(font);
        for (name, letter) in SYMBOLS {
            assert!(face.contains(&(letter as u32)), "{name}");
        }
        assert_eq!(symbol(Some("nothing")), symbol(None));
    }

    /// Reads which letters a font has, from its table for the basic plane.
    fn letters(font: &[u8]) -> Vec<u32> {
        let short = |at: usize| u32::from(u16::from_be_bytes([font[at], font[at + 1]]));
        let long = |at: usize| (short(at) << 16 | short(at + 2)) as usize;
        let table = (0..short(4) as usize)
            .map(|i| 12 + i * 16)
            .find(|at| &font[*at..*at + 4] == b"cmap")
            .unwrap();
        let cmap = long(table + 8);
        let part = (0..short(cmap + 2) as usize)
            .map(|i| cmap + long(cmap + 4 + i * 8 + 4))
            .find(|at| short(*at) == 4)
            .unwrap();
        let count = short(part + 6) as usize / 2;
        (0..count)
            .flat_map(|i| {
                let end = short(part + 14 + i * 2);
                let start = short(part + 16 + count * 2 + i * 2);
                start..=end
            })
            .collect()
    }
}
