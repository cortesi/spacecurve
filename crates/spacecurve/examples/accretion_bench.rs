//! Small reproducible point/index timing probe, not a statistical benchmark.
//!
//! Run with `cargo run -p spacecurve --release --example accretion_bench`.

use std::{hint::black_box, time::Instant};

use spacecurve::{
    SpaceCurve,
    curves::{
        accretion::{Accretion, Profile},
        hilbert::Hilbert,
    },
};

/// Number of warmed queries in each timing sample.
const QUERIES: usize = 100_000;

/// All families use the same deterministic rank sample at each grid size.
fn ranks(length: u64) -> Vec<u64> {
    let mut state = 17u64;
    (0..QUERIES)
        .map(|_| {
            state ^= state >> 12;
            state ^= state << 25;
            state ^= state >> 27;
            state.wrapping_mul(2685821657736338717) % length
        })
        .collect()
}

/// Measure query calls with coordinates precomputed outside inverse timing.
fn sample(name: &str, curve: &dyn SpaceCurve<Coord = u32, Index = u64>, side: u32, trial: usize) {
    let indices = ranks(curve.length());
    let points: Vec<_> = indices.iter().map(|&rank| curve.point(rank)).collect();
    for (&rank, point) in indices.iter().zip(&points).take(1000) {
        black_box(curve.point(black_box(rank)));
        black_box(curve.index(black_box(point)));
    }
    let started = Instant::now();
    for &rank in &indices {
        black_box(curve.point(black_box(rank)));
    }
    let forward = started.elapsed().as_secs_f64() * 1e9 / QUERIES as f64;
    let started = Instant::now();
    for point in &points {
        black_box(curve.index(black_box(point)));
    }
    let inverse = started.elapsed().as_secs_f64() * 1e9 / QUERIES as f64;
    println!("{name},{side},{trial},{QUERIES},{forward:.3},{inverse:.3}");
}

/// Emit three sequential timing samples per family and size as CSV.
fn main() {
    println!("curve,side,trial,queries,point_ns,index_ns");
    for side in [32u32, 1024, 1 << 20] {
        let hilbert = Hilbert::<u32, u64>::from_dimensions(3, side).unwrap();
        let radial = Accretion::<u32, u64>::with_profile(side, Profile::Radial).unwrap();
        let balanced = Accretion::<u32, u64>::new(side).unwrap();
        let compact = Accretion::<u32, u64>::with_profile(side, Profile::Compact).unwrap();
        for trial in 1..=3 {
            sample("hilbert", &hilbert, side, trial);
            sample("accretion-radial", &radial, side, trial);
            sample("accretion", &balanced, side, trial);
            sample("accretion-compact", &compact, side, trial);
        }
    }
}
