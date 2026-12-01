use std::io::Cursor;

use image::{DynamicImage, GrayImage, ImageDecoder, ImageError, ImageReader, RgbImage};

/// The photo bytes aren't an image this crate can decode.
#[derive(Debug, thiserror::Error)]
#[error("can't decode the photo: {0}")]
pub struct ImageDecodeError(#[from] ImageError);

/// Decodes a JPEG or PNG and turns it upright according to its EXIF orientation.
pub fn load_photo(bytes: &[u8]) -> Result<RgbImage, ImageDecodeError> {
    let mut decoder = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(ImageError::IoError)?
        .into_decoder()?;
    let orientation = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    Ok(image.into_rgb8())
}

/// Grayscale from the darkest of the three channels, so red ink turns as dark as black ink.
pub fn darkest_channel(photo: &RgbImage) -> GrayImage {
    let pixels = photo
        .pixels()
        .map(|p| p.0[0].min(p.0[1]).min(p.0[2]))
        .collect();
    GrayImage::from_raw(photo.width(), photo.height(), pixels).expect("one byte per pixel")
}

#[cfg(test)]
mod tests {
    use image::{ImageFormat, Rgb};

    use super::*;

    #[test]
    fn darkest_channel_makes_red_ink_dark() {
        let photo = RgbImage::from_fn(2, 1, |x, _| {
            if x == 0 {
                Rgb([200, 30, 40])
            } else {
                Rgb([240, 235, 230])
            }
        });
        assert_eq!(darkest_channel(&photo).into_raw(), vec![30, 230]);
    }

    #[test]
    fn loads_a_png() {
        let photo = RgbImage::from_pixel(3, 2, Rgb([10, 20, 30]));
        let mut bytes = Vec::new();
        photo
            .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
            .unwrap();
        assert_eq!(load_photo(&bytes).unwrap(), photo);
    }

    #[test]
    fn rejects_bytes_that_are_not_an_image() {
        assert!(load_photo(b"not an image").is_err());
    }
}
