use crate::core::image as raster;
use crate::core::{Rectangle, Size};
use crate::graphics;

use rustc_hash::{FxHashMap, FxHashSet};
use std::cell::RefCell;
use std::collections::hash_map;

#[derive(Debug)]
pub struct Pipeline {
    cache: RefCell<Cache>,
}

impl Pipeline {
    pub fn new() -> Self {
        Self {
            cache: RefCell::new(Cache::default()),
        }
    }

    pub fn load(
        &self,
        handle: &raster::Handle,
    ) -> Result<raster::Allocation, raster::Error> {
        let mut cache = self.cache.borrow_mut();
        let image = cache.allocate(handle)?;

        #[allow(unsafe_code)]
        Ok(unsafe {
            raster::allocate(handle, Size::new(image.width(), image.height()))
        })
    }

    pub fn dimensions(&self, handle: &raster::Handle) -> Option<Size<u32>> {
        let mut cache = self.cache.borrow_mut();
        let image = cache.allocate(handle).ok()?;

        Some(Size::new(image.width(), image.height()))
    }

    pub fn draw(
        &mut self,
        handle: &raster::Handle,
        filter_method: raster::FilterMethod,
        bounds: Rectangle,
        opacity: f32,
        pixels: &mut tiny_skia::PixmapMut<'_>,
        transform: tiny_skia::Transform,
        clip_bounds: Rectangle,
        clip_mask: Option<&tiny_skia::Mask>,
    ) {
        let mut cache = self.cache.borrow_mut();

        let Ok(image) = cache.allocate(handle) else {
            return;
        };

        let width_scale = bounds.width / image.width() as f32;
        let height_scale = bounds.height / image.height() as f32;

        let transform = transform.pre_scale(width_scale, height_scale);

        let quality = match filter_method {
            raster::FilterMethod::Linear => tiny_skia::FilterQuality::Bilinear,
            raster::FilterMethod::Nearest => tiny_skia::FilterQuality::Nearest,
        };

        if clip_mask.is_some() && !transform.has_skew() {
            draw_part(
                pixels,
                ((bounds.x / width_scale) as i32, (bounds.y / height_scale) as i32),
                image,
                quality,
                opacity,
                transform,
                clip_bounds,
                clip_mask,
            );
            return;
        }

        pixels.draw_pixmap(
            (bounds.x / width_scale) as i32,
            (bounds.y / height_scale) as i32,
            image,
            &tiny_skia::PixmapPaint {
                quality,
                opacity,
                ..Default::default()
            },
            transform,
            clip_mask,
        );
    }

    pub fn trim_cache(&mut self) {
        self.cache.borrow_mut().trim();
    }
}

/// The same as `draw_pixmap`, but it only looks at the part inside of `clip_bounds`. The original
/// goes through every pixel of the image and then throws most of them away, which is slow for a
/// picture as big as the window. Added for Pista Local AI.
#[allow(clippy::too_many_arguments)]
fn draw_part(
    pixels: &mut tiny_skia::PixmapMut<'_>,
    (x, y): (i32, i32),
    image: tiny_skia::PixmapRef<'_>,
    quality: tiny_skia::FilterQuality,
    opacity: f32,
    transform: tiny_skia::Transform,
    clip_bounds: Rectangle,
    clip_mask: Option<&tiny_skia::Mask>,
) {
    let (x, y) = (x as f32, y as f32);
    // One more pixel on each side, because the mask cuts at the exact place.
    let left = (clip_bounds.x - 1.0 - transform.tx) / transform.sx;
    let top = (clip_bounds.y - 1.0 - transform.ty) / transform.sy;
    let right = left + (clip_bounds.width + 2.0) / transform.sx;
    let bottom = top + (clip_bounds.height + 2.0) / transform.sy;

    let Some(part) = tiny_skia::Rect::from_ltrb(
        left.floor().max(x),
        top.floor().max(y),
        right.ceil().min(x + image.width() as f32),
        bottom.ceil().min(y + image.height() as f32),
    ) else {
        return;
    };

    pixels.fill_rect(
        part,
        &tiny_skia::Paint {
            shader: tiny_skia::Pattern::new(
                image,
                tiny_skia::SpreadMode::Pad,
                quality,
                opacity,
                tiny_skia::Transform::from_translate(x, y),
            ),
            anti_alias: false,
            ..Default::default()
        },
        transform,
        clip_mask,
    );
}

