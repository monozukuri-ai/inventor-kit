use super::*;

#[derive(Debug, Serialize)]
pub struct Relation {
    pub kind: &'static str,
    pub parameter_word: u32,
    pub parameter_ref: Option<u32>,
    pub entity_refs: Vec<u32>,
}

pub(super) fn relation(
    id: &str,
    major: u8,
    r: &mut Reader<'_>,
    work: &mut usize,
) -> Result<Option<Relation>> {
    let (kind, count) = match id {
        "90874d94-11d0-d1f8-0008-cabc0663dc09" => ("coincident", 2),
        "90874d95-11d0-d1f8-0008-cabc0663dc09" => ("parallel", 2),
        "90874d96-11d0-d1f8-0008-cabc0663dc09" => ("perpendicular", 2),
        "90874d97-11d0-d1f8-0008-cabc0663dc09" => ("tangent", 2),
        "90874d98-11d0-d1f8-0008-cabc0663dc09" => ("horizontal", 1),
        "90874d99-11d0-d1f8-0008-cabc0663dc09" => ("vertical", 1),
        "21e870bf-11d0-d2d0-0008-ccbc0663dc09" => ("midpoint", 2),
        "11058558-11d2-95e3-6000-0cb38932edb0" => ("distance", 2),
        "74df96e0-11d1-e069-8000-66b1e13554c7" => ("diameter", 1),
        _ => return Ok(None),
    };
    r.skip(30 + usize::from(major >= 28) * 4)?;
    for size in [12, 8] {
        if r.u16()? != 6 {
            return Err(Error("unexpected constraint list".into()));
        }
        r.u16()?;
        let n = r.count(*work)?;
        rse::charge(work, n)?;
        if n > 0 {
            r.skip(8 + n * size)?;
        }
    }
    let parameter_word = r.u32()?;
    if kind == "distance" {
        r.skip(4)?;
    }
    if kind == "diameter" {
        let tail = r
            .bytes
            .len()
            .checked_sub(20)
            .filter(|at| *at >= r.pos)
            .ok_or_else(|| Error("truncated diameter".into()))?;
        r.pos = tail;
    }
    let entity_refs = (0..count).map(|_| r.u32()).collect::<Result<Vec<_>>>()?;
    Ok(Some(Relation {
        kind,
        parameter_word,
        parameter_ref: (parameter_word & 0x8000_0000 != 0).then_some(parameter_word),
        entity_refs,
    }))
}
