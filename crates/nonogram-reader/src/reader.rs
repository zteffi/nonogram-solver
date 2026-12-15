use std::io::Cursor;

use image::GrayImage;
use nonogram_core::ClueFile;
use tract_onnx::prelude::*;

use crate::assemble::{CellReading, assemble_clues};

#[cfg(test)]
use image::Luma;

/// Side length of the square patches the model reads.
const PATCH: usize = 32;

/// Confidence below which a reading is flagged as doubtful. See the
/// "Recommended threshold" section of `training/reports/accuracy.md`.
pub const DEFAULT_THRESHOLD: f32 = 0.99;

type Model = Arc<TypedRunnableModel>;

/// The model file could not be loaded.
#[derive(Debug, thiserror::Error)]
#[error("can't load the clue reader model: {0}")]
pub struct ModelLoadError(String);

fn argmax(values: &[f32]) -> (usize, f32) {
    values
        .iter()
        .copied()
        .enumerate()
        .fold((0, f32::MIN), |best, (index, value)| {
            if value > best.1 { (index, value) } else { best }
        })
}

/// Turns the model's `tens` (6 classes) and `units` (11 classes) probabilities
/// into a reading. Confidence is the product of the two top probabilities.
/// Combinations that can't be printed (tens without units, or a lone units
/// `0`) read with confidence 0.
pub fn decode(tens: &[f32], units: &[f32]) -> CellReading {
    let (tens_class, tens_p) = argmax(tens);
    let (units_class, units_p) = argmax(units);
    let confidence = tens_p * units_p;
    match (tens_class, units_class) {
        (0, 0) => CellReading {
            number: None,
            confidence,
        },
        // No tens and a units 0 can't be printed: invalid, like tens alone.
        (0, 1) => CellReading {
            number: None,
            confidence: 0.0,
        },
        (tens, 0) => CellReading {
            number: Some(tens as u32),
            confidence: 0.0,
        },
        (tens, units) => CellReading {
            number: Some(tens as u32 * 10 + (units as u32 - 1)),
            confidence,
        },
    }
}

/// Fails unless the model takes `[1, 1, 32, 32]` and returns `[1, 6]` and `[1, 11]`.
fn check_shapes(model: &TypedModel) -> TractResult<()> {
    let shapes = |outlets: &[OutletId]| -> TractResult<Vec<Option<Vec<usize>>>> {
        outlets
            .iter()
            .map(|&outlet| {
                Ok(model
                    .outlet_fact(outlet)?
                    .shape
                    .as_concrete()
                    .map(<[usize]>::to_vec))
            })
            .collect()
    };
    let inputs = shapes(model.input_outlets()?)?;
    if inputs != [Some(vec![1, 1, PATCH, PATCH])] {
        return Err(TractError::msg(format!(
            "expected one input of shape [1, 1, {PATCH}, {PATCH}], found {inputs:?}"
        )));
    }
    let outputs = shapes(model.output_outlets()?)?;
    if outputs != [Some(vec![1, 6]), Some(vec![1, 11])] {
        return Err(TractError::msg(format!(
            "expected two outputs of shapes [1, 6] and [1, 11], found {outputs:?}"
        )));
    }
    Ok(())
}

/// Reads clue-cell patches with the bundled ONNX model.
pub struct ClueReader {
    model: Model,
}

impl ClueReader {
    pub fn new(onnx: &[u8]) -> Result<ClueReader, ModelLoadError> {
        let load = || -> TractResult<Model> {
            let model = tract_onnx::onnx()
                .model_for_read(&mut Cursor::new(onnx))?
                .into_optimized()?;
            check_shapes(&model)?;
            model.into_runnable()
        };
        load()
            .map(|model| ClueReader { model })
            .map_err(|err| ModelLoadError(err.to_string()))
    }

    /// Reads one 32x32 patch. Panics if the patch has another size.
    pub fn read_cell(&self, patch: &GrayImage) -> CellReading {
        let (tens, units) = self.probabilities(patch);
        decode(&tens, &units)
    }

    /// The model's `tens` and `units` probabilities for one 32x32 patch.
    pub(crate) fn probabilities(&self, patch: &GrayImage) -> (Vec<f32>, Vec<f32>) {
        assert_eq!(
            patch.dimensions(),
            (PATCH as u32, PATCH as u32),
            "clue patches must be 32x32"
        );
        let input = tract_ndarray::Array4::from_shape_fn((1, 1, PATCH, PATCH), |(_, _, y, x)| {
            f32::from(patch.get_pixel(x as u32, y as u32).0[0]) / 255.0
        });
        let outputs = self
            .model
            .run(tvec!(input.into_tensor().into()))
            .expect("the model runs on a 32x32 patch");
        let tens = outputs[0]
            .try_as_plain_ram()
            .and_then(|t| t.as_slice::<f32>())
            .expect("tens is f32");
        let units = outputs[1]
            .try_as_plain_ram()
            .and_then(|t| t.as_slice::<f32>())
            .expect("units is f32");
        (tens.to_vec(), units.to_vec())
    }

