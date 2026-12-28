use nonogram_core::ClueFile;
use nonogram_reader::{ClueReader, DEFAULT_THRESHOLD};
use nonogram_vision::{crop_clue_cells, detect, load_photo};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures");
const MODEL: &[u8] = include_bytes!("../../../models/clue-reader.onnx");

fn check(name: &str) {
    let bytes = std::fs::read(format!("{FIXTURES}/photos/{name}.jpg")).expect("fixture photo");
    let photo = load_photo(&bytes).expect("fixture photo decodes");
    let lattice = detect(&photo, None).unwrap_or_else(|e| panic!("{name}: {e}"));
    let cells = crop_clue_cells(&photo, &lattice);
    let read = ClueReader::new(MODEL).expect("model loads").read_clues(
        &cells.columns,
        &cells.rows,
        DEFAULT_THRESHOLD,
    );

    let text = std::fs::read_to_string(format!("{FIXTURES}/clues/{name}.txt")).expect("clue file");
    let truth = ClueFile::parse(&text).expect("clue file parses");

    let mut total = 0;
    let mut matching = 0;
    for (kind, got, want) in [
        ("row", &read.clues.rows, &truth.clues.rows),
        ("column", &read.clues.columns, &truth.clues.columns),
    ] {
        assert_eq!(got.len(), want.len(), "{name}: {kind} count");
        for (index, (got, want)) in got.iter().zip(want).enumerate() {
            total += 1;
            if got == want {
                matching += 1;
            } else {
                println!(
                    "{name}: {kind} {}: read {got:?}, expected {want:?}",
                    index + 1
                );
            }
        }
    }
    println!("{name}: {matching}/{total} lines match");
    assert!(
        matching * 100 >= total * 98,
        "{name}: only {matching}/{total} lines match"
    );
}

#[test]
fn reads_booklet_puzzle_01() {
    check("booklet-puzzle-01");
}

#[test]
fn reads_booklet_puzzle_05() {
    check("booklet-puzzle-05");
}

#[test]
fn reads_booklet_puzzle_07() {
    check("booklet-puzzle-07");
}

#[test]
fn reads_booklet_puzzle_08() {
    check("booklet-puzzle-08");
}

#[test]
fn reads_booklet_puzzle_14() {
    check("booklet-puzzle-14");
}

#[test]
fn reads_booklet_puzzle_15() {
    check("booklet-puzzle-15");
}

#[test]
fn reads_booklet_puzzle_27() {
    check("booklet-puzzle-27");
}

#[test]
fn reads_booklet_puzzle_30() {
    check("booklet-puzzle-30");
}

#[test]
fn reads_booklet_puzzle_31() {
    check("booklet-puzzle-31");
}

#[test]
fn reads_booklet_puzzle_32() {
    check("booklet-puzzle-32");
}

#[test]
fn reads_booklet_puzzle_36() {
    check("booklet-puzzle-36");
}

#[test]
fn reads_booklet_puzzle_42() {
    check("booklet-puzzle-42");
}

#[test]
fn reads_booklet_puzzle_44() {
    check("booklet-puzzle-44");
}

#[test]
fn reads_booklet_puzzle_48() {
    check("booklet-puzzle-48");
}

#[test]
fn reads_magazine_puzzle_09() {
    check("magazine-puzzle-09");
}

#[test]
fn reads_magazine_puzzle_31() {
    check("magazine-puzzle-31");
}
