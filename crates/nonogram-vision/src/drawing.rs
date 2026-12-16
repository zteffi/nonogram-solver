//! Draws synthetic puzzles for tests.

use image::{Rgb, RgbImage};
use imageproc::drawing::draw_filled_rect_mut;
use imageproc::rect::Rect;

/// A printed puzzle to draw: a grid with clue strips above and to the left.
#[derive(Debug, Clone, Copy)]
pub struct Sketch {
    /// Canvas size in pixels.
    pub canvas: (u32, u32),
    /// Top-left corner of the whole lattice, strips included.
    pub origin: (i32, i32),
    pub cell: i32,
    /// Clue cells' size across their strip, when it differs from `cell`.
    pub clue_cell: Option<i32>,
    pub grid: (usize, usize),
    /// Clue cells above the grid and left of it.
    pub depths: (usize, usize),
    /// Every 5th grid line is thick when true.
    pub rhythm: bool,
    /// Lines run through the corner block when true.
    pub fill_corner: bool,
}

impl Sketch {
    pub const fn new(grid: (usize, usize), depths: (usize, usize)) -> Sketch {
        Sketch {
            canvas: (1000, 800),
            origin: (60, 50),
            cell: 24,
            clue_cell: None,
            grid,
            depths,
            rhythm: true,
            fill_corner: false,
        }
    }

    /// Pixel position of vertical line `column` and horizontal line `row`.
    pub fn at(&self, row: usize, column: usize) -> (i32, i32) {
        let (top, left) = self.depths;
        let offset = |line: usize, depth: usize| {
            let clue = self.clue_cell.unwrap_or(self.cell);
            line.min(depth) as i32 * clue + line.saturating_sub(depth) as i32 * self.cell
        };
        (
            self.origin.0 + offset(column, left),
            self.origin.1 + offset(row, top),
        )
    }

    pub fn draw(&self) -> RgbImage {
        let mut image = RgbImage::from_pixel(self.canvas.0, self.canvas.1, Rgb([245, 245, 240]));
        self.draw_on(&mut image);
        image
    }

    /// Paints grid cell (`row`, `column`) solid black, as with a pen, from
    /// line to line over both borders. Rows and columns count from the grid's top-left.
    pub fn fill_cell(&self, image: &mut RgbImage, row: usize, column: usize) {
        let (top, left) = self.depths;
        let (x0, y0) = self.at(top + row, left + column);
        let (x1, y1) = self.at(top + row + 1, left + column + 1);
        // Thick lines reach 3 pixels past their position.
        draw_filled_rect_mut(
            image,
            Rect::at(x0 - 3, y0 - 3).of_size((x1 - x0 + 7) as u32, (y1 - y0 + 7) as u32),
            Rgb([0, 0, 0]),
        );
    }

    /// Draws the puzzle onto `image`, ignoring `canvas`, so several puzzles can share a page.
    pub fn draw_on(&self, image: &mut RgbImage) {
        let (w, h) = self.grid;
        let (top, left) = self.depths;
        let (rows, columns) = (top + h, left + w);
        let ink = Rgb([30, 30, 30]);
        let thick = |line: usize, border: usize, size: usize| {
            line == border
                || line == border + size
                || (self.rhythm && line >= border && (line - border).is_multiple_of(5))
        };
        for row in 0..=rows {
            // Lines above the grid stop at the grid's left edge, unless the corner is filled.
            let from = if row < top && !self.fill_corner {
                left
            } else {
                0
            };
            let (x0, y) = self.at(row, from);
            let x1 = self.at(row, columns).0;
            let width = if thick(row, top, h) && row >= top {
                5
            } else {
                2
            };
            draw_filled_rect_mut(
                image,
                Rect::at(x0, y - width / 2).of_size((x1 - x0) as u32 + 2, width as u32),
                ink,
            );
        }
        for column in 0..=columns {
            let from = if column < left && !self.fill_corner {
                top
            } else {
                0
            };
            let (x, y0) = self.at(from, column);
            let y1 = self.at(rows, column).1;
            let width = if thick(column, left, w) && column >= left {
                5
            } else {
                2
            };
            draw_filled_rect_mut(
                image,
                Rect::at(x - width / 2, y0).of_size(width as u32, (y1 - y0) as u32 + 2),
                ink,
            );
        }
        // A digit-sized mark in every other clue cell.
        for row in 0..rows {
            for column in 0..columns {
                let in_strip = (row < top) != (column < left);
                if in_strip && (row + column) % 2 == 0 {
                    let (x, y) = self.at(row, column);
                    let (x1, y1) = self.at(row + 1, column + 1);
                    let (cw, ch) = (x1 - x, y1 - y);
                    draw_filled_rect_mut(
                        image,
                        Rect::at(x + cw / 3, y + ch / 4).of_size((cw / 3) as u32, (ch / 2) as u32),
                        ink,
                    );
                }
            }
        }
    }
}
