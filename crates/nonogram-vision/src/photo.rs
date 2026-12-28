use std::io::Cursor;

use image::{
    DynamicImage, GrayImage, ImageDecoder, ImageError, ImageFormat, ImageReader, RgbImage,
};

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

/// The photo without its metadata, such as where it was taken, and without the
/// video a phone may append. A JPEG keeps its exact pixels and orientation; anything else
/// that decodes becomes an upright PNG.
pub fn without_metadata(bytes: &[u8]) -> Result<Vec<u8>, ImageDecodeError> {
    let mut decoder = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(ImageError::IoError)?
        .into_decoder()?;
    let orientation = decoder.orientation()?;
    if let Some(jpeg) = jpeg_without_metadata(bytes, orientation.to_exif()) {
        return Ok(jpeg);
    }
    let mut png = Vec::new();
    load_photo(bytes)?.write_to(&mut Cursor::new(&mut png), ImageFormat::Png)?;
    Ok(png)
}

/// Copies a JPEG up to its end marker, leaving out every application and
/// comment segment except JFIF's and Adobe's, which decoding needs. `None`
/// when the bytes aren't a complete JPEG.
fn jpeg_without_metadata(bytes: &[u8], orientation: u8) -> Option<Vec<u8>> {
    const START: [u8; 2] = [0xFF, 0xD8];
    let mut rest = bytes.strip_prefix(&START)?;
    let mut out = START.to_vec();
    // An EXIF segment that holds one entry, the orientation.
    out.extend(b"\xFF\xE1\x00\x22Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0");
    out.extend([orientation, 0, 0, 0, 0, 0, 0, 0]);

    loop {
        let [0xFF, marker, tail @ ..] = rest else {
            return None;
        };
        match marker {
            // Padding before a marker.
            0xFF => rest = &rest[1..],
            0xD9 => {
                out.extend([0xFF, 0xD9]);
                return Some(out);
            }
            _ => {
                let length = usize::from(u16::from_be_bytes([*tail.first()?, *tail.get(1)?]));
                let mut end = 2 + length;
                if *marker == 0xDA {
                    end += scan_length(rest.get(end..)?)?;
                }
                let segment = rest.get(..end)?;
                if !matches!(marker, 0xE1..=0xED | 0xEF | 0xFE) {
                    out.extend(segment);
                }
                rest = &rest[end..];
            }
        }
    }
}

/// How many bytes of compressed picture data come before the next marker. In
/// that data, FF is followed by 00, or by a restart marker, D0 to D7.
fn scan_length(data: &[u8]) -> Option<usize> {
    data.windows(2)
        .position(|pair| pair[0] == 0xFF && !matches!(pair[1], 0x00 | 0xD0..=0xD7))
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
    use image::Rgb;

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

    const SECRET: &[u8] = b"48.1486 N 17.1077 E";

    fn segment(marker: u8, payload: &[u8]) -> Vec<u8> {
        let length = u16::try_from(payload.len() + 2).unwrap().to_be_bytes();
        [&[0xFF, marker], &length[..], payload].concat()
    }

    /// An EXIF block with the given orientation, followed by `SECRET`.
    fn exif(orientation: u8) -> Vec<u8> {
        let mut payload = b"Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0".to_vec();
        payload.extend([orientation, 0, 0, 0, 0, 0, 0, 0]);
        payload.extend(SECRET);
        payload
    }

    fn contains(bytes: &[u8], what: &[u8]) -> bool {
        bytes.windows(what.len()).any(|window| window == what)
    }

    /// Wider than tall, with a different color in each corner.
    fn picture() -> RgbImage {
        RgbImage::from_fn(48, 32, |x, y| {
            Rgb([(x * 5) as u8, (y * 7) as u8, if x < 24 { 30 } else { 200 }])
        })
    }

    fn encoded(format: ImageFormat) -> Vec<u8> {
        let mut bytes = Vec::new();
        picture()
            .write_to(&mut Cursor::new(&mut bytes), format)
            .unwrap();
        bytes
    }

    /// A phone photo: turned, with EXIF, XMP and a comment, and a video after the picture.
    fn phone_photo(orientation: u8) -> Vec<u8> {
        let jpeg = encoded(ImageFormat::Jpeg);
        [
            &jpeg[..2],
            &segment(0xE1, &exif(orientation)),
            &segment(0xE1, &[b"http://ns.adobe.com/xap/1.0/\0", SECRET].concat()),
            &segment(0xE2, &[b"MPF\0", SECRET].concat()),
            &segment(0xFE, SECRET),
            &jpeg[2..],
            b"ftypmp42",
            SECRET,
        ]
        .concat()
    }

    #[test]
    fn metadata_is_removed_from_a_jpeg() {
        let photo = phone_photo(6);
        assert!(contains(&photo, SECRET));

        assert!(!contains(&without_metadata(&photo).unwrap(), SECRET));
    }

    #[test]
    fn a_jpeg_without_metadata_shows_the_same_pixels_the_same_way_up() {
        for orientation in 1..=8 {
            let photo = phone_photo(orientation);
            let stripped = without_metadata(&photo).unwrap();

            assert!(stripped.len() < photo.len(), "nothing removed");
            assert!(
                load_photo(&stripped).unwrap() == load_photo(&photo).unwrap(),
                "orientation {orientation}"
            );
        }
        assert_eq!(load_photo(&phone_photo(6)).unwrap().dimensions(), (32, 48));
    }

    #[test]
    fn metadata_is_removed_from_a_png() {
        let png = encoded(ImageFormat::Png);
        // A text chunk after the 8-byte signature and the 25-byte header chunk.
        let text = [b"tEXt", &b"Comment\0"[..], SECRET].concat();
        let length = u32::try_from(text.len() - 4).unwrap().to_be_bytes();
        let photo = [
            &png[..33],
            &length,
            &text,
            &crc32(&text).to_be_bytes(),
            &png[33..],
        ]
        .concat();
        assert!(contains(&photo, SECRET));

        let stripped = without_metadata(&photo).unwrap();

        assert!(!contains(&stripped, SECRET));
        assert_eq!(load_photo(&stripped).unwrap(), picture());
    }

    fn crc32(bytes: &[u8]) -> u32 {
        !bytes.iter().fold(!0, |crc, &byte| {
            (0..8).fold(crc ^ u32::from(byte), |crc, _| {
                (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg())
            })
        })
    }

    /// A JPEG cut off before its end can still decode, but can't be copied segment by segment.
    #[test]
    fn metadata_is_removed_from_a_jpeg_without_an_end() {
        let jpeg = encoded(ImageFormat::Jpeg);
        let photo = [
            &jpeg[..2],
            &segment(0xE1, &exif(6)),
            &jpeg[2..jpeg.len() - 2],
        ]
        .concat();
        let shown = load_photo(&photo).expect("decodes without an end marker");

        let stripped = without_metadata(&photo).unwrap();

        assert!(!contains(&stripped, SECRET));
        assert_eq!(load_photo(&stripped).unwrap(), shown);
    }

    #[test]
    fn metadata_cant_be_removed_from_bytes_that_are_not_an_image() {
        assert!(without_metadata(b"not an image").is_err());
    }
}
