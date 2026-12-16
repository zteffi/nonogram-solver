use std::{
    fs::File,
    io::{BufWriter, Write},
    path::Path,
    process::ExitCode,
};

use image::{ImageFormat, RgbImage, codecs::jpeg::JpegEncoder};
use nonogram_vision::{detect, draw_marks, read_marks as read_cell_marks};

use crate::{EXIT_BAD_INPUT, photo_file};

const JPEG_QUALITY: u8 = 90;

/// Prints a draft marks file read from `photo_path`, and optionally the photo with the marks drawn on it.
pub fn read_marks(photo_path: &Path, debug_image: Option<&Path>) -> ExitCode {
    let mut photo = match photo_file::load(photo_path) {
        Ok(photo) => photo,
        Err(code) => return code,
    };
    let lattice = match detect(&photo, None) {
        Ok(lattice) => lattice,
        Err(err) => {
            eprintln!("error: {}: {err}", photo_path.display());
            return ExitCode::from(EXIT_BAD_INPUT);
        }
    };
    let marks = read_cell_marks(&photo, &lattice);
    if let Some(path) = debug_image {
        draw_marks(&mut photo, &lattice, &marks);
        if let Err(err) = write_image(&photo, path) {
            eprintln!("error: {}: can't write debug image: {err}", path.display());
            return ExitCode::from(EXIT_BAD_INPUT);
        }
    }
    print!("{}", marks.to_text());
    ExitCode::SUCCESS
}

/// Writes a PNG when the path ends in `.png`, otherwise a JPEG.
fn write_image(image: &RgbImage, path: &Path) -> Result<(), image::ImageError> {
    let is_png = path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("png"));
    if is_png {
        return image.save_with_format(path, ImageFormat::Png);
    }
    let mut file = BufWriter::new(File::create(path)?);
    JpegEncoder::new_with_quality(&mut file, JPEG_QUALITY).encode_image(image)?;
    // Dropping the writer would ignore a failed flush, leaving a cut-off JPEG.
    file.flush().map_err(image::ImageError::IoError)
}
