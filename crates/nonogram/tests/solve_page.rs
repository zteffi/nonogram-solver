use image::RgbImage;
use nonogram::{GridCell, Page, PageVerdict, solve_photo};
use nonogram_vision::{Lattice, load_photo};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures");

fn partly_solved(name: &str) -> Vec<u8> {
    std::fs::read(format!("{FIXTURES}/partly-solved/{name}.jpg")).expect("fixture photo")
}

/// A fixture text grid, one character per cell.
fn grid(path: &str) -> Vec<Vec<char>> {
    std::fs::read_to_string(format!("{FIXTURES}/{path}"))
        .expect("fixture grid")
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.trim().chars().collect())
        .collect()
}

fn upright(bytes: &[u8]) -> RgbImage {
    load_photo(bytes).expect("decodes")
}

fn center(lattice: &Lattice, row: usize, column: usize) -> (u32, u32) {
    let corners = lattice.grid_cell(row, column);
    let x = corners.iter().map(|p| p.x).sum::<f64>() / 4.0;
    let y = corners.iter().map(|p| p.y).sum::<f64>() / 4.0;
    (x.round() as u32, y.round() as u32)
}

/// How much bluer than the photo the overlay is at a cell's center.
fn blue_gain(photo: &RgbImage, overlay: &RgbImage, at: (u32, u32)) -> i32 {
    let blueness = |p: [u8; 3]| i32::from(p[2]) - i32::from(p[0]);
    blueness(overlay[at].0) - blueness(photo[at].0)
}

#[test]
fn solving_tints_every_filled_cell_and_no_other() {
    let bytes = partly_solved("booklet-puzzle-03");
    let lattice = solve_photo(&bytes, None).unwrap().puzzle.lattice();
    let mut page = Page::check(&bytes).unwrap();

    let solved = page.solve().unwrap().clone();

    assert_eq!(solved.verdict, PageVerdict::Solution { wrong: Vec::new() });
    assert_eq!(solved.caption, "The whole solution.");
    let (photo, overlay) = (upright(&bytes), upright(&solved.overlay));
    for (row, line) in grid("clues/booklet-puzzle-03.solution.txt")
        .iter()
        .enumerate()
    {
        for (column, &cell) in line.iter().enumerate() {
            let gain = blue_gain(&photo, &overlay, center(&lattice, row, column));
            assert_eq!(gain > 60, cell == '#', "({row}, {column}): {gain}");
        }
    }
}

#[test]
fn solving_after_a_hint_leaves_no_hint_to_follow() {
    let mut page = Page::check(&partly_solved("booklet-puzzle-03")).unwrap();
    page.next_hint().unwrap();
    let solved = page.solve().unwrap().clone();
    assert_eq!(solved.verdict, PageVerdict::Solution { wrong: Vec::new() });

    assert!(page.next_hint().unwrap() == &solved, "the page changed");
}

/// A wrongly filled cell keeps its cross, since the solution can't be told from the pen otherwise.
#[test]
fn solving_a_page_with_mistakes_crosses_the_wrongly_filled_cells() {
    let bytes = partly_solved("booklet-puzzle-32-d");
    let lattice = solve_photo(&bytes, None).unwrap().puzzle.lattice();
    let solution = grid("clues/booklet-puzzle-32.solution.txt");
    let mut page = Page::check(&bytes).unwrap();
    let PageVerdict::Correction { cells } = page.current().verdict.clone() else {
        panic!("{:?}", page.current().verdict)
    };
    let wrongly_filled: Vec<GridCell> = cells
        .into_iter()
        .filter(|c| solution[c.row as usize][c.column as usize] != '#')
        .collect();
    assert!(!wrongly_filled.is_empty(), "the fixture has a wrong fill");

    let solved = page.solve().unwrap();

    assert_eq!(
        solved.verdict,
        PageVerdict::Solution {
            wrong: wrongly_filled.clone()
        }
    );
    assert_eq!(
        solved.caption,
        "The whole solution. Erase the crossed cells."
    );
    let overlay = upright(&solved.overlay);
    for cell in wrongly_filled {
        let [r, g, b] = overlay[center(&lattice, cell.row as usize, cell.column as usize)].0;
        assert!(r > 180 && g < 90 && b < 90, "{cell:?}: {r} {g} {b}");
    }
}

/// The clue reader isn't sure of some clues here, so there's no solution to show.
#[test]
fn solving_an_unreadable_page_changes_nothing() {
    let mut page = Page::check(&partly_solved("booklet-puzzle-31-d")).unwrap();
    let before = page.current().clone();
    assert!(matches!(before.verdict, PageVerdict::Unreadable { .. }));

    assert!(page.solve().unwrap() == &before, "the page changed");
}
