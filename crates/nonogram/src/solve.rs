use image::RgbImage;
use nonogram_core::{Axis, ClueFile, ClueRef, Clues, Solution, SolveOutcome, check, solve};
use nonogram_reader::{CellReading, ClueReader, DEFAULT_THRESHOLD, assemble_clues, number_slots};
use nonogram_vision::{Lattice, NoPuzzleFound, crop_clue_cells, detect, load_photo};

use crate::report::{Clue, Outcome, PhotoError, Puzzle, Report};

static MODEL: &[u8] = include_bytes!("../../../models/clue-reader.onnx");

/// Finds, reads, checks and solves the puzzle in a JPEG or PNG. With
/// `clue_override`, the text of a clues file, solves those clues instead of reading the photo's.
pub fn solve_photo(photo: &[u8], clue_override: Option<&str>) -> Result<Report, PhotoError> {
    let given = clue_override
        .map(|text| ClueFile::parse(text).map_err(|err| PhotoError::BadClues(err.to_string())))
        .transpose()?;
    let image = decode(photo)?;
    Ok(solve_image(&image, given)?.report)
}

/// What `solve_image` found, with the lattice and clues it found it from.
pub(crate) struct Solved {
    pub report: Report,
    pub lattice: Lattice,
    pub clues: Clues,
}

pub(crate) fn decode(photo: &[u8]) -> Result<RgbImage, PhotoError> {
    load_photo(photo).map_err(|err| PhotoError::ImageDecode(err.to_string()))
}

/// `solve_photo` on a decoded, upright photo.
pub(crate) fn solve_image(image: &RgbImage, given: Option<ClueFile>) -> Result<Solved, PhotoError> {
    let lattice =
        detect(image, None).map_err(|NoPuzzleFound(reason)| PhotoError::NoPuzzleFound(reason))?;

    let (file, clues) = match given {
        Some(file) => {
            let (clues_width, clues_height) = (file.clues.width(), file.clues.height());
            if (clues_width, clues_height) != (lattice.grid_width, lattice.grid_height) {
                return Err(PhotoError::CluesDontFit {
                    clues_width: clues_width as u32,
                    clues_height: clues_height as u32,
                    grid_width: lattice.grid_width as u32,
                    grid_height: lattice.grid_height as u32,
                });
            }
            let clues = given_clues(&file, &lattice);
            (file, clues)
        }
        None => read_clues(image, &lattice)?,
    };

    let check_failures = check(&file.clues).iter().map(ToString::to_string).collect();
    let outcome = match solve(&file.clues) {
        SolveOutcome::Unique(solution) => Outcome::Unique {
            filled: cells(&solution),
        },
        SolveOutcome::NoSolution => Outcome::NoSolution,
        SolveOutcome::Multiple(first, second) => Outcome::Multiple {
            first: cells(&first),
            second: cells(&second),
        },
    };
    Ok(Solved {
        report: Report {
            puzzle: Puzzle::from_lattice(&lattice),
            clues,
            check_failures,
            outcome,
        },
        lattice,
        clues: file.clues,
    })
}

fn cells(solution: &Solution) -> Vec<bool> {
    (0..solution.height())
        .flat_map(|row| (0..solution.width()).map(move |column| (row, column)))
        .map(|(row, column)| solution.is_filled(row, column))
        .collect()
}

fn depth(lattice: &Lattice, axis: Axis) -> usize {
    match axis {
        Axis::Row => lattice.left_depth,
        Axis::Column => lattice.top_depth,
    }
}

/// The clues of an override file, each in the slot a printed puzzle would put it.
fn given_clues(file: &ClueFile, lattice: &Lattice) -> Vec<Clue> {
    let doubtful = |axis, line, index| file.doubtful.contains(&ClueRef { axis, line, index });
    let mut out = Vec::new();
    for axis in [Axis::Row, Axis::Column] {
        let depth = depth(lattice, axis);
        for (line, numbers) in file.clues.lines(axis).iter().enumerate() {
            if numbers.is_empty() {
                out.push(Clue {
                    axis,
                    line: line as u32,
                    index: 0,
                    value: 0,
                    confidence: 1.0,
                    doubtful: doubtful(axis, line, 0),
                    slot: Some(depth as u32 - 1),
                });
                continue;
            }
            for (index, &value) in numbers.iter().enumerate() {
                out.push(Clue {
                    axis,
                    line: line as u32,
                    index: index as u32,
                    value,
                    confidence: 1.0,
                    doubtful: doubtful(axis, line, index),
                    slot: (numbers.len() <= depth).then(|| (depth - numbers.len() + index) as u32),
                });
            }
        }
    }
    out
}

/// Reads the photo's clue cells, keeping each number's cell and confidence.
fn read_clues(image: &RgbImage, lattice: &Lattice) -> Result<(ClueFile, Vec<Clue>), PhotoError> {
    let reader = ClueReader::new(MODEL).map_err(|err| PhotoError::ModelLoad(err.to_string()))?;
    let crops = crop_clue_cells(image, lattice);
    let columns = reader.read_cells(&crops.columns);
    let rows = reader.read_cells(&crops.rows);
    let file = assemble_clues(&columns, &rows, DEFAULT_THRESHOLD);

    let mut clues = Vec::new();
    for (axis, lines) in [(Axis::Row, &rows), (Axis::Column, &columns)] {
        let depth = depth(lattice, axis);
        for (line, cells) in lines.iter().enumerate() {
            clues.extend(line_clues(&file, axis, line, cells, depth));
        }
    }
    Ok((file, clues))
}

fn line_clues(
    file: &ClueFile,
    axis: Axis,
    line: usize,
    cells: &[CellReading],
    depth: usize,
) -> Vec<Clue> {
    let doubtful = |index| file.doubtful.contains(&ClueRef { axis, line, index });
    let numbers = &file.clues.lines(axis)[line];
    if numbers.is_empty() {
        let confidence = cells
            .iter()
            .map(|c| c.confidence)
            .fold(f32::INFINITY, f32::min);
        return vec![Clue {
            axis,
            line: line as u32,
            index: 0,
            value: 0,
            confidence,
            doubtful: doubtful(0),
            slot: Some(depth as u32 - 1),
        }];
    }
    number_slots(cells)
        .into_iter()
        .zip(numbers)
        .enumerate()
        .map(|(index, (slot, &value))| Clue {
            axis,
            line: line as u32,
            index: index as u32,
            value,
            confidence: cells[slot].confidence,
            doubtful: doubtful(index),
            slot: Some(slot as u32),
        })
        .collect()
}
