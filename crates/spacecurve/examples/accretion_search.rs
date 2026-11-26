//! Reproducible search for a center-rooted, face-continuous macro traversal.
//!
//! Run in release mode. Output contains candidate paths and search
//! measurements. This is a finite design search, not a proof of optimality.

use std::{env, fs, path::PathBuf};

use spacecurve::{curve_from_name, point::Point};

/// Small deterministic generator; no platform-dependent sampling.
struct Rng(u64);

impl Rng {
    /// Advance xorshift64*.
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(2685821657736338717)
    }

    /// Draw a value in [0, 1).
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Integer row-major voxel address.
fn address(p: [u32; 3], side: u32) -> usize {
    (p[0] + side * (p[1] + side * p[2])) as usize
}

/// Face adjacency on the macro grid.
fn adjacent(a: [u32; 3], b: [u32; 3]) -> bool {
    a.iter().zip(b).map(|(x, y)| x.abs_diff(y)).sum::<u32>() == 1
}

/// Ideal enclosed cube volume at the center of a voxel.
fn radial(p: [u32; 3], side: u32) -> f64 {
    let radius = p.iter().map(|&x| (2 * x + 1).abs_diff(side)).max().unwrap();
    (f64::from(radius) / f64::from(side)).powi(3)
}

/// Squared spatial separation, scaled by a lag's natural 3D length.
fn separation(a: [u32; 3], b: [u32; 3], lag: usize) -> f64 {
    a.iter()
        .zip(b)
        .map(|(&x, y)| f64::from(x.abs_diff(y)).powi(2))
        .sum::<f64>()
        / (lag as f64).powf(2.0 / 3.0)
}

/// Rank-coupled radial error and two-scale forward locality objective.
fn objective(path: &[[u32; 3]], side: u32, weight: f64) -> f64 {
    let n = path.len();
    let radial_error = path
        .iter()
        .enumerate()
        .map(|(i, &p)| ((i as f64 + 0.5) / n as f64 - radial(p, side)).powi(2))
        .sum::<f64>()
        / n as f64;
    let locality = [8, 32]
        .iter()
        .map(|&lag| {
            (0..n - lag)
                .map(|i| separation(path[i], path[i + lag], lag))
                .sum::<f64>()
                / (n - lag) as f64
        })
        .sum::<f64>()
        / 2.0;
    radial_error + weight * locality
}

/// Exact objective change under reversal of a contiguous path segment.
fn reversal_delta(path: &[[u32; 3]], side: u32, weight: f64, lo: usize, hi: usize) -> f64 {
    let n = path.len();
    let mirrored = |i: usize| {
        if (lo..=hi).contains(&i) {
            path[lo + hi - i]
        } else {
            path[i]
        }
    };
    // The constant squared-rank and squared-radius terms cancel.
    let mut change = 0.0;
    for (i, &point) in path.iter().enumerate().take(hi + 1).skip(lo) {
        change += 2.0 * (i as f64 + 0.5) / n as f64
            * (radial(point, side) - radial(mirrored(i), side))
            / n as f64;
    }
    for lag in [8, 32] {
        // Pairs wholly inside or outside a reversal keep their aggregate
        // distance. Only pairs crossing either boundary can change.
        for i in lo.saturating_sub(lag)..=(hi.min(n - lag - 1)) {
            let j = i + lag;
            if (lo..=hi).contains(&i) == (lo..=hi).contains(&j) {
                continue;
            }
            change += weight
                * (separation(mirrored(i), mirrored(j), lag) - separation(path[i], path[j], lag))
                / (2 * (n - lag)) as f64;
        }
    }
    change
}

