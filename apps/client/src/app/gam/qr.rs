use gpui::{Image, ImageFormat};
use image::{ColorType, ImageEncoder, Rgba, RgbaImage, codecs::png::PngEncoder};
use qrcode::{Color, QrCode};
use std::sync::Arc;

const QUIET_ZONE_MODULES: usize = 4;
const MODULE_PIXELS: u32 = 8;

pub(super) fn encode_qr_png(content: &str) -> Option<Vec<u8>> {
    let code = QrCode::new(content.as_bytes()).ok()?;
    let width = code.width();
    let total_modules = width + QUIET_ZONE_MODULES * 2;
    let dimension = u32::try_from(total_modules)
        .ok()?
        .checked_mul(MODULE_PIXELS)?;

    let white = Rgba([255, 255, 255, 255]);
    let black = Rgba([0, 0, 0, 255]);
    let mut canvas = RgbaImage::from_pixel(dimension, dimension, white);

    for y in 0..width {
        for x in 0..width {
            if code[(x, y)] != Color::Dark {
                continue;
            }
            let start_x = ((x + QUIET_ZONE_MODULES) as u32) * MODULE_PIXELS;
            let start_y = ((y + QUIET_ZONE_MODULES) as u32) * MODULE_PIXELS;
            for dy in 0..MODULE_PIXELS {
                for dx in 0..MODULE_PIXELS {
                    canvas.put_pixel(start_x + dx, start_y + dy, black);
                }
            }
        }
    }

    let mut png = Vec::new();
    PngEncoder::new(&mut png)
        .write_image(
            canvas.as_raw(),
            dimension,
            dimension,
            ColorType::Rgba8.into(),
        )
        .ok()?;
    Some(png)
}

pub(super) fn build_qr_image(content: &str) -> Option<Arc<Image>> {
    let bytes = encode_qr_png(content)?;
    Some(Arc::new(Image::from_bytes(ImageFormat::Png, bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_scannable_square_png_with_white_quiet_zone() {
        let link = "rorotify://gam/0123456789abcdef0123456789abcdef#invite=test_secret_token";
        let bytes = encode_qr_png(link).unwrap();
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));

        let decoded = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
            .unwrap()
            .to_rgba8();
        let code = QrCode::new(link.as_bytes()).unwrap();
        let expected = ((code.width() + QUIET_ZONE_MODULES * 2) as u32) * MODULE_PIXELS;
        assert_eq!(decoded.width(), expected);
        assert_eq!(decoded.height(), expected);

        let white = Rgba([255, 255, 255, 255]);
        let black = Rgba([0, 0, 0, 255]);
        assert_eq!(*decoded.get_pixel(0, 0), white);
        assert_eq!(*decoded.get_pixel(expected - 1, expected - 1), white);
        assert!(decoded.pixels().any(|pixel| *pixel == black));
        assert!(decoded.pixels().any(|pixel| *pixel == white));
    }

    #[test]
    fn builds_gpui_png_image_from_invite_link() {
        let image = build_qr_image("rorotify://gam/group#invite=secret").unwrap();
        assert_eq!(image.format(), ImageFormat::Png);
        assert!(image.bytes().starts_with(b"\x89PNG\r\n\x1a\n"));
    }
}