#[derive(Debug, Default)]
struct Cache {
    entries: FxHashMap<raster::Id, Option<Entry>>,
    hits: FxHashSet<raster::Id>,
}

impl Cache {
    pub fn allocate(
        &mut self,
        handle: &raster::Handle,
    ) -> Result<tiny_skia::PixmapRef<'_>, raster::Error> {
        let id = handle.id();

        if let hash_map::Entry::Vacant(entry) = self.entries.entry(id) {
            let image = match graphics::image::load(handle) {
                Ok(image) => image,
                Err(error) => {
                    let _ = entry.insert(None);

                    return Err(error);
                }
            };

            if image.width() == 0 || image.height() == 0 {
                return Err(raster::Error::Empty);
            }

            let mut buffer =
                vec![0u32; image.width() as usize * image.height() as usize];

            for (i, pixel) in image.pixels().enumerate() {
                let [r, g, b, a] = pixel.0;

                buffer[i] = bytemuck::cast(
                    tiny_skia::ColorU8::from_rgba(b, g, r, a).premultiply(),
                );
            }

            let _ = entry.insert(Some(Entry {
                width: image.width(),
                height: image.height(),
                pixels: buffer,
            }));
        }

        let _ = self.hits.insert(id);

        Ok(self
            .entries
            .get(&id)
            .unwrap()
            .as_ref()
            .map(|entry| {
                tiny_skia::PixmapRef::from_bytes(
                    bytemuck::cast_slice(&entry.pixels),
                    entry.width,
                    entry.height,
                )
                .expect("Build pixmap from image bytes")
            })
            .expect("Image should be allocated"))
    }

    fn trim(&mut self) {
        self.entries.retain(|key, _| self.hits.contains(key));
        self.hits.clear();
    }
}

#[derive(Debug)]
struct Entry {
    width: u32,
    height: u32,
    pixels: Vec<u32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_looks_the_same_as_the_whole_picture() {
        let mut picture = tiny_skia::Pixmap::new(50, 40).unwrap();
        for (i, pixel) in picture.data_mut().iter_mut().enumerate() {
            // Never brighter than the alpha, which is the last byte.
            *pixel = if i % 4 == 3 { 255 } else { (i * 7 % 251) as u8 };
        }
        for (scale, x, y) in [(1.0, 0, 0), (1.5, 3, 5), (0.7, -4, 6)] {
            for clip in [
                Rectangle::new((10.0, 8.0).into(), (20.0, 13.0).into()),
                Rectangle::new((-5.0, 30.2).into(), (41.7, 60.0).into()),
                Rectangle::new((58.0, 58.0).into(), (2.0, 2.0).into()),
            ] {
                let mut mask = crate::engine::ClipMask::new(60, 60).unwrap();
                mask.set(clip);
                let transform = tiny_skia::Transform::from_scale(scale, scale);
                let quality = tiny_skia::FilterQuality::Bilinear;

                let mut whole = tiny_skia::Pixmap::new(60, 60).unwrap();
                whole.draw_pixmap(
                    x,
                    y,
                    picture.as_ref(),
                    &tiny_skia::PixmapPaint {
                        quality,
                        ..Default::default()
                    },
                    transform,
                    Some(mask.mask()),
                );
                let mut part = tiny_skia::Pixmap::new(60, 60).unwrap();
                draw_part(
                    &mut part.as_mut(),
                    (x, y),
                    picture.as_ref(),
                    quality,
                    1.0,
                    transform,
                    clip,
                    Some(mask.mask()),
                );
                assert!(whole.data() == part.data(), "{scale} {clip:?}");
            }
        }
    }
}
