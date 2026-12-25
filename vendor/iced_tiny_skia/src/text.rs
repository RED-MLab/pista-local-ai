use crate::core::alignment;
use crate::core::text::{Alignment, Shaping};
use crate::core::{Color, Font, Pixels, Point, Rectangle, Transformation};
use crate::graphics::text::cache::{self, Cache};
use crate::graphics::text::editor;
use crate::graphics::text::font_system;
use crate::graphics::text::paragraph;

use rustc_hash::{FxHashMap, FxHashSet};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::hash_map;

#[derive(Debug)]
pub struct Pipeline {
    glyph_cache: GlyphCache,
    cache: RefCell<Cache>,
}

impl Pipeline {
    pub fn new() -> Self {
        Pipeline {
            glyph_cache: GlyphCache::new(),
            cache: RefCell::new(Cache::new()),
        }
    }

    // TODO: Shared engine
    #[allow(dead_code)]
    pub fn load_font(&mut self, bytes: Cow<'static, [u8]>) {
        font_system()
            .write()
            .expect("Write font system")
            .load_font(bytes);

        self.cache = RefCell::new(Cache::new());
    }

    pub fn draw_paragraph(
        &mut self,
        paragraph: &paragraph::Weak,
        position: Point,
        color: Color,
        pixels: &mut tiny_skia::PixmapMut<'_>,
        clip_mask: Option<&tiny_skia::Mask>,
        transformation: Transformation,
    ) {
        let Some(paragraph) = paragraph.upgrade() else {
            return;
        };

        let mut font_system = font_system().write().expect("Write font system");

        draw(
            font_system.raw(),
            &mut self.glyph_cache,
            paragraph.buffer(),
            position,
            color,
            pixels,
            clip_mask,
            transformation,
        );
    }

    pub fn draw_editor(
        &mut self,
        editor: &editor::Weak,
        position: Point,
        color: Color,
        pixels: &mut tiny_skia::PixmapMut<'_>,
        clip_mask: Option<&tiny_skia::Mask>,
        transformation: Transformation,
    ) {
        let Some(editor) = editor.upgrade() else {
            return;
        };

        let mut font_system = font_system().write().expect("Write font system");

        draw(
            font_system.raw(),
            &mut self.glyph_cache,
            editor.buffer(),
            position,
            color,
            pixels,
            clip_mask,
            transformation,
        );
    }

    pub fn draw_cached(
        &mut self,
        content: &str,
        bounds: Rectangle,
        color: Color,
        size: Pixels,
        line_height: Pixels,
        font: Font,
        align_x: Alignment,
        align_y: alignment::Vertical,
        shaping: Shaping,
        pixels: &mut tiny_skia::PixmapMut<'_>,
        clip_mask: Option<&tiny_skia::Mask>,
        transformation: Transformation,
    ) {
        let line_height = f32::from(line_height);

        let mut font_system = font_system().write().expect("Write font system");
        let font_system = font_system.raw();

        let key = cache::Key {
            bounds: bounds.size(),
            content,
            font,
            size: size.into(),
            line_height,
            shaping,
            align_x,
        };

        let (_, entry) = self.cache.get_mut().allocate(font_system, key);

        let width = entry.min_bounds.width;
        let height = entry.min_bounds.height;

        let x = match align_x {
            Alignment::Default | Alignment::Left | Alignment::Justified => {
                bounds.x
            }
            Alignment::Center => bounds.x - width / 2.0,
            Alignment::Right => bounds.x - width,
        };

        let y = match align_y {
            alignment::Vertical::Top => bounds.y,
            alignment::Vertical::Center => bounds.y - height / 2.0,
            alignment::Vertical::Bottom => bounds.y - height,
        };

        draw(
            font_system,
            &mut self.glyph_cache,
            &entry.buffer,
            Point::new(x, y),
            color,
            pixels,
            clip_mask,
            transformation,
        );
    }

    pub fn draw_raw(
        &mut self,
        buffer: &cosmic_text::Buffer,
        position: Point,
        color: Color,
        pixels: &mut tiny_skia::PixmapMut<'_>,
        clip_mask: Option<&tiny_skia::Mask>,
        transformation: Transformation,
    ) {
        let mut font_system = font_system().write().expect("Write font system");

        draw(
            font_system.raw(),
            &mut self.glyph_cache,
            buffer,
            position,
            color,
            pixels,
            clip_mask,
            transformation,
        );
    }

