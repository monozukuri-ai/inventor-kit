//! Saved constraints in the qualified schema-12 design segments.
use crate::{
    document::{Diagnostic, SourceSpan},
    history::{parameter, Parameter, PARAMETER},
    property::guid,
    read::Reader,
    rse::Record,
    saved_segment::{finite, head_b, refs, SavedSegment},
    Error, Result,
};
use serde::Serialize;

const CONSTRAINT: &str = "4e86f047-11d1-6cc3-0008-5cbb0feddc09";
const GROUP: &str = "572dbc7c-11d1-6cbe-0008-5cbb0feddc09";
const SIDE: &str = "b91fce52-4f51-9150-de31-edb420f04d7f";
const CONTEXT: &str = "375eaee5-11d1-f4e6-6000-e5b1f1bc87b0";
const HOLDER: &str = "258ec6e1-4f3d-3053-cc06-27af509ee444";

#[derive(Debug, Clone, Serialize)]
pub struct Constraint {
    pub node: usize,
    pub kind: &'static str,
    pub kind_code: u8,
    pub flags: u32,
    pub number: u32,
    pub state: u8,
    pub state_bits: u32,
    pub sides: Vec<ConstraintSide>,
    pub parameters: Vec<ConstraintParameter>,
    pub source: SourceSpan,
}
#[derive(Debug, Clone, Serialize)]
pub struct ConstraintParameter {
    pub holder_ref: u32,
    pub role: u16,
    pub parameter_ref: u32,
    pub parameter: Parameter,
    pub source: SourceSpan,
}
#[derive(Debug, Clone, Serialize)]
pub struct ConstraintSide {
    pub side_ref: u32,
    pub geometry_ref: u32,
    pub geometry_type: String,
    pub geometry: Option<Geometry>,
    pub occurrence_path: Option<Vec<u32>>,
    pub source: SourceSpan,
    pub geometry_source: SourceSpan,
}
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Geometry {
    Point {
        point_cm: [f64; 3],
    },
    Plane {
        origin_cm: [f64; 3],
        u: [f64; 3],
        v: [f64; 3],
    },
    Circle {
        center_cm: [f64; 3],
        normal: [f64; 3],
        major: [f64; 3],
        radius_cm: f64,
    },
    Line {
        point_cm: [f64; 3],
        direction: [f64; 3],
    },
    Direction {
        direction: [f64; 3],
    },
}
fn typed<'a>(s: &'a SavedSegment, raw: u32, id: &str) -> Result<&'a Record> {
    s.get(raw)
        .filter(|r| guid(&r.kind) == id)
        .ok_or_else(|| Error(format!("unresolved {id} reference {raw:#x}")))
}
fn side(s: &SavedSegment, id: &str, side_ref: u32, work: &mut usize) -> Result<ConstraintSide> {
    let sr = typed(s, side_ref, SIDE)?;
    let mut r = Reader::new(s.data(sr));
    r.skip(10)?;
    let geometry_ref = r.u32()?;
    let gr = s
        .get(geometry_ref)
        .ok_or_else(|| Error("missing constraint target".into()))?;
    let data = s.data(gr);
    let geometry_type = guid(&gr.kind);
    let tail = |n| {
        data.len()
            .checked_sub(n)
            .map(|i| Reader::new(&data[i..]))
            .ok_or_else(|| Error("truncated constraint geometry".into()))
    };
    fn v(r: &mut Reader<'_>) -> Result<[f64; 3]> {
        Ok([finite(r)?, finite(r)?, finite(r)?])
    }
    let geometry = match geometry_type.as_str() {
        "ce52df3e-11d0-d2d0-0008-ccbc0663dc09" => {
            let mut r = Reader::new(data);
            r.skip(head_b(s.major) + 12 + usize::from(s.major >= 22) * 4)?;
            Some(Geometry::Point {
                point_cm: v(&mut r)?,
            })
        }
        "ce52df42-11d0-d2d0-0008-ccbc0663dc09" => {
            let mut r = tail(72)?;
            Some(Geometry::Plane {
                origin_cm: v(&mut r)?,
                u: v(&mut r)?,
                v: v(&mut r)?,
            })
        }
        "9e43716a-11d2-0fa5-6000-84b7b035c3b0" => {
            let mut r = tail(100)?;
            Some(Geometry::Circle {
                center_cm: v(&mut r)?,
                normal: v(&mut r)?,
                major: v(&mut r)?,
                radius_cm: finite(&mut r)?,
            })
        }
        "8ef06c89-11d1-043c-6000-7cb801f31bb0" => {
            let mut r = tail(49)?;
            Some(Geometry::Line {
                point_cm: v(&mut r)?,
                direction: v(&mut r)?,
            })
        }
        "ce52df40-11d0-d2d0-0008-ccbc0663dc09" => {
            let mut r = tail(24)?;
            Some(Geometry::Direction {
                direction: v(&mut r)?,
            })
        }
        _ => None,
    };
    let occurrence_path = (|| -> Result<Option<Vec<u32>>> {
        let mut r = Reader::new(data);
        r.skip(head_b(s.major) + 4)?;
        let raw = r.u32()?;
        if raw & 0x7fff_ffff == 0 {
            return Ok(None);
        }
        let ctx = typed(s, raw, CONTEXT)?;
        let mut c = Reader::new(s.data(ctx));
        c.skip(20)?;
        c.utf16()?;
        let text = c.utf16()?;
        if text.is_empty() {
            return Ok(Some(vec![]));
        }
        let mut out = vec![];
        for n in text.split(':') {
            crate::rse::charge(work, 1)?;
            out.push(
                n.parse()
                    .map_err(|_| Error("invalid occurrence path".into()))?,
            );
        }
        Ok(Some(out))
    })()?;
    Ok(ConstraintSide {
        side_ref,
        geometry_ref,
        geometry_type,
        geometry,
        occurrence_path,
        source: s.span(id, sr),
        geometry_source: s.span(id, gr),
    })
}
fn decode(s: &SavedSegment, id: &str, rec: &Record, work: &mut usize) -> Result<Constraint> {
    let mut r = Reader::new(s.data(rec));
    r.skip(10)?;
    let flags = r.u32()?;
    r.skip(12)?;
    typed(s, r.u32()?, GROUP)?;
    let kind_code = r.u8()?;
    let kind = match kind_code {
        1 => "mate",
        2 => "flush",
        5 => "insert",
        _ => "unknown",
    };
    let side_refs = refs(&mut r, 2, work)?;
    let holders = refs(&mut r, 2, work)?;
    let state = r.u8()?;
    let number = r.u32()?;
    let state_bits = r.u32()?;
    let sides = side_refs
        .into_iter()
        .map(|v| side(s, id, v, work))
        .collect::<Result<_>>()?;
    let mut parameters = Vec::new();
    for holder_ref in holders {
        let mut h = Reader::new(s.data(typed(s, holder_ref, HOLDER)?));
        h.skip(6)?;
        let role = h.u16()?;
        let parameter_ref = h.u32()?;
        let p = typed(s, parameter_ref, PARAMETER)?;
        parameters.push(ConstraintParameter {
            holder_ref,
            role,
            parameter_ref,
            parameter: parameter(&mut Reader::new(s.data(p)), s.major)?,
            source: s.span(id, p),
        });
    }
    Ok(Constraint {
        node: rec.ordinal + 1,
        kind,
        kind_code,
        flags,
        state,
        number,
        state_bits,
        sides,
        parameters,
        source: s.span(id, rec),
    })
}
pub(super) fn observe(
    s: &SavedSegment,
    id: &str,
    work: &mut usize,
    out: &mut Vec<Constraint>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for rec in &s.records {
        if guid(&rec.kind) != CONSTRAINT {
            continue;
        }
        match decode(s, id, rec, work) {
            Ok(c) => out.push(c),
            Err(e) => diagnostics.push(Diagnostic::new(
                "assembly.constraint_unavailable",
                "warning",
                e.to_string(),
                Some(s.span(id, rec)),
            )),
        }
    }
}
