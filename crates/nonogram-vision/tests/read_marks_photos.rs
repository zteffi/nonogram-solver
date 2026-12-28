use nonogram_core::{Mark, Marks};
use nonogram_vision::{detect, load_photo, read_marks};

const PHOTOS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/photos");
const PARTLY_SOLVED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/partly-solved");

/// A clean page has nothing drawn in its grid, so every cell must read blank.
fn check(name: &str) {
    let bytes = std::fs::read(format!("{PHOTOS}/{name}.jpg")).expect("fixture photo exists");
    let photo = load_photo(&bytes).expect("fixture photo decodes");
    let lattice = detect(&photo, None).unwrap_or_else(|e| panic!("{name}: {e}"));
    let blank = Marks::blank(lattice.grid_width, lattice.grid_height);
    let marks = read_marks(&photo, &lattice);
    for row in 0..blank.height {
        for column in 0..blank.width {
            assert_eq!(
                marks.get(row, column),
                blank.get(row, column),
                "{name}: cell ({row}, {column})"
            );
        }
    }
}

#[test]
fn booklet_puzzle_01() {
    check("booklet-puzzle-01");
}

#[test]
fn booklet_puzzle_05() {
    check("booklet-puzzle-05");
}

#[test]
fn booklet_puzzle_07() {
    check("booklet-puzzle-07");
}

#[test]
fn booklet_puzzle_08() {
    check("booklet-puzzle-08");
}

#[test]
fn booklet_puzzle_14() {
    check("booklet-puzzle-14");
}

#[test]
fn booklet_puzzle_15() {
    check("booklet-puzzle-15");
}

#[test]
fn booklet_puzzle_27() {
    check("booklet-puzzle-27");
}

#[test]
fn booklet_puzzle_30() {
    check("booklet-puzzle-30");
}

#[test]
fn booklet_puzzle_31() {
    check("booklet-puzzle-31");
}

#[test]
fn booklet_puzzle_32() {
    check("booklet-puzzle-32");
}

#[test]
fn booklet_puzzle_36() {
    check("booklet-puzzle-36");
}

#[test]
fn booklet_puzzle_42() {
    check("booklet-puzzle-42");
}

#[test]
fn booklet_puzzle_44() {
    check("booklet-puzzle-44");
}

#[test]
fn booklet_puzzle_48() {
    check("booklet-puzzle-48");
}

#[test]
fn magazine_puzzle_09() {
    check("magazine-puzzle-09");
}

#[test]
fn magazine_puzzle_31() {
    check("magazine-puzzle-31");
}

fn symbol(mark: Mark) -> char {
    match mark {
        Mark::Blank => '.',
        Mark::Filled => '#',
        Mark::Dotted => 'x',
    }
}

/// A partly solved page must read no mark the marks file lacks, and agree
/// with the file on at least `floor` percent of the cells.
fn check_marks(name: &str, floor: f64) {
    let bytes = std::fs::read(format!("{PARTLY_SOLVED}/{name}.jpg")).expect("fixture photo exists");
    let photo = load_photo(&bytes).expect("fixture photo decodes");
    let lattice = detect(&photo, None).unwrap_or_else(|e| panic!("{name}: {e}"));
    let text = std::fs::read_to_string(format!("{PARTLY_SOLVED}/{name}.marks.txt"))
        .expect("marks file exists");
    let expected = Marks::parse(&text).expect("marks file parses");
    let marks = read_marks(&photo, &lattice);
    assert_eq!(
        (marks.width, marks.height),
        (expected.width, expected.height),
        "{name}: grid size"
    );
    let mut disagreements = Vec::new();
    let mut false_marks = 0;
    for row in 0..marks.height {
        for column in 0..marks.width {
            let (read, want) = (marks.get(row, column), expected.get(row, column));
            if read != want {
                if read != Mark::Blank {
                    false_marks += 1;
                }
                disagreements.push(format!(
                    "({}, {}): read {}, file {}",
                    row + 1,
                    column + 1,
                    symbol(read),
                    symbol(want)
                ));
            }
        }
    }
    let cells = marks.width * marks.height;
    let agreement = 100.0 * (cells - disagreements.len()) as f64 / cells as f64;
    assert!(
        false_marks == 0 && agreement >= floor,
        "{name}: {agreement:.2}% agree (floor {floor}%), {false_marks} false marks\n{}",
        disagreements.join("\n")
    );
}

// The plan asked for 98% agreement. The owner accepted these floors on
// 2026-12-16 instead: each is the reached agreement rounded down, because a
// missed mark only makes a hint name a cell that is already marked.
#[test]
fn partly_solved_03() {
    check_marks("booklet-puzzle-03", 100.0);
}

/// Solid black marker, with streaks in the large fills.
#[test]
fn partly_solved_25() {
    check_marks("booklet-puzzle-25", 96.0);
}

#[test]
fn partly_solved_31_d() {
    check_marks("booklet-puzzle-31-d", 94.0);
}

#[test]
fn partly_solved_32() {
    check_marks("booklet-puzzle-32", 100.0);
}

#[test]
fn partly_solved_32_b() {
    check_marks("booklet-puzzle-32-b", 100.0);
}

#[test]
fn partly_solved_32_c() {
    check_marks("booklet-puzzle-32-c", 98.0);
}

#[test]
fn partly_solved_32_d() {
    check_marks("booklet-puzzle-32-d", 98.0);
}

#[test]
fn partly_solved_32_e() {
    check_marks("booklet-puzzle-32-e", 97.0);
}

#[test]
fn partly_solved_32_f() {
    check_marks("booklet-puzzle-32-f", 96.0);
}

#[test]
fn partly_solved_36() {
    check_marks("booklet-puzzle-36", 100.0);
}