    pub fn trim_cache(&mut self) {
        self.cache.get_mut().trim();
        self.glyph_cache.trim();
    }
}

fn draw(
    font_system: &mut cosmic_text::FontSystem,
    glyph_cache: &mut GlyphCache,
    buffer: &cosmic_text::Buffer,
    position: Point,
    color: Color,
    pixels: &mut tiny_skia::PixmapMut<'_>,
    clip_mask: Option<&tiny_skia::Mask>,
    transformation: Transformation,
) {
    let position = position * transformation;

    let mut swash = cosmic_text::SwashCache::new();

    for run in buffer.layout_runs() {
        for glyph in run.glyphs {
            let physical_glyph = glyph.physical(
                (position.x, position.y),
                transformation.scale_factor(),
            );

            if let Some((buffer, placement)) = glyph_cache.allocate(
                physical_glyph.cache_key,
                glyph.color_opt.map(from_color).unwrap_or(color),
                font_system,
                &mut swash,
            ) {
                let opacity = color.a
                    * glyph
                        .color_opt
                        .map(|c| c.a() as f32 / 255.0)
                        .unwrap_or(1.0);

                blend(
                    pixels,
                    buffer,
                    placement.width as usize,
                    physical_glyph.x + placement.left,
                    physical_glyph.y - placement.top
                        + (run.line_y * transformation.scale_factor()).round()
                            as i32,
                    opacity,
                    clip_mask,
                );
            }
        }
    }
}

/// Draws a glyph. Added for Pista Local AI, because the general way to draw a picture is many
/// times slower, and a page is mostly made of text.
fn blend(
    pixels: &mut tiny_skia::PixmapMut<'_>,
    glyph: &[u8],
    glyph_width: usize,
    x: i32,
    y: i32,
    opacity: f32,
    clip_mask: Option<&tiny_skia::Mask>,
) {
    let (width, height) = (pixels.width() as i32, pixels.height() as i32);
    let opacity = (opacity.clamp(0.0, 1.0) * 255.0).round() as u32;
    let scale = |value: u8, by: u32| (value as u32 * by + 127) / 255;
    let data = pixels.data_mut();

    // The part of the glyph that is inside the window
    let left = (-x).max(0) as usize;
    let right = ((width - x).max(0) as usize).min(glyph_width);

    if glyph_width == 0 || left >= right {
        return;
    }

    for (row, colors) in glyph.chunks_exact(glyph_width * 4).enumerate() {
        let y = y + row as i32;

        if y < 0 || y >= height {
            continue;
        }

        let start = y as usize * width as usize + (x + left as i32) as usize;
        let end = start + right - left;
        let target = &mut data[start * 4..end * 4];
        let source = &colors[left * 4..right * 4];
        let mask = clip_mask.map(|mask| &mask.data()[start..end]);

        for (i, (to, from)) in target
            .chunks_exact_mut(4)
            .zip(source.chunks_exact(4))
            .enumerate()
        {
            if from[3] == 0 || mask.is_some_and(|mask| mask[i] == 0) {
                continue;
            }

            let below = 255 - scale(from[3], opacity);

            for (to, from) in to.iter_mut().zip(from) {
                *to = (scale(*from, opacity) + scale(*to, below)).min(255) as u8;
            }
        }
    }
}

fn from_color(color: cosmic_text::Color) -> Color {
    let [r, g, b, a] = color.as_rgba();

    Color::from_rgba8(r, g, b, a as f32 / 255.0)
}

#[derive(Debug, Clone, Default)]
struct GlyphCache {
    entries: FxHashMap<
        (cosmic_text::CacheKey, [u8; 3]),
        (Vec<u32>, cosmic_text::Placement),
    >,
    recently_used: FxHashSet<(cosmic_text::CacheKey, [u8; 3])>,
    trim_count: usize,
}

impl GlyphCache {
    const TRIM_INTERVAL: usize = 300;
    const CAPACITY_LIMIT: usize = 16 * 1024;

    fn new() -> Self {
        GlyphCache::default()
    }

