//! Exact rearrangement of a 3D grid into a 2D grid with Loom.

use std::error::Error;

use spacecurve::{SpaceCurve, curves::loom::Loom};

/// Map a sample and recover it without interpolation or loss.
fn main() -> Result<(), Box<dyn Error>> {
    let volume = Loom::<u32, u64>::from_dimensions(3, 9)?;
    let image = Loom::<u32, u64>::from_dimensions(2, 27)?;
    let point = volume.point(243);
    let pixel = volume.regrid(&point, &image)?;
    assert_eq!(image.regrid(&pixel, &volume)?, point);
    println!(
        "3D {:?} → 2D {:?} (rank 243)",
        point.as_slice(),
        pixel.as_slice()
    );
    Ok(())
}
