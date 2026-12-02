//! Saved IPT design records. References are raw words (low 31 bits = one-based
//! segment slot). Label children are in saved browser order, including the end marker.
use crate::{
    document::{Diagnostic, SourceSpan},
    property::guid,
    read::Reader,
    rse,
    saved_segment::{finite, head_b, refs, SavedSegment},
    Error, Limits, Result,
};
mod extrusion;
mod sketch;
pub use extrusion::Extrusion;
use serde::Serialize;
pub use sketch::Relation;
use std::collections::HashMap;
use std::io::Cursor;

const ROOT: &str = "90874d16-11d0-d1f8-0008-cabc0663dc09";
const END: &str = "8f41fd24-11d2-6eac-0008-2aab32a3dc09";
const LABEL: &str = "2b48a42b-11d2-6458-6000-74b79b49ebb0";
pub(crate) const PARAMETER: &str = "90874d26-11d0-d1f8-0008-cabc0663dc09";
const SKETCH: &str = "90874d11-11d0-d1f8-0008-cabc0663dc09";
const FEATURE: &str = "90874d91-11d0-d1f8-0008-cabc0663dc09";

#[derive(Debug, Serialize)]
pub struct Node<T> {
    pub node: usize,
    pub type_id: String,
    pub source: SourceSpan,
    #[serde(flatten)]
    pub value: T,
}
#[derive(Debug, Clone, Serialize)]
pub struct Parameter {
    pub name: String,
    pub unit_ref: u32,
    pub formula_ref: u32,
    /// Uninterpreted scalar immediately before the evaluated value.
    pub preceding_value: f64,
    pub evaluated_value: f64,
}
pub(crate) fn parameter(r: &mut Reader<'_>, major: u8) -> Result<Parameter> {
    r.skip(head_b(major))?;
    let name = r.utf16()?;
    r.skip(4)?;
    Ok(Parameter {
        name,
        unit_ref: r.u32()?,
        formula_ref: r.u32()?,
        preceding_value: finite(r)?,
        evaluated_value: finite(r)?,
    })
}