/// One seeded search. The first point is fixed; all accepted moves preserve
/// adjacency.
fn search(side: u32, seed: u64, weight: f64, iterations: usize) -> (Vec<[u32; 3]>, f64, usize) {
    let curve = curve_from_name("moore", 3, side).unwrap();
    let center = Point::new(vec![side / 2 - 1; 3]);
    let offset = curve.index(&center);
    let mut path: Vec<[u32; 3]> = (0..curve.length())
        .map(|i| {
            let p = curve.point((offset + i) % curve.length());
            [p[0], p[1], p[2]]
        })
        .collect();
    let n = path.len();
    let mut ranks = vec![0; n];
    for (i, &p) in path.iter().enumerate() {
        ranks[address(p, side)] = i;
    }
    let mut rng = Rng(seed);
    let mut loss = objective(&path, side, weight);
    let mut best_loss = loss;
    let mut best = path.clone();
    let mut accepted = 0;
    for iteration in 0..iterations {
        // Mix endpoint backbites and internal grid-edge 2-opt reversals.
        let endpoint_move = rng.next() & 1 == 0;
        let i = if endpoint_move {
            n - 1
        } else {
            (rng.next() % (n - 1) as u64) as usize
        };
        let direction = (rng.next() % 6) as usize;
        let axis = direction / 2;
        let mut neighbor = path[i];
        if direction.is_multiple_of(2) {
            if neighbor[axis] == 0 {
                continue;
            }
            neighbor[axis] -= 1;
        } else {
            if neighbor[axis] + 1 == side {
                continue;
            }
            neighbor[axis] += 1;
        }
        let neighbor_rank = ranks[address(neighbor, side)];
        let (lo, hi) = if endpoint_move {
            if neighbor_rank >= n - 2 {
                continue;
            }
            (neighbor_rank + 1, n - 1)
        } else {
            let (first, last) = (i.min(neighbor_rank), i.max(neighbor_rank));
            if last >= n - 1 || last <= first + 1 || !adjacent(path[first + 1], path[last + 1]) {
                continue;
            }
            (first + 1, last)
        };
        let delta = reversal_delta(&path, side, weight, lo, hi);
        let phase = iteration as f64 / iterations as f64;
        let temperature = 0.001 * (0.00005_f64).powf(phase);
        if delta < 0.0 || rng.unit() < (-delta / temperature).exp() {
            path[lo..=hi].reverse();
            for index in lo..=hi {
                ranks[address(path[index], side)] = index;
            }
            loss += delta;
            accepted += 1;
            if loss < best_loss {
                best_loss = loss;
                best.clone_from(&path);
            }
        }
    }
    assert!(best.windows(2).all(|p| adjacent(p[0], p[1])));
    let exact = objective(&best, side, weight);
    assert!(
        (exact - best_loss).abs() < 1e-9,
        "incremental objective drift"
    );
    (best, exact, accepted)
}

/// Write independent candidate trials for later held-out comparison.
fn main() {
    let args: Vec<_> = env::args().collect();
    let output = PathBuf::from(args.get(1).map(String::as_str).unwrap_or("tmp/accretion"));
    let iterations = args.get(2).map(|s| s.parse().unwrap()).unwrap_or(300_000);
    fs::create_dir_all(&output).unwrap();
    println!("weight,seed,objective,radial_rmse,accepted");
    for weight in [0.0, 0.002, 0.01, 0.03] {
        for seed in [17, 29, 43] {
            let (path, loss, accepted) = search(8, seed, weight, iterations);
            let radial_rmse = objective(&path, 8, 0.0).sqrt();
            println!("{weight},{seed},{loss:.9},{radial_rmse:.9},{accepted}");
            fs::write(
                output.join(format!("path-{weight}-{seed}.json")),
                format!("{path:?}\n"),
            )
            .unwrap();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Check both boundary terms against a full independent recomputation.
    #[test]
    fn reversal_delta_matches_complete_objective() {
        let curve = curve_from_name("moore", 3, 4).unwrap();
        let path: Vec<_> = (0..curve.length())
            .map(|rank| {
                let point = curve.point(rank);
                [point[0], point[1], point[2]]
            })
            .collect();
        for weight in [0.0, 0.03] {
            let original = objective(&path, 4, weight);
            for lo in 0..path.len() {
                for hi in lo..path.len() {
                    let mut reversed = path.clone();
                    reversed[lo..=hi].reverse();
                    let delta = reversal_delta(&path, 4, weight, lo, hi);
                    assert!((objective(&reversed, 4, weight) - original - delta).abs() < 1e-12);
                }
            }
        }
    }

    /// Both search moves retain the start, coverage, and every face join.
    #[test]
    fn seeded_search_preserves_hamilton_path() {
        let (path, _, _) = search(8, 17, 0.01, 1000);
        assert_eq!(path[0], [3; 3]);
        let mut cells: Vec<_> = path.iter().map(|&point| address(point, 8)).collect();
        cells.sort_unstable();
        assert_eq!(cells, (0..512).collect::<Vec<_>>());
        assert!(path.windows(2).all(|pair| adjacent(pair[0], pair[1])));
    }
}
