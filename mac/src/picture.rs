//! A picture of the screen, small enough to be sent and looked at quickly.
//!
//! The whole picture takes 15 MB when it is unpacked, and the tunnel on the phone may take 50 in all (`ios/Route/Pressure.swift`), so it is
//! made smaller row by row while it is unpacked.

use image::codecs::jpeg::JpegEncoder;

/// The model needs no more to read what stands there.
pub const WIDTH: u32 = 620;
const QUALITY: u8 = 72;

#[derive(Debug, thiserror::Error)]
pub enum PictureError {
    #[error("the picture cannot be unpacked: {0}")]
    Png(#[from] png::DecodingError),
    #[error("the picture cannot be packed: {0}")]
    Jpeg(#[from] image::ImageError),
    #[error("the picture has {0} values for a point")]
    Colours(usize),
}

/// A PNG as a JPEG that is `WIDTH` points wide, or as wide as it was if that is less.
pub fn small(png: &[u8]) -> Result<Vec<u8>, PictureError> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
    // the screen may come with 16 bits for a colour
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info()?;
    let (width, height) = (reader.info().width.max(1), reader.info().height.max(1));
    let samples = reader.output_color_type().0.samples();
    // grey values are written once, and what comes after three colours is how much shines through
    let channel = |colour: usize| if samples >= 3 { colour } else { 0 };
    if !(1..=4).contains(&samples) {
        return Err(PictureError::Colours(samples));
    }
    let small_width = width.min(WIDTH);
    let small_height = (u64::from(height) * u64::from(small_width) / u64::from(width)).max(1) as u32;
    let mut packed = Vec::with_capacity((small_width * small_height * 3) as usize);
    let mut sums = vec![[0_u32; 4]; small_width as usize];
    let (mut row, mut small_row) = (0_u32, 0_u32);
    while let Some(line) = reader.next_row()? {
        // several rows of the picture become one: each point is the mean of all that fall into it
        for (at, point) in line.data().chunks_exact(samples).take(width as usize).enumerate() {
            let sum = &mut sums[at * small_width as usize / width as usize];
            for colour in 0..3 {
                sum[colour] += u32::from(point[channel(colour)]);
            }
            sum[3] += 1;
        }
        row += 1;
        let is_full = u64::from(row) * u64::from(small_height) / u64::from(height) > u64::from(small_row);
        if is_full && small_row < small_height {
            packed.extend(sums.iter().flat_map(|[red, green, blue, count]| [red, green, blue].map(|sum| (sum / (*count).max(1)) as u8)));
            sums.fill([0; 4]);
            small_row += 1;
        }
    }
    packed.resize((small_width * small_height * 3) as usize, 0);
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, QUALITY).encode(&packed, small_width, small_height, image::ExtendedColorType::Rgb8)?;
    Ok(jpeg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_gets_smaller_and_keeps_its_colours() {
        // as large as the owner's screen: red above, blue below
        let screen = image::RgbaImage::from_fn(1320, 2868, |_, y| if y < 1434 { image::Rgba([220, 20, 20, 255]) } else { image::Rgba([20, 20, 220, 255]) });
        let mut png = std::io::Cursor::new(Vec::new());
        screen.write_to(&mut png, image::ImageFormat::Png).expect("packed");
        let small = image::load_from_memory(&small(png.get_ref()).expect("a small one")).expect("a jpeg").into_rgb8();
        assert_eq!(small.dimensions(), (WIDTH, 1347));
        let (above, below) = (small.get_pixel(270, 100), small.get_pixel(270, 1250));
        assert!(above[0] > 190 && above[2] < 60 && below[2] > 190 && below[0] < 60, "{above:?} {below:?}");
        assert!(super::small(b"no picture").is_err());
    }
}
