/// Degree of the polynomial fitted to each grid line. Cubic follows page
/// curvature that bends one end of a line more than the other.
const DEGREE: usize = 3;

/// A smooth curve `offset = f(position)`. For a horizontal line, position is
/// x and offset is y; for a vertical line it's the other way round.
#[derive(Debug, Clone, PartialEq)]
pub struct Curve {
    coeffs: [f64; DEGREE + 1],
    center: f64,
    scale: f64,
}

impl Curve {
    /// Least-squares fit through `(position, offset)` samples. Returns `None`
    /// when the samples span fewer than `DEGREE + 1` distinct positions.
    pub fn fit(samples: &[(f64, f64)]) -> Option<Curve> {
        let (min, max) = samples
            .iter()
            .fold((f64::MAX, f64::MIN), |(lo, hi), &(p, _)| {
                (lo.min(p), hi.max(p))
            });
        let mut positions: Vec<f64> = samples.iter().map(|&(p, _)| p).collect();
        positions.sort_by(f64::total_cmp);
        positions.dedup();
        if positions.len() <= DEGREE {
            return None;
        }
        // Map positions to [-1, 1] so the normal equations stay well conditioned.
        let center = (min + max) / 2.0;
        let scale = ((max - min) / 2.0).max(1.0);
        let n = DEGREE + 1;
        let mut ata = [[0.0; DEGREE + 1]; DEGREE + 1];
        let mut atb = [0.0; DEGREE + 1];
        for &(p, offset) in samples {
            let powers = powers((p - center) / scale);
            for i in 0..n {
                for j in 0..n {
                    ata[i][j] += powers[i] * powers[j];
                }
                atb[i] += powers[i] * offset;
            }
        }
        let coeffs = solve(ata, atb)?;
        Some(Curve {
            coeffs,
            center,
            scale,
        })
    }

    /// The offset of the curve at `position`.
    pub fn at(&self, position: f64) -> f64 {
        let powers = powers((position - self.center) / self.scale);
        self.coeffs.iter().zip(powers).map(|(c, p)| c * p).sum()
    }

    /// Root-mean-square distance between the curve and `samples`.
    pub fn rms_error(&self, samples: &[(f64, f64)]) -> f64 {
        let sum: f64 = samples.iter().map(|&(p, o)| (self.at(p) - o).powi(2)).sum();
        (sum / samples.len() as f64).sqrt()
    }
}

fn powers(t: f64) -> [f64; DEGREE + 1] {
    let mut out = [1.0; DEGREE + 1];
    for i in 1..=DEGREE {
        out[i] = out[i - 1] * t;
    }
    out
}

/// Solves `a * x = b` by Gaussian elimination with partial pivoting.
fn solve<const N: usize>(mut a: [[f64; N]; N], mut b: [f64; N]) -> Option<[f64; N]> {
    for col in 0..N {
        let pivot = (col..N).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))?;
        if a[pivot][col].abs() < 1e-12 {
            return None;
        }
        a.swap(col, pivot);
        b.swap(col, pivot);
        for row in col + 1..N {
            let factor = a[row][col] / a[col][col];
            for k in col..N {
                a[row][k] -= factor * a[col][k];
            }
            b[row] -= factor * b[col];
        }
    }
    let mut x = [0.0; N];
    for row in (0..N).rev() {
        let rest: f64 = (row + 1..N).map(|k| a[row][k] * x[k]).sum();
        x[row] = (b[row] - rest) / a[row][row];
    }
    Some(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_a_cubic_exactly() {
        let f = |x: f64| 3.0 + 0.5 * x - 0.01 * x * x + 0.0001 * x * x * x;
        let samples: Vec<_> = (0..50)
            .map(|x| (f64::from(x) * 4.0, f(f64::from(x) * 4.0)))
            .collect();
        let curve = Curve::fit(&samples).unwrap();
        for x in [0.0, 37.0, 196.0] {
            assert!((curve.at(x) - f(x)).abs() < 1e-6);
        }
        assert!(curve.rms_error(&samples) < 1e-6);
    }

    #[test]
    fn averages_noisy_samples_of_a_straight_line() {
        let samples: Vec<_> = (0..100)
            .map(|x| (f64::from(x), 10.0 + if x % 2 == 0 { 0.5 } else { -0.5 }))
            .collect();
        let curve = Curve::fit(&samples).unwrap();
        assert!((curve.at(50.0) - 10.0).abs() < 0.05);
        assert!((curve.rms_error(&samples) - 0.5).abs() < 0.05);
    }

    #[test]
    fn needs_enough_distinct_positions() {
        assert_eq!(
            Curve::fit(&[(1.0, 1.0), (1.0, 2.0), (2.0, 2.0), (3.0, 3.0)]),
            None
        );
    }
}
