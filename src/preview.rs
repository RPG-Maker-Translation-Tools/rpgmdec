use crate::{PreviewImage, i18n::tr};
use fltk::{app::MouseWheel, image::PngImage};
use fontdue::{
    Font,
    layout::{CoordinateSystem, Layout, TextStyle},
};
use std::io::Read;

pub const MAX_ZOOM: f32 = 16.0;

/// The largest zoom at which a `width` x `height` picture still fits the preview budget.
pub fn max_zoom(width: i32, height: i32) -> f32 {
    let pixels = (i64::from(width) * i64::from(height)).max(1) as f32;
    ((MAX_PREVIEW_BYTES / 4) as f32 / pixels)
        .sqrt()
        .min(MAX_ZOOM)
}

/// The scale and offset after one wheel step at `mouse`, keeping the picture point under the mouse in place.
pub fn zoom_at(
    old_scale: f32,
    offset: (i32, i32),
    mouse: (i32, i32),
    direction: MouseWheel,
    max_scale: f32,
) -> (f32, i32, i32) {
    let mut scale = old_scale;

    if direction == MouseWheel::Up {
        scale *= 1.25;
    } else if direction == MouseWheel::Down {
        scale /= 1.25;
    }

    // Unbounded, zooming out reaches a zero-sized image and zooming in a gigantic one. `max_scale` keeps the scaled copy within the preview budget.
    scale = scale.clamp(0.1, max_scale);

    if (0.99..=1.01).contains(&scale) {
        scale = 1.0;
    }

    let ratio = scale / old_scale;
    let offset_x =
        ((mouse.0 - offset.0) as f32).mul_add(-ratio, mouse.0 as f32) as i32;
    let offset_y =
        ((mouse.1 - offset.1) as f32).mul_add(-ratio, mouse.1 as f32) as i32;

    (scale, offset_x, offset_y)
}

/// The size of a `width` x `height` picture at `scale`, at least a pixel each way.
pub fn zoomed_size(width: i32, height: i32, scale: f32) -> (i32, i32) {
    (
        ((width as f32 * scale) as i32).max(1),
        ((height as f32 * scale) as i32).max(1),
    )
}

pub const MAX_PREVIEW_BYTES: u64 = 256 * 1024 * 1024;

pub fn png_preview(data: &[u8]) -> Result<PreviewImage, String> {
    let Some(dimensions) = data
        .strip_prefix(b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR")
        .and_then(|header| header.get(..8))
    else {
        return Err(tr!("Invalid PNG header.").to_owned());
    };
    let width = u32::from_be_bytes(dimensions[..4].try_into().unwrap());
    let height = u32::from_be_bytes(dimensions[4..].try_into().unwrap());
    // Budget for the decoded image at up to four bytes per pixel.
    if u64::from(width) * u64::from(height) > MAX_PREVIEW_BYTES / 4 {
        return Err(tr!("This image is too large to preview.").to_owned());
    }
    PngImage::from_data(data)
        .map(PreviewImage::Png)
        .map_err(|err| err.to_string())
}

pub fn read_preview(
    input: impl Read,
    hint_len: usize,
    too_large: &str,
) -> Result<Vec<u8>, String> {
    let mut data = Vec::with_capacity(hint_len.min(MAX_PREVIEW_BYTES as usize));
    input
        .take(MAX_PREVIEW_BYTES + 1)
        .read_to_end(&mut data)
        .map_err(|err| err.to_string())?;
    if data.len() as u64 > MAX_PREVIEW_BYTES {
        return Err(too_large.to_owned());
    }
    Ok(data)
}

pub fn compose_text_rgb(
    font: &Font,
    text: &str,
    px: f32,
) -> Option<(i32, i32, Vec<u8>)> {
    let mut layout = Layout::new(CoordinateSystem::PositiveYDown);
    layout.append(&[font], &TextStyle::new(text, px, 0));

    let (mut left, mut top, mut right, mut bottom) = (0, 0, 0, 0);
    for glyph in layout.glyphs() {
        let (x, y) = (glyph.x as i32, glyph.y as i32);
        left = left.min(x);
        top = top.min(y);
        right = right.max(x.checked_add(i32::try_from(glyph.width).ok()?)?);
        bottom = bottom.max(y.checked_add(i32::try_from(glyph.height).ok()?)?);
    }
    let width = right.checked_sub(left)?;
    let height = bottom.checked_sub(top)?;
    let len = (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(3)?;
    if len == 0 || len as u64 > MAX_PREVIEW_BYTES {
        return None;
    }
    let mut rgb = vec![0u8; len];
    for glyph in layout.glyphs() {
        let (_, bitmap) = font.rasterize_config(glyph.key);
        let row = (glyph.y as i32 - top) as usize;
        let column = (glyph.x as i32 - left) as usize;
        for (y, src) in bitmap.chunks(glyph.width.max(1)).enumerate() {
            let start = ((row + y) * width as usize + column) * 3;
            for (pixel, &alpha) in rgb[start..start + src.len() * 3]
                .as_chunks_mut::<3>()
                .0
                .iter_mut()
                .zip(src)
            {
                let level = pixel[0].saturating_add(alpha);
                pixel.fill(level);
            }
        }
    }
    Some((width, height, rgb))
}