#[derive(Debug, Serialize)]
pub struct Label {
    pub owner_ref: u32,
    pub owner_node: Option<usize>,
    pub owner_type: Option<String>,
    pub child_nodes: Vec<Option<usize>>,
    pub position: u32,
    pub children: Vec<u32>,
    pub name: String,
    pub class_id: String,
}
#[derive(Debug, Serialize)]
pub struct Sketch {
    pub entity_refs: Vec<u32>,
    pub transform_ref: u32,
    pub trailing_ref: u32,
}
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SketchGeometry {
    Point {
        xy_cm: [f64; 2],
    },
    Line {
        point_refs: Vec<u32>,
    },
    Circle {
        point_refs: Vec<u32>,
        center_ref: u32,
        radius_cm: f64,
        closed: bool,
    },
}
#[derive(Debug, Serialize)]
pub struct SketchEntity {
    pub sketch_ref: u32,
    pub flags: u32,
    #[serde(flatten)]
    pub geometry: SketchGeometry,
}
#[derive(Debug, Serialize)]
pub struct Unit {
    pub numerator_refs: Vec<u32>,
    pub denominator_refs: Vec<u32>,
    /// Storage unit for a single known factor. Display units can differ.
    pub storage_unit: Option<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct Transform {
    pub matrix: [[f64; 4]; 4],
}
#[derive(Debug, Serialize)]
pub struct Feature {
    pub property_refs: Vec<u32>,
    pub extrusion: Option<Extrusion>,
}
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Formula {
    Literal { header_ref: u32, value: f64 },
    Parameter { header_ref: u32, operand_ref: u32 },
}
#[derive(Debug, Default, Serialize)]
pub struct HistoryTree {
    pub roots: Vec<usize>,
    pub end_of_part: Vec<usize>,
    pub entries: Vec<Node<Label>>,
}
#[derive(Debug, Default, Serialize)]
pub struct PartHistory {
    pub status: &'static str,
    pub source_sha256: String,
    pub segment_major: Option<u8>,
    pub history_tree: HistoryTree,
    pub sketch_constraints: Vec<Node<Relation>>,
    pub transforms_cm: Vec<Node<Transform>>,
    pub parameters: Vec<Node<Parameter>>,
    pub formulas: Vec<Node<Formula>>,
    pub units: Vec<Node<Unit>>,
    pub sketches: Vec<Node<Sketch>>,
    pub sketch_entities: Vec<Node<SketchEntity>>,
    pub features: Vec<Node<Feature>>,
    pub diagnostics: Vec<Diagnostic>,
}

impl PartHistory {
    fn observe(
        &mut self,
        seg: &SavedSegment,
        rec: &rse::Record,
        source: SourceSpan,
        work: &mut usize,
    ) -> Result<()> {
        let data = seg.data(rec);
        let mut r = Reader::new(data);
        let node = rec.ordinal + 1;
        let type_id = guid(&rec.kind);
        let head_a = 22 + if seg.major >= 28 { 4 } else { 0 };
        macro_rules! save {
            ($target:ident,$value:expr) => {{
                let value = $value;
                self.$target.push(Node {
                    node,
                    type_id,
                    source,
                    value,
                });
            }};
        }
        match type_id.as_str() {
            ROOT => self.history_tree.roots.push(node),
            END => self.history_tree.end_of_part.push(node),
            PARAMETER => save!(parameters, parameter(&mut r, seg.major)?),
            "f8a779fd-11d2-098f-c000-5a9a2378d04f" => {
                r.skip(6)?;
                let numerator_refs = refs(&mut r, 3, work)?;
                let denominator_refs = refs(&mut r, 3, work)?;
                let storage_unit = match (numerator_refs.as_slice(), denominator_refs.as_slice()) {
                    ([one], []) => {
                        seg.get(*one)
                            .and_then(|factor| match guid(&factor.kind).as_str() {
                                "624120bc-11d2-0b9b-6000-6ab760fec3b0"
                                | "f8a779f5-11d2-098f-c000-5a9a2378d04f"
                                | "f8a779f6-11d2-098f-c000-5a9a2378d04f" => Some("cm"),
                                "5c30cdf0-11d2-0d3f-6000-6ab760fec3b0"
                                | "5c30cdf6-11d2-0d3f-6000-6ab760fec3b0" => Some("rad"),
                                "5f9d0022-11d2-098e-c000-5a9a2378d04f" => Some("dimensionless"),
                                _ => None,
                            })
                    }
                    _ => None,
                };
                save!(
                    units,
                    Unit {
                        numerator_refs,
                        denominator_refs,
                        storage_unit
                    }
                );
            }
            LABEL => {
                r.skip(head_a - 8)?;
                let owner_ref = r.u32()?;
                r.skip(8)?;
                let position = r.u32()?;
                let children = refs(&mut r, 2, work)?;
                let owner = seg.get(owner_ref);
                let child_nodes = children
                    .iter()
                    .map(|n| seg.get(*n).map(|t| t.ordinal + 1))
                    .collect();
                let value = Label {
                    owner_ref,
                    owner_node: owner.map(|t| t.ordinal + 1),
                    owner_type: owner.map(|t| guid(&t.kind)),
                    position,
                    children,
                    child_nodes,
                    name: r.utf16()?,
                    class_id: guid(&r.id()?),
                };
                self.history_tree.entries.push(Node {
                    node,
                    type_id,
                    source,
                    value,
                });
            }
            SKETCH => {
                r.skip(head_a + 8)?;
                save!(
                    sketches,
                    Sketch {
                        entity_refs: refs(&mut r, 8, work)?,
                        transform_ref: r.u32()?,
                        trailing_ref: r.u32()?
                    }
                );
            }
            FEATURE => {
                r.skip(head_a + 8)?;
                save!(
                    features,
                    Feature {
                        property_refs: refs(&mut r, 2, work)?,
                        extrusion: None
                    }
                );
            }
            "ce52df35-11d0-d2d0-0008-ccbc0663dc09"
            | "ce52df3a-11d0-d2d0-0008-ccbc0663dc09"
            | "ce52df3b-11d0-d2d0-0008-ccbc0663dc09" => {
                r.skip(head_b(seg.major))?;
                let flags = r.u32()?;
                let sketch_ref = r.u32()?;
                let geometry = match type_id.as_str() {
                    "ce52df35-11d0-d2d0-0008-ccbc0663dc09" => SketchGeometry::Point {
                        xy_cm: [finite(&mut r)?, finite(&mut r)?],
                    },
                    "ce52df3a-11d0-d2d0-0008-ccbc0663dc09" => SketchGeometry::Line {
                        point_refs: refs(&mut r, 2, work)?,
                    },
                    _ => {
                        let point_refs = refs(&mut r, 2, work)?;
                        let tail = data
                            .get(r.pos..)
                            .and_then(|b| b.last_chunk::<13>())
                            .ok_or_else(|| Error("truncated circle tail".into()))?;
                        let mut t = Reader::new(tail);
                        let center_ref = t.u32()?;
                        let radius_cm = finite(&mut t)?;
                        let closed = match t.u8()? {
                            0 => false,
                            1 => true,
                            _ => return Err(Error("invalid circle closure".into())),
                        };
                        SketchGeometry::Circle {
                            point_refs,
                            center_ref,
                            radius_cm,
                            closed,
                        }
                    }
                };
                save!(
                    sketch_entities,
                    SketchEntity {
                        sketch_ref,
                        flags,
                        geometry
                    }
                );
            }
            "f8a77a04-11d2-098f-c000-5a9a2378d04f" => {
                r.skip(6)?;
                save!(
                    formulas,
                    Formula::Literal {
                        header_ref: r.u32()?,
                        value: finite(&mut r)?
                    }
                );
            }
            "f8a77a05-11d2-098f-c000-5a9a2378d04f" => {
                r.skip(6)?;
                save!(
                    formulas,
                    Formula::Parameter {
                        header_ref: r.u32()?,
                        operand_ref: r.u32()?
                    }
                );
            }
            "90874d18-11d0-d1f8-0008-cabc0663dc09" => {
                r.skip(head_b(seg.major))?;
                let set = r.u16()?;
                let zero = r.u16()?;
                let mut matrix = [[0.; 4]; 4];
                for (i, v) in matrix.iter_mut().flatten().enumerate() {
                    let bit = 1 << i;
                    *v = match (set & bit != 0, zero & bit != 0) {
                        (false, false) => finite(&mut r)?,
                        (true, false) => 1.,
                        (false, true) => 0.,
                        (true, true) => -1.,
                    };
                }
                save!(transforms_cm, Transform { matrix });
            }
            _ => {
                if let Some(value) = sketch::relation(&type_id, seg.major, &mut r, work)? {
                    save!(sketch_constraints, value);
                }
            }
        }
        Ok(())
    }
}

pub fn inspect(data: &[u8], source_id: &str, limits: &Limits) -> Result<PartHistory> {
    let doc = crate::inspect(data, source_id, limits)?;
    if doc.summary.kind != "part" || doc.summary.document.identification.status == "conflicting" {
        return Err(Error("identified IPT required".into()));
    }
    let mut file = cfb::CompoundFile::open(Cursor::new(data)).map_err(|e| Error(e.to_string()))?;
    let mut work = limits.max_records;
    let mut out = PartHistory {
        source_sha256: crate::assembly::digest(data),
        ..Default::default()
    };
    let segment = SavedSegment::load(
        &mut file,
        &doc.summary,
        "PmDcSegmentType",
        &[20, 21, 23, 25, 28, 30, 31],
        limits,
        &mut { limits.max_total_inflated_bytes },
        &mut work,
    );
    match segment {
        Ok(s) => {
            out.segment_major = Some(s.major);
            for rec in &s.records {
                let source = s.span(source_id, rec);
                if let Err(e) = out.observe(&s, rec, source.clone(), &mut work) {
                    out.diagnostics.push(Diagnostic::new(
                        "history.record_unavailable",
                        "warning",
                        e.to_string(),
                        Some(source),
                    ));
                }
            }
            let mut labels = HashMap::new();
            for label in &out.history_tree.entries {
                if let Some(owner) = label.value.owner_node {
                    labels
                        .entry(owner)
                        .and_modify(|e| *e = None)
                        .or_insert(Some(&label.value));
                }
            }
            for feature in &mut out.features {
                if let Some(Some(label)) = labels.get(&feature.node) {
                    if label.class_id == "0ca91131-11d0-838b-0008-19b00524dc09" {
                        feature.value.extrusion =
                            Some(extrusion::details(&s, &feature.value.property_refs, label));
                    }
                }
            }
            out.status = if out.diagnostics.is_empty() {
                "decoded_subset"
            } else {
                "partial"
            };
        }
        Err(e) => {
            out.status = "unavailable";
            out.diagnostics.push(Diagnostic::new(
                "history.segment_unavailable",
                "warning",
                e.to_string(),
                None,
            ));
        }
    }
    Ok(out)
}