    fn allocate(
        &mut self,
        cache_key: cosmic_text::CacheKey,
        color: Color,
        font_system: &mut cosmic_text::FontSystem,
        swash: &mut cosmic_text::SwashCache,
    ) -> Option<(&[u8], cosmic_text::Placement)> {
        let [r, g, b, _a] = color.into_rgba8();
        let key = (cache_key, [r, g, b]);

        if let hash_map::Entry::Vacant(entry) = self.entries.entry(key) {
            // TODO: Outline support
            let image = swash.get_image_uncached(font_system, cache_key)?;

            let glyph_size = image.placement.width as usize
                * image.placement.height as usize;

            if glyph_size == 0 {
                return None;
            }

            let mut buffer = vec![0u32; glyph_size];

            match image.content {
                cosmic_text::SwashContent::Mask => {
                    let mut i = 0;

                    // TODO: Blend alpha

                    for _y in 0..image.placement.height {
                        for _x in 0..image.placement.width {
                            buffer[i] = bytemuck::cast(
                                tiny_skia::ColorU8::from_rgba(
                                    b,
                                    g,
                                    r,
                                    image.data[i],
                                )
                                .premultiply(),
                            );

                            i += 1;
                        }
                    }
                }
                cosmic_text::SwashContent::Color => {
                    let mut i = 0;

                    for _y in 0..image.placement.height {
                        for _x in 0..image.placement.width {
                            // TODO: Blend alpha
                            buffer[i >> 2] = bytemuck::cast(
                                tiny_skia::ColorU8::from_rgba(
                                    image.data[i + 2],
                                    image.data[i + 1],
                                    image.data[i],
                                    image.data[i + 3],
                                )
                                .premultiply(),
                            );

                            i += 4;
                        }
                    }
                }
                cosmic_text::SwashContent::SubpixelMask => {
                    // TODO
                }
            }

            let _ = entry.insert((buffer, image.placement));
        }

        let _ = self.recently_used.insert(key);

        self.entries.get(&key).map(|(buffer, placement)| {
            (bytemuck::cast_slice(buffer.as_slice()), *placement)
        })
    }

    pub fn trim(&mut self) {
        if self.trim_count > Self::TRIM_INTERVAL
            || self.recently_used.len() >= Self::CAPACITY_LIMIT
        {
            self.entries
                .retain(|key, _| self.recently_used.contains(key));

            self.recently_used.clear();

            self.entries.shrink_to(Self::CAPACITY_LIMIT);
            self.recently_used.shrink_to(Self::CAPACITY_LIMIT);

            self.trim_count = 0;
        } else {
            self.trim_count += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyphs_look_the_same_as_pictures() {
        // A glyph with every kind of edge, over a page that is not black.
        let mut glyph = Vec::new();
        for i in 0..48u32 {
            let alpha = (i * 255 / 47) as u8;
            glyph.extend([alpha, alpha / 2, alpha / 3, alpha]);
        }
        let mut mask = tiny_skia::Mask::new(20, 20).unwrap();
        for (i, value) in mask.data_mut().iter_mut().enumerate() {
            *value = if i % 20 < 15 { 255 } else { 0 };
        }
        let page = tiny_skia::Color::from_rgba8(40, 90, 200, 255);

        for (x, y) in [(3, 4), (-4, -2), (12, 17), (30, 5), (-9, 0)] {
            for opacity in [1.0, 0.4] {
                for mask in [None, Some(&mask)] {
                    let mut fast = tiny_skia::Pixmap::new(20, 20).unwrap();
                    fast.fill(page);
                    let mut slow = fast.clone();
                    blend(&mut fast.as_mut(), &glyph, 8, x, y, opacity, mask);
                    slow.draw_pixmap(
                        x,
                        y,
                        tiny_skia::PixmapRef::from_bytes(&glyph, 8, 6).unwrap(),
                        &tiny_skia::PixmapPaint {
                            opacity,
                            ..Default::default()
                        },
                        tiny_skia::Transform::identity(),
                        mask,
                    );
                    for (i, (a, b)) in
                        fast.pixels().iter().zip(slow.pixels()).enumerate()
                    {
                        let (px, py) = (i as i32 % 20, i as i32 / 20);
                        // The original also draws one pixel too many at the window's edge.
                        let inside = (x..x + 8).contains(&px)
                            && (y..y + 6).contains(&py);
                        let near = |a: u8, b: u8| a.abs_diff(b) <= 2;

                        if inside {
                            assert!(
                                near(a.red(), b.red())
                                    && near(a.green(), b.green())
                                    && near(a.blue(), b.blue())
                                    && near(a.alpha(), b.alpha()),
                                "{a:?} and {b:?} at {px}, {py}"
                            );
                        } else {
                            assert_eq!(*a, page.premultiply().to_color_u8());
                        }
                    }
                }
            }
        }
    }
}
