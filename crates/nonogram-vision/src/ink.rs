use image::GrayImage;

/// Brightness of ink in a mask.
pub const INK: u8 = 255;

/// Divides `gray` by its local mean over a `(2 * radius + 1)` square, so
/// shadows and gray backgrounds turn white and only marks darker than their
/// surroundings stay dark. 255 means "as bright as the neighborhood or brighter".
pub fn flatten(gray: &GrayImage, radius: u32) -> GrayImage {
    let mean = box_mean(gray, radius);
    let pixels = gray
        .pixels()
        .zip(mean)
        .map(|(p, m)| (255.0 * f32::from(p.0[0]) / m.max(1.0)).min(255.0) as u8)
        .collect();
    GrayImage::from_raw(gray.width(), gray.height(), pixels).expect("one byte per pixel")
}

/// Marks a pixel as ink when it's darker than `ratio` times the mean of its
/// `(2 * radius + 1)` square. Ink is 255, everything else 0.
pub fn threshold(flat: &GrayImage, radius: u32, ratio: f32) -> GrayImage {
    let mean = box_mean(flat, radius);
    let pixels = flat
        .pixels()
        .zip(mean)
        .map(|(p, m)| {
            if f32::from(p.0[0]) < ratio * m {
                INK
            } else {
                0
            }
        })
        .collect();
    GrayImage::from_raw(flat.width(), flat.height(), pixels).expect("one byte per pixel")
}

/// Mean of each pixel's `(2 * radius + 1)` square, clipped at the image border.
fn box_mean(image: &GrayImage, radius: u32) -> Vec<f32> {
    let (w, h) = (image.width() as usize, image.height() as usize);
    // sums[(y * (w + 1)) + x] is the sum of all pixels above and left of (x, y).
    let mut sums = vec![0u64; (w + 1) * (h + 1)];
    for y in 0..h {
        let mut row = 0u64;
        for x in 0..w {
            row += u64::from(image.get_pixel(x as u32, y as u32).0[0]);
            sums[(y + 1) * (w + 1) + x + 1] = sums[y * (w + 1) + x + 1] + row;
        }
    }
    let r = radius as usize;
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        let (y0, y1) = (y.saturating_sub(r), (y + r + 1).min(h));
        for x in 0..w {
            let (x0, x1) = (x.saturating_sub(r), (x + r + 1).min(w));
            let sum = sums[y1 * (w + 1) + x1] + sums[y0 * (w + 1) + x0]
                - sums[y0 * (w + 1) + x1]
                - sums[y1 * (w + 1) + x0];
            out.push(sum as f32 / ((x1 - x0) * (y1 - y0)) as f32);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use image::Luma;

    use super::*;

    #[test]
    fn box_mean_clips_at_the_border() {
        let image = GrayImage::from_raw(3, 1, vec![0, 30, 90]).unwrap();
        assert_eq!(box_mean(&image, 1), vec![15.0, 40.0, 60.0]);
    }

    #[test]
    fn flatten_whitens_a_shadow_but_keeps_a_line() {
        // A shadow darkens the right half; a dark line crosses both halves.
        let gray = GrayImage::from_fn(40, 40, |x, y| {
            let paper = if x < 20 { 220.0 } else { 110.0 };
            let ink = if y == 20 { 0.3 } else { 1.0 };
            Luma([(paper * ink) as u8])
        });
        let flat = flatten(&gray, 8);
        assert!(flat.get_pixel(5, 5).0[0] > 240);
        assert!(flat.get_pixel(35, 5).0[0] > 240);
        assert!(flat.get_pixel(5, 20).0[0] < 100);
        assert!(flat.get_pixel(35, 20).0[0] < 100);
    }

    #[test]
    fn threshold_marks_only_the_line() {
        let flat = GrayImage::from_fn(20, 20, |_, y| Luma([if y == 10 { 80 } else { 250 }]));
        let ink = threshold(&flat, 5, 0.8);
        assert_eq!(ink.get_pixel(3, 10).0[0], INK);
        assert_eq!(ink.get_pixel(3, 4).0[0], 0);
    }
}
