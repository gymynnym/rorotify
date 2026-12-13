use gpui::RenderImage;
use image::{DynamicImage, Frame, RgbaImage, imageops::FilterType};
use std::sync::Arc;

const MAX_MIP_EDGE: u32 = 320;
const MIN_MIP_EDGE: u32 = 48;

struct MipLevel {
    max_edge: u32,
    image: Arc<RenderImage>,
}

#[derive(Clone)]
pub struct ArtworkMips {
    levels: Arc<[MipLevel]>,
    decoded_size: u64,
}

impl ArtworkMips {
    pub fn from_image(image: DynamicImage) -> Self {
        let mut current = image.into_rgba8();
        let (width, height) = current.dimensions();
        let max_edge = width.max(height);
        if max_edge > MAX_MIP_EDGE {
            let (target_w, target_h) = scaled_dimensions(width, height, MAX_MIP_EDGE);
            current = downsample(&current, target_w, target_h);
        }

        let mut levels = Vec::new();
        let mut decoded_size = 0u64;

        loop {
            let (width, height) = current.dimensions();
            let max_edge = width.max(height);
            let next = (max_edge > MIN_MIP_EDGE)
                .then(|| downsample(&current, (width / 2).max(1), (height / 2).max(1)));
            decoded_size += u64::from(width) * u64::from(height) * 4;
            levels.push(MipLevel {
                max_edge,
                image: into_render_image(current),
            });
            let Some(smaller) = next else {
                break;
            };
            current = smaller;
        }

        Self {
            levels: levels.into(),
            decoded_size,
        }
    }

    pub fn select(&self, target_px: u32) -> Arc<RenderImage> {
        self.levels
            .iter()
            .rev()
            .find(|level| level.max_edge >= target_px)
            .unwrap_or(&self.levels[0])
            .image
            .clone()
    }

    pub fn shares_pixels(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.levels, &other.levels)
    }

    pub fn images(&self) -> impl Iterator<Item = &Arc<RenderImage>> {
        self.levels.iter().map(|level| &level.image)
    }

    pub fn decoded_size(&self) -> u64 {
        self.decoded_size
    }

    #[cfg(test)]
    pub fn empty() -> Self {
        Self::from_image(DynamicImage::new_rgba8(1, 1))
    }
}

fn downsample(image: &RgbaImage, width: u32, height: u32) -> RgbaImage {
    if image.dimensions() == (width * 2, height * 2) {
        image::imageops::thumbnail(image, width, height)
    } else {
        image::imageops::resize(image, width, height, FilterType::Triangle)
    }
}

fn scaled_dimensions(width: u32, height: u32, max_edge: u32) -> (u32, u32) {
    if width >= height {
        let target_h = ((u64::from(height) * u64::from(max_edge)) / u64::from(width.max(1))) as u32;
        (max_edge, target_h.max(1))
    } else {
        let target_w = ((u64::from(width) * u64::from(max_edge)) / u64::from(height.max(1))) as u32;
        (target_w.max(1), max_edge)
    }
}

fn into_render_image(mut rgba: RgbaImage) -> Arc<RenderImage> {
    for pixel in rgba.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Arc::new(RenderImage::new(vec![Frame::new(rgba)]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mip_chain_caps_max_edge_and_selects_nearest_covering_level() {
        let mips = ArtworkMips::from_image(DynamicImage::new_rgba8(640, 640));
        let edges: Vec<u32> = mips.levels.iter().map(|level| level.max_edge).collect();
        assert_eq!(edges, vec![320, 160, 80, 40]);
        assert_eq!(
            mips.decoded_size(),
            (320 * 320 + 160 * 160 + 80 * 80 + 40 * 40) * 4
        );

        assert_eq!(mips.select(30).size(0).width.0, 40);
        assert_eq!(mips.select(40).size(0).width.0, 40);
        assert_eq!(mips.select(42).size(0).width.0, 80);
        assert_eq!(mips.select(72).size(0).width.0, 80);
        assert_eq!(mips.select(144).size(0).width.0, 160);
        assert_eq!(mips.select(240).size(0).width.0, 320);
        assert_eq!(mips.select(640).size(0).width.0, 320);

        let large = ArtworkMips::from_image(DynamicImage::new_rgba8(1280, 640));
        assert_eq!(large.select(640).size(0).width.0, 320);
        assert_eq!(large.select(640).size(0).height.0, 160);
    }

    #[test]
    fn non_square_and_small_images_preserve_aspect_and_bgra_order() {
        let mut rgba = RgbaImage::new(64, 32);
        rgba.put_pixel(0, 0, image::Rgba([0x12, 0x34, 0x56, 0xff]));
        let mips = ArtworkMips::from_image(DynamicImage::ImageRgba8(rgba));
        assert_eq!(mips.levels.len(), 2);
        let full = mips.select(64);
        assert_eq!(full.size(0).width.0, 64);
        assert_eq!(full.size(0).height.0, 32);
        assert_eq!(&full.as_bytes(0).unwrap()[..4], &[0x56, 0x34, 0x12, 0xff]);
        let half = mips.select(32);
        assert_eq!(half.size(0).width.0, 32);
        assert_eq!(half.size(0).height.0, 16);

        let tiny = ArtworkMips::from_image(DynamicImage::new_rgba8(16, 16));
        assert_eq!(tiny.levels.len(), 1);
        assert_eq!(tiny.select(8).size(0).width.0, 16);
    }
}
