use super::*;

#[derive(Debug, Serialize)]
pub struct Extrusion {
    pub sketch_nodes: Vec<usize>,
    pub operation: Option<&'static str>,
    pub operation_code: Option<u16>,
    pub extent_code: Option<u16>,
    pub distance_parameter_node: Option<usize>,
    pub reversed: Option<bool>,
    pub symmetric: Option<bool>,
}

pub(super) fn details(seg: &SavedSegment, props: &[u32], label: &Label) -> Extrusion {
    let target = |i: usize, ty: &str| {
        props
            .get(i)
            .and_then(|n| seg.get(*n))
            .filter(|r| guid(&r.kind) == ty)
    };
    let enumeration = |i, ty| {
        let r = target(i, ty)?;
        let mut bytes = Reader::new(seg.data(r));
        bytes.skip(head_b(seg.major) + 2).ok()?;
        bytes.u16().ok()
    };
    let flag = |i| match seg
        .data(target(i, "90874d28-11d0-d1f8-0008-cabc0663dc09")?)
        .last()?
    {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    };
    let operation_code = enumeration(0, "729abe28-11d1-0944-0008-4eba32a3dc09");
    Extrusion {
        sketch_nodes: label
            .children
            .iter()
            .filter_map(|n| seg.get(*n))
            .filter(|r| guid(&r.kind) == SKETCH)
            .map(|r| r.ordinal + 1)
            .collect(),
        operation_code,
        operation: match operation_code {
            Some(1) => Some("new"),
            Some(2) => Some("cut"),
            Some(3) => Some("join"),
            Some(4) => Some("intersect"),
            _ => None,
        },
        extent_code: enumeration(6, "92637d29-11d1-b93c-0008-31bd0663dc09"),
        distance_parameter_node: target(4, PARAMETER).map(|r| r.ordinal + 1),
        reversed: flag(3),
        symmetric: flag(7),
    }
}