    /// Reads every patch and assembles the readings into a clues file.
    pub fn read_clues(
        &self,
        columns: &[Vec<GrayImage>],
        rows: &[Vec<GrayImage>],
        threshold: f32,
    ) -> ClueFile {
        assemble_clues(&self.read_cells(columns), &self.read_cells(rows), threshold)
    }

    /// Reads every patch, one reading per patch, line by line.
    pub fn read_cells(&self, lines: &[Vec<GrayImage>]) -> Vec<Vec<CellReading>> {
        lines
            .iter()
            .map(|line| line.iter().map(|patch| self.read_cell(patch)).collect())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODEL: &[u8] = include_bytes!("../../../models/clue-reader.onnx");

    #[test]
    fn reads_cells_line_by_line() {
        let reader = ClueReader::new(MODEL).unwrap();
        let blank = GrayImage::from_pixel(32, 32, Luma([230]));
        let read = reader.read_cells(&[vec![blank.clone(); 3], vec![blank; 2]]);
        assert_eq!(read.iter().map(Vec::len).collect::<Vec<_>>(), vec![3, 2]);
        assert!(read.iter().flatten().all(|cell| cell.number.is_none()));
    }

    #[test]
    fn decodes_a_two_digit_number() {
        let reading = decode(
            &[0.1, 0.9, 0.0, 0.0, 0.0, 0.0],
            &[0.0, 0.0, 0.0, 0.0, 0.0, 0.8, 0.0, 0.0, 0.0, 0.0, 0.2],
        );
        assert_eq!(reading.number, Some(14));
        assert!((reading.confidence - 0.72).abs() < 1e-6);
    }

    #[test]
    fn decodes_an_empty_cell() {
        let mut units = [0.005; 11];
        units[0] = 0.95;
        assert_eq!(decode(&[0.9, 0.1, 0.0, 0.0, 0.0, 0.0], &units).number, None);
    }

    #[test]
    fn tens_without_units_reads_as_the_digit_with_zero_confidence() {
        let mut units = [0.01; 11];
        units[0] = 0.9;
        assert_eq!(
            decode(&[0.0, 0.0, 0.9, 0.0, 0.0, 0.1], &units),
            CellReading {
                number: Some(2),
                confidence: 0.0
            }
        );
    }

    #[test]
    fn none_with_units_zero_reads_as_an_empty_cell_with_zero_confidence() {
        let mut units = [0.01; 11];
        units[1] = 0.9;
        assert_eq!(
            decode(&[0.9, 0.1, 0.0, 0.0, 0.0, 0.0], &units),
            CellReading {
                number: None,
                confidence: 0.0
            }
        );
    }

    #[test]
    fn probabilities_match_the_python_reference() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/parity");
        let patch = image::open(format!("{dir}/patch.png")).unwrap().to_luma8();
        let expected = std::fs::read_to_string(format!("{dir}/expected.txt")).unwrap();
        let parse = |line: &str| -> Vec<f32> {
            line.split_whitespace()
                .map(|v| v.parse().unwrap())
                .collect()
        };
        let mut lines = expected.lines();
        let (want_tens, want_units) = (parse(lines.next().unwrap()), parse(lines.next().unwrap()));
        let (tens, units) = ClueReader::new(MODEL).unwrap().probabilities(&patch);
        for (got, want) in [(tens, want_tens), (units, want_units)] {
            assert_eq!(got.len(), want.len());
            for (g, w) in got.iter().zip(&want) {
                assert!((g - w).abs() < 1e-4, "{g} vs {w}");
            }
        }
    }

    #[test]
    fn refuses_a_file_that_is_not_a_model() {
        assert!(ClueReader::new(b"not a model").is_err());
    }

    #[test]
    fn a_blank_patch_reads_as_empty() {
        let reader = ClueReader::new(MODEL).unwrap();
        let blank = GrayImage::from_pixel(32, 32, Luma([230]));
        assert_eq!(reader.read_cell(&blank).number, None);
    }

    #[test]
    #[should_panic(expected = "32x32")]
    fn refuses_a_patch_of_the_wrong_size() {
        ClueReader::new(MODEL)
            .unwrap()
            .read_cell(&GrayImage::new(16, 16));
    }
}
