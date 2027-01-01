use super::{fields::Fields, FieldValue};
use crate::{rse, Error, Result};

// Observed indexed triangle batches used by saved dimension arrowheads. Their
// vertex type is resolved through the owning Meta table; index flags are kept
// as wire evidence, not interpreted as styles.
/// Vertex cap for one saved triangle batch (1,024 triangles).
pub(super) const MAX_TRIANGLE_VERTICES: usize = 3 * 1024;

pub(super) fn triangles(f: &mut Fields<'_, '_>) -> Result<()> {
    let index_flags = f
        .profile
        .triangle_flags()
        .ok_or_else(|| Error("unsupported saved triangle profile".into()))?;
    f.display_header()?;
    f.require(0x30000002)?;
    // Observed batches hold 1..2 triangles in the pinned fixtures and larger
    // hatch and arrowhead fills in production major28 drawings.
    let count = f.r.count(MAX_TRIANGLE_VERTICES)?;
    if count == 0 || count % 3 != 0 || f.r.u32()? < count as u32 {
        return Err(Error("unsupported saved triangle vertex count".into()));
    }
    let start = f.r.pos;
    let vertex_flags = f.point_type()?;
    f.add(
        "triangle_point_type_selector",
        start,
        FieldValue::U32(vec![vertex_flags]),
    );
    f.points("triangle_vertices", count)?;
    f.require(0x30000002)?;
    f.require(count as u32)?;
    if f.r.u32()? < count as u32 {
        return Err(Error("saved triangle index capacity below count".into()));
    }
    let start = f.r.pos;
    f.require(index_flags)?;
    f.add(
        "triangle_index_flags_unresolved",
        start,
        FieldValue::U32(vec![index_flags]),
    );
    rse::charge(f.work, count)?;
    let start = f.r.pos;
    let mut indices = Vec::with_capacity(count);
    for _ in 0..count {
        let index = f.r.u32()?;
        if index >= count as u32 {
            return Err(Error("saved triangle index out of range".into()));
        }
        indices.push(index);
    }
    f.add("triangle_indices", start, FieldValue::U32(indices));
    for expected in [0x30000002, 0, 0x30000002, 0, 0x105, 0x30000002, 0] {
        f.require(expected)?;
    }
    if f.profile.triangle_tail_zero() {
        f.require(0)?;
        f.require(0)?;
    } else {
        // Majors 6-10 store two words that are not always zero.
        let start = f.r.pos;
        let tail = vec![f.r.u32()?, f.r.u32()?];
        f.add("triangle_tail_unresolved", start, FieldValue::U32(tail));
    }
    f.r.finish()
}

pub(super) fn points(f: &mut Fields<'_, '_>) -> Result<()> {
    f.display_header()?;
    f.require(0x30000002)?;
    let n = f.r.count(65536)?;
    if n == 0 || f.r.u32()? < n as u32 {
        return Err(Error("unsupported drawing point list".into()));
    }
    f.point_type()?;
    f.points("xyz_points_candidate", n)?;
    if f.profile.point_list_suffix() && f.r.u8()? != 0 {
        return Err(Error("unknown drawing point list suffix".into()));
    }
    f.r.finish()
}

pub(super) fn group(f: &mut Fields<'_, '_>) -> Result<()> {
    f.display_header()?;
    f.references("child_references_unresolved")?;
    let start = f.r.pos;
    let branch = f.r.u8()?;
    f.add("transform_branch", start, FieldValue::U8(branch));
    match branch {
        0 => (), // Preserve absence; do not substitute an identity transform.
        1 => f.compact()?,
        _ => return Err(Error("unknown drawing group transform branch".into())),
    }
    f.r.finish()
}

pub(super) fn line(f: &mut Fields<'_, '_>) -> Result<()> {
    f.display_header()?;
    f.doubles("line_endpoints", 6)?;
    f.r.finish()
}
pub(super) fn circle(f: &mut Fields<'_, '_>) -> Result<()> {
    conic(f, false, false)
}
pub(super) fn arc(f: &mut Fields<'_, '_>) -> Result<()> {
    conic(f, true, false)
}

