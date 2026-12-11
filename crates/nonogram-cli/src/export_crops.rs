use std::{fmt::Write as _, fs, path::Path, process::ExitCode};

use image::GrayImage;
use nonogram_core::{Axis, ClueFile};
use nonogram_reader::place_clues;
use nonogram_vision::{crop_clue_cells, detect};

use crate::{EXIT_BAD_INPUT, photo_file};

/// One patch to write: its file name and the number it shows, if any.
struct Crop<'a> {
    name: String,
    label: Option<u32>,
    image: &'a GrayImage,
}

/// Saves every clue-cell patch of `photo_path` with the number its clues file says it shows.
pub fn export_crops(photo_path: &Path, clues_path: &Path, out: &Path) -> ExitCode {
    match try_export(photo_path, clues_path, out) {
        Ok(()) => ExitCode::SUCCESS,
        Err(code) => code,
    }
}

fn bad_input(message: String) -> ExitCode {
    eprintln!("error: {message}");
    ExitCode::from(EXIT_BAD_INPUT)
}

fn try_export(photo_path: &Path, clues_path: &Path, out: &Path) -> Result<(), ExitCode> {
    let photo = photo_file::load(photo_path)?;
    let lattice = detect(&photo, None)
        .map_err(|err| bad_input(format!("{}: {err}", photo_path.display())))?;

    let shown = clues_path.display();
    let text = fs::read_to_string(clues_path)
        .map_err(|err| bad_input(format!("can't read {shown}: {err}")))?;
    let file = ClueFile::parse(&text).map_err(|err| bad_input(format!("{shown}: {err}")))?;
    if !file.doubtful.is_empty() {
        return Err(bad_input(format!(
            "{shown}: {} clue(s) still marked with `?`; check them first",
            file.doubtful.len()
        )));
    }
    let (width, height) = (file.clues.columns.len(), file.clues.rows.len());
    if (width, height) != (lattice.grid_width, lattice.grid_height) {
        return Err(bad_input(format!(
            "{shown} has {width} columns and {height} rows, but the photo's grid is {}x{}",
            lattice.grid_width, lattice.grid_height
        )));
    }

    let place = |axis: Axis, lines: &[Vec<u32>], depth: usize| {
        lines
            .iter()
            .enumerate()
            .map(|(line, clues)| {
                place_clues(clues, depth)
                    .map_err(|err| bad_input(format!("{shown}: {axis} {}: {err}", line + 1)))
            })
            .collect::<Result<Vec<_>, _>>()
    };
    let column_labels = place(Axis::Column, &file.clues.columns, lattice.top_depth)?;
    let row_labels = place(Axis::Row, &file.clues.rows, lattice.left_depth)?;

    let cells = crop_clue_cells(&photo, &lattice);
    let mut crops = Vec::new();
    for (axis, images, labels) in [
        ("column", &cells.columns, &column_labels),
        ("row", &cells.rows, &row_labels),
    ] {
        for (line, (line_images, line_labels)) in images.iter().zip(labels).enumerate() {
            for (k, (image, label)) in line_images.iter().zip(line_labels).enumerate() {
                crops.push(Crop {
                    name: format!("{axis}-{line:02}-{k}.png"),
                    label: *label,
                    image,
                });
            }
        }
    }

    let stem = photo_path
        .file_stem()
        .map_or_else(|| "photo".into(), |s| s.to_string_lossy().into_owned());
    let folder = out.join(stem);
    if folder.exists() && !folder.join("labels.csv").exists() {
        return Err(bad_input(format!(
            "{} exists and isn't an export-crops folder; move it or choose another --out",
            folder.display()
        )));
    }
    write_crops(&folder, &crops)
        .map_err(|err| bad_input(format!("can't write to {}: {err}", folder.display())))?;
    let numbers = crops.iter().filter(|c| c.label.is_some()).count();
    println!(
        "wrote {} crops ({numbers} numbers) to {}",
        crops.len(),
        folder.display()
    );
    Ok(())
}

fn write_crops(folder: &Path, crops: &[Crop]) -> Result<(), Box<dyn std::error::Error>> {
    if folder.exists() {
        fs::remove_dir_all(folder)?;
    }
    fs::create_dir_all(folder)?;
    let mut csv = String::from("path,label\n");
    for crop in crops {
        crop.image.save(folder.join(&crop.name))?;
        match crop.label {
            Some(number) => writeln!(csv, "{},{number}", crop.name)?,
            None => writeln!(csv, "{},-", crop.name)?,
        }
    }
    fs::write(folder.join("labels.csv"), csv)?;
    Ok(())
}
