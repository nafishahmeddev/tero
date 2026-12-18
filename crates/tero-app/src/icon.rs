//! The window icon, decoded from the PNG rendered by `scripts/make-icons.py`.
use iced::window::{self, Icon};

const PNG: &[u8] = include_bytes!("../assets/icon-256.png");

/// `None` only if the embedded file is broken, which the test below rules out.
pub fn window_icon() -> Option<Icon> {
    let (rgba, width, height) = decode(PNG).ok()?;
    window::icon::from_rgba(rgba, width, height).ok()
}

fn decode(bytes: &[u8]) -> Result<(Vec<u8>, u32, u32), png::DecodingError> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info()?;
    let mut buf = vec![0; reader.output_buffer_size().unwrap_or_default()];
    let info = reader.next_frame(&mut buf)?;
    buf.truncate(info.buffer_size());
    // `normalize_to_color8` expands palettes and 16-bit samples, leaving
    // these four layouts.
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&[r, g, b]| [r, g, b, u8::MAX])
            .collect(),
        png::ColorType::GrayscaleAlpha => buf
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|&[v, a]| [v, v, v, a])
            .collect(),
        png::ColorType::Grayscale | png::ColorType::Indexed => {
            buf.iter().flat_map(|&v| [v, v, v, u8::MAX]).collect()
        }
    };
    Ok((rgba, info.width, info.height))
}

#[cfg(test)]
mod tests {
    #[test]
    fn embedded_icon_decodes() {
        let (rgba, w, h) = super::decode(super::PNG).unwrap();
        assert_eq!((w, h), (256, 256));
        assert_eq!(rgba.len(), 256 * 256 * 4);
        assert!(super::window_icon().is_some());
    }
}