// Selected for observed SM disks (major26/28) and circular segments (major26).
// Native PDFs confirm filled disks and arcs closed by the chord, not two radii.
pub(super) fn annotation_circle(f: &mut Fields<'_, '_>) -> Result<()> {
    conic(f, false, true)
}
pub(super) fn annotation_arc(f: &mut Fields<'_, '_>) -> Result<()> {
    conic(f, true, true)
}
fn conic(f: &mut Fields<'_, '_>, arc: bool, allow_fill: bool) -> Result<()> {
    f.display_header()?;
    let (name, count) = if arc {
        ("arc_center_normal_axis_radius_angles", 12)
    } else {
        ("circle_center_normal_radius", 7)
    };
    f.doubles(name, count)?;
    let start = f.r.pos;
    match f.r.u8()? {
        0 => (),
        1 if allow_fill => f.add("filled_conic_candidate", start, FieldValue::U8(1)),
        _ => {
            return Err(Error(format!(
                "unknown {} suffix",
                if arc { "arc" } else { "circle" }
            )))
        }
    }
    f.r.finish()
}

pub(super) fn ellipse(f: &mut Fields<'_, '_>) -> Result<()> {
    f.display_header()?;
    f.doubles("ellipse_center_radii_axes_angles", 13)?;
    if f.r.u8()? != 0 {
        return Err(Error("unknown ellipse suffix".into()));
    }
    f.r.finish()?;
    // A record the display cannot draw discards its sheet. Leave such an
    // ellipse undecoded, like a spline whose arrays do not validate: the
    // display then omits this record alone (`display_type_not_decoded`).
    match f.fields.last().map(|field| &field.value) {
        Some(FieldValue::F64(values)) if ellipse_frame(values) => Ok(()),
        _ => Err(Error("degenerate stored ellipse".into())),
    }
}

/// An ellipse or elliptical arc in the plane of the sheet, as a production
/// major6 drawing stores it: the centre, two radii, the two axes as the rows
/// of a 2x2 matrix and an angle range. There the radii belong to the rows in
/// their order (lines of the same view touch the ellipses at the ends of
/// those axes, and none do with the radii exchanged), and the arcs of one
/// ellipse add up to whole turns.
///
/// A record outside the observed frame stays undecoded, so the display omits
/// it alone (`display_type_not_decoded`).
pub(super) fn planar_ellipse(f: &mut Fields<'_, '_>) -> Result<()> {
    f.display_header()?;
    f.doubles("planar_ellipse_center_radii_axes_angles", 10)?;
    f.r.finish()?;
    match f.fields.last().map(|field| &field.value) {
        Some(FieldValue::F64(values)) if planar_ellipse_frame(values) => Ok(()),
        _ => Err(Error("unestablished planar ellipse frame".into())),
    }
}

/// The observed frame of a planar ellipse: positive radii, a nonempty range
/// of at most one turn, and axes that form a reflection. A reflection equals
/// its transpose, so its rows and columns name the same axes; for a rotation
/// they would differ, and which of the two the record stores was not
/// established. The sense of the angle was not established either (see the
/// scene, which flags partial arcs).
pub(super) fn planar_ellipse_frame(v: &[f64]) -> bool {
    if v.len() != 10 {
        return false;
    }
    let (a, b, c, d) = (v[4], v[5], v[6], v[7]);
    (a * a + b * b - 1.).abs() <= 1e-9
        && (c * c + d * d - 1.).abs() <= 1e-9
        && (a * c + b * d).abs() <= 1e-9
        && (a * d - b * c + 1.).abs() <= 1e-9
        && v[2] > 0.
        && v[3] > 0.
        && v[9] > v[8]
        && v[9] - v[8] <= std::f64::consts::TAU + 1e-9
}

/// Whether the display can draw a stored ellipse (center, two radii, two axes
/// and an angle range): unit orthogonal axes, positive radii and a nonempty
/// range of at most one turn. These are the conditions of the scene's curve
/// geometry, in its order and with its tolerances.
pub(super) fn ellipse_frame(v: &[f64]) -> bool {
    if v.len() != 13 {
        return false;
    }
    let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
    let (axis, minor) = (&v[5..8], &v[8..11]);
    let normal = [
        axis[1] * minor[2] - axis[2] * minor[1],
        axis[2] * minor[0] - axis[0] * minor[2],
        axis[0] * minor[1] - axis[1] * minor[0],
    ];
    (dot(&normal, &normal) - 1.).abs() <= 1e-9
        && (dot(axis, axis) - 1.).abs() <= 1e-9
        && dot(&normal, axis).abs() <= 1e-9
        && (dot(minor, minor) - 1.).abs() <= 1e-9
        && dot(axis, minor).abs() <= 1e-9
        && v[3] > 0.
        && v[4] > 0.
        && v[12] > v[11]
        && v[12] - v[11] <= std::f64::consts::TAU + 1e-9
}
