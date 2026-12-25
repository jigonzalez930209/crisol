//! Placing atoms given in a lattice of any orientation inside the cell that is drawn.

use crisol_chem_core::UnitCell;

use crate::math::Vec3;

/// Lattice vectors as a file gives them, and the standard cell with the same shape.
///
/// A [`UnitCell`] keeps lengths and angles, and always lies with `a` along x and `b` in
/// the xy plane. Atoms kept in the frame of the file would fall outside the drawn cell.
pub(crate) struct Lattice {
    /// The cell in its standard orientation.
    pub cell: UnitCell,
    reciprocal: [Vec3; 3],
    left_handed: bool,
}

impl Lattice {
    /// `None` when the vectors span no volume.
    pub fn new(vectors: [Vec3; 3]) -> Option<Self> {
        let [a, b, c] = vectors;
        let volume = a.dot(b.cross(c));
        if !volume.is_finite() || volume.abs() <= 1.0e-9 {
            return None;
        }
        let angle = |u: Vec3, v: Vec3| {
            (u.dot(v) / (u.length() * v.length()))
                .clamp(-1.0, 1.0)
                .acos()
                .to_degrees()
        };
        let cell = UnitCell::new(
            a.length(),
            b.length(),
            c.length(),
            angle(b, c),
            angle(a, c),
            angle(a, b),
        )
        .ok()?;
        Some(Self {
            cell,
            reciprocal: [b.cross(c), c.cross(a), a.cross(b)].map(|vector| vector * (1.0 / volume)),
            left_handed: volume < 0.0,
        })
    }

    /// Where a Cartesian position of the file falls in the standard cell.
    pub fn place(&self, position: Vec3) -> Vec3 {
        let [a, b, c] = self.reciprocal.map(|vector| vector.dot(position));
        self.place_fractional(Vec3::new(a, b, c))
    }

    /// Where fractional coordinates fall in the standard cell.
    pub fn place_fractional(&self, fractional: Vec3) -> Vec3 {
        // The standard cell is right-handed. Reversing the three axes of a left-handed
        // lattice makes it so without mirroring the structure, and moving everything by
        // one cell along each keeps it inside.
        let fractional = if self.left_handed {
            Vec3::new(1.0, 1.0, 1.0) - fractional
        } else {
            fractional
        };
        let [x, y, z] = self
            .cell
            .fractional_to_cartesian([fractional.x, fractional.y, fractional.z]);
        Vec3::new(x, y, z)
    }
}
