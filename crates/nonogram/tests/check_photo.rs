use image::RgbImage;
use nonogram::{GridCell, HintKind, PageCheck, PageVerdict, check_photo, solve_photo};
use nonogram_vision::{Lattice, Point, load_photo};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures");

fn photo(name: &str) -> Vec<u8> {
    std::fs::read(format!("{FIXTURES}/photos/{name}.jpg")).expect("fixture photo")
}

fn partly_solved(name: &str) -> Vec<u8> {
    std::fs::read(format!("{FIXTURES}/partly-solved/{name}.jpg")).expect("fixture photo")
}

/// The solution of the photo's puzzle (its name without the letter suffix), row by row.
fn solution(name: &str) -> Vec<Vec<bool>> {
    let puzzle = name
        .rsplit_once('-')
        .filter(|(_, s)| s.len() == 1)
        .map_or(name, |(p, _)| p);
    std::fs::read_to_string(format!("{FIXTURES}/clues/{puzzle}.solution.txt"))
        .expect("solution file")
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.trim().chars().map(|c| c == '#').collect())
        .collect()
}

fn upright(bytes: &[u8]) -> RgbImage {
    load_photo(bytes).expect("decodes")
}

fn pixel_at(points: &[Point]) -> (u32, u32) {
    let n = points.len() as f64;
    let x = points.iter().map(|p| p.x).sum::<f64>() / n;
    let y = points.iter().map(|p| p.y).sum::<f64>() / n;
    (x.round() as u32, y.round() as u32)
}

/// The photo's lattice, as `solve_photo` finds it.
fn lattice(bytes: &[u8]) -> Lattice {
    solve_photo(bytes, None).unwrap().puzzle.lattice()
}

fn check(bytes: &[u8], name: &str) -> PageCheck {
    check_photo(bytes).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// Asserts the check is a hint that agrees with the solution, and returns its cell and kind.
fn assert_hint_agrees(check: &PageCheck, name: &str) -> (GridCell, HintKind) {
    let PageVerdict::Hint { cell, kind, .. } = check.verdict else {
        panic!("{name}: {:?}", check.verdict)
    };
    let filled = solution(name)[cell.row as usize][cell.column as usize];
    assert_eq!(filled, kind == HintKind::Fill, "{name}: {cell:?} {kind:?}");
    (cell, kind)
}

#[test]
fn a_clean_page_gets_a_hint_that_agrees_with_the_solution() {
    let name = "booklet-puzzle-01";
    let bytes = photo(name);
    let check = check(&bytes, name);
    let (cell, kind) = assert_hint_agrees(&check, name);

    assert_eq!(&check.overlay[..2], &[0xFF, 0xD8]);
    let (before, after) = (upright(&bytes), upright(&check.overlay));
    assert_eq!(after.dimensions(), before.dimensions());
    let center = pixel_at(&lattice(&bytes).grid_cell(cell.row as usize, cell.column as usize));
    let (old, new) = (before[center], after[center]);
    match kind {
        HintKind::Fill => {
            let drop = i32::from(old[0]) - i32::from(new[0]);
            assert!(drop > 30, "red dropped by {drop}");
        }
        HintKind::Dot => {
            let near = new
                .0
                .iter()
                .zip([0, 80, 240])
                .all(|(&got, want)| (i32::from(got) - want).abs() <= 40);
            assert!(near, "{new:?}");
        }
    }
}

#[test]
fn a_turned_photo_gets_the_same_verdict() {
    let name = "booklet-puzzle-01";
    let bytes = photo(name);
    let turned = image::load_from_memory(&bytes).unwrap().rotate270();
    let mut png = Vec::new();
    turned
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let (straight, turned) = (check(&bytes, name), check(&png, name));
    assert_eq!(turned.verdict, straight.verdict);
    assert_eq!(turned.caption, straight.caption);
}

#[test]
fn corrections_name_only_real_mistakes() {
    let mistakes_e = [(4, 2), (6, 3), (7, 4), (8, 4), (9, 5), (10, 5), (11, 6)];
    let mistakes_f: Vec<(u32, u32)> = mistakes_e.iter().copied().chain([(20, 2)]).collect();
    for (name, mistakes) in [
        ("booklet-puzzle-32-d", mistakes_e.to_vec()),
        ("booklet-puzzle-32-e", mistakes_e.to_vec()),
        ("booklet-puzzle-32-f", mistakes_f),
    ] {
        let bytes = partly_solved(name);
        let check = check(&bytes, name);
        let PageVerdict::Correction { cells } = &check.verdict else {
            panic!("{name}: {:?}", check.verdict)
        };
        assert!(!cells.is_empty(), "{name}");
        let lattice = lattice(&bytes);
        let after = upright(&check.overlay);
        for cell in cells {
            assert!(
                mistakes.contains(&(cell.row, cell.column)),
                "{name}: {cell:?} isn't a mistake"
            );
            let p = after[pixel_at(&lattice.grid_cell(cell.row as usize, cell.column as usize))];
            assert!(
                p[0] > 200 && p[1] < 80 && p[2] < 80,
                "{name}: {cell:?} {p:?}"
            );
        }
        assert_eq!(check.caption, "Erase the marked cells.");
    }
}

#[test]
fn hints_on_partly_solved_pages_agree_with_the_solution() {
    for name in [
        "booklet-puzzle-03",
        "booklet-puzzle-32",
        "booklet-puzzle-32-b",
        "booklet-puzzle-32-c",
        "booklet-puzzle-36",
    ] {
        assert_hint_agrees(&check(&partly_solved(name), name), name);
    }
}

/// Photos sent from the app, which used to answer "Couldn't read the outlined clues".
#[test]
fn photos_sent_from_the_app_get_a_hint() {
    for name in [
        "booklet-puzzle-30",
        "booklet-puzzle-44",
        "booklet-puzzle-48",
    ] {
        assert_hint_agrees(&check(&photo(name), name), name);
    }
}

/// Sent from the app too: every cell is filled as in the solution.
#[test]
fn a_page_solved_in_marker_is_solved() {
    let name = "booklet-puzzle-25";
    let check = check(&partly_solved(name), name);
    assert_eq!(check.verdict, PageVerdict::Solved, "{}", check.caption);
}

#[test]
fn doubtful_clues_make_the_page_unreadable() {
    let name = "booklet-puzzle-31-d";
    let check = check(&partly_solved(name), name);
    let PageVerdict::Unreadable { clues } = &check.verdict else {
        panic!("{name}: {:?}", check.verdict)
    };
    assert!(!clues.is_empty());
    assert!(clues.iter().all(|clue| clue.doubtful), "{clues:?}");
    assert_eq!(
        check.caption,
        "Couldn't read the outlined clues. Retake the photo."
    );
}
