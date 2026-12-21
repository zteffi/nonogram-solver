use image::RgbImage;
use nonogram::{Axis, GridCell, HintKind, Page, PageVerdict, check_photo, solve_photo};
use nonogram_vision::{Lattice, Point, load_photo};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures");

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

fn lattice(bytes: &[u8]) -> Lattice {
    solve_photo(bytes, None).unwrap().puzzle.lattice()
}

fn center(lattice: &Lattice, cell: GridCell) -> (u32, u32) {
    pixel_at(&lattice.grid_cell(cell.row as usize, cell.column as usize))
}

#[test]
fn next_hint_follows_the_previous_hint() {
    let name = "booklet-puzzle-03";
    let mut page = Page::check(&partly_solved(name)).unwrap();
    let PageVerdict::Hint { cell: first, .. } = page.current().verdict else {
        panic!("{:?}", page.current().verdict)
    };
    let next = page.next_hint().unwrap().clone();
    let PageVerdict::Hint { cell, kind, .. } = next.verdict else {
        panic!("{:?}", next.verdict)
    };
    assert_ne!(cell, first);
    assert_eq!(
        solution(name)[cell.row as usize][cell.column as usize],
        kind == HintKind::Fill
    );
}

#[test]
fn the_first_check_matches_check_photo() {
    let bytes = partly_solved("booklet-puzzle-03");
    assert_eq!(
        Page::check(&bytes).unwrap().into_current(),
        check_photo(&bytes).unwrap()
    );
}

#[test]
fn next_hint_on_a_correction_changes_nothing() {
    let mut page = Page::check(&partly_solved("booklet-puzzle-32-d")).unwrap();
    let before = page.current().clone();
    assert!(matches!(before.verdict, PageVerdict::Correction { .. }));
    assert_eq!(page.next_hint().unwrap(), &before);
}

/// At every step, each earlier hint is drawn faintly.
#[test]
fn earlier_hints_are_faint() {
    let name = "booklet-puzzle-03";
    let bytes = partly_solved(name);
    let (lattice, photo) = (lattice(&bytes), upright(&bytes));
    let mut page = Page::check(&bytes).unwrap();
    // Each earlier hint, with the red drop at its cell when it was the newest.
    let mut earlier: Vec<(GridCell, HintKind, i32)> = Vec::new();
    let mut previous = page.current().clone();
    for _ in 0..8 {
        let PageVerdict::Hint { cell, kind, .. } = previous.verdict else {
            break;
        };
        let at = center(&lattice, cell);
        let drop = i32::from(photo[at][0]) - i32::from(upright(&previous.overlay)[at][0]);
        earlier.push((cell, kind, drop));

        let next = page.next_hint().unwrap().clone();
        let overlay = upright(&next.overlay);
        for &(cell, kind, full_drop) in &earlier {
            let p = overlay[center(&lattice, cell)];
            match kind {
                HintKind::Fill => {
                    let faint_drop = i32::from(photo[center(&lattice, cell)][0]) - i32::from(p[0]);
                    assert!(faint_drop > 15, "{cell:?}: red dropped by {faint_drop}");
                    assert!(
                        full_drop - faint_drop >= 25,
                        "{cell:?}: faint {faint_drop}, full {full_drop}"
                    );
                }
                HintKind::Dot => {
                    let near =
                        p.0.iter()
                            .zip([140, 175, 250])
                            .all(|(&got, want)| (i32::from(got) - want).abs() <= 40);
                    assert!(near, "{cell:?}: {p:?}");
                }
            }
        }

        previous = next;
    }
    assert!(earlier.len() >= 2, "too few steps: {}", earlier.len());
}

/// The row or column that proves a hint isn't tinted: away from the hint's cell, its pixels match the photo.
#[test]
fn the_hints_line_isnt_tinted() {
    let bytes = partly_solved("booklet-puzzle-03");
    let (lattice, photo) = (lattice(&bytes), upright(&bytes));
    let check = Page::check(&bytes).unwrap().into_current();
    let PageVerdict::Hint {
        cell,
        line: Some(line),
        ..
    } = check.verdict
    else {
        panic!("{:?}", check.verdict)
    };
    let overlay = upright(&check.overlay);
    let size = match line.axis {
        Axis::Row => lattice.grid_width,
        Axis::Column => lattice.grid_height,
    } as u32;
    for i in (0..size).filter(|&i| i % 3 == 0) {
        let other = match line.axis {
            Axis::Row => GridCell {
                row: line.index,
                column: i,
            },
            Axis::Column => GridCell {
                row: i,
                column: line.index,
            },
        };
        if other == cell {
            continue;
        }
        let at = center(&lattice, other);
        let near = overlay[at]
            .0
            .iter()
            .zip(photo[at].0)
            .all(|(&got, want)| (i32::from(got) - i32::from(want)).abs() <= 12);
        assert!(near, "{other:?}: {:?} vs {:?}", overlay[at], photo[at]);
    }
}
