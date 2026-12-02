//! Select a saved Meta8 segment by its registered type, identity and paired streams.
use crate::{
    document::SourceSpan, property::guid, read::Reader, rse, stream, Error, Limits, Result, Summary,
};
use std::io::Cursor;

pub(crate) struct SavedSegment {
    pub major: u8,
    pub path: String,
    pub body: Vec<u8>,
    pub records: Vec<rse::Record>,
}

impl SavedSegment {
    pub fn load(
        file: &mut cfb::CompoundFile<Cursor<&[u8]>>,
        summary: &Summary,
        kind: &str,
        majors: &[u8],
        limits: &Limits,
        expanded: &mut usize,
        work: &mut usize,
    ) -> Result<Self> {
        let doc = &summary.document;
        if doc.databases.len() != 1
            || doc.databases[0].schema != Some(31)
            || doc.databases[0].status != "decoded"
            || doc.stages.registry != "decoded"
        {
            return Err(Error(
                "one decoded schema-31 database and registry required".into(),
            ));
        }
        let mut candidates = doc.segments.iter().filter(|s| s.kind == kind);
        let reg = candidates
            .next()
            .ok_or_else(|| Error(format!("missing {kind}")))?;
        if candidates.next().is_some()
            || doc.segments.iter().filter(|s| s.id == reg.id).count() != 1
            || !majors.contains(&reg.major)
        {
            return Err(Error(format!(
                "unsupported or ambiguous {kind}, segment major {}",
                reg.major
            )));
        }
        let mut owner = None;
        for s in &summary.streams {
            let Some(token) = s
                .path
                .strip_prefix("/RSeStorage/M")
                .filter(|t| !t.is_empty() && !t.contains('/'))
            else {
                continue;
            };
            let bytes = stream(file, &s.path, limits.max_stream_bytes)?;
            let (id, name) = rse::meta_identity(&bytes)?;
            if guid(&id) != reg.id {
                continue;
            }
            if name != reg.name || owner.is_some() {
                return Err(Error(format!("ambiguous {kind} Meta owner")));
            }
            owner = Some((token, bytes));
        }
        let (token, bytes) = owner.ok_or_else(|| Error(format!("missing {kind} Meta owner")))?;
        if rse::meta_stream_version(&bytes)? != 8 {
            return Err(Error("expected Meta8 segment".into()));
        }
        let layout = rse::MetaLayout {
            tagged_section9: true,
            part31_meta6: reg.major >= 30,
            ..rse::MetaLayout::STANDARD
        };
        let meta = rse::meta_layout_budgeted(&bytes, limits, expanded, work, layout)?;
        let path = format!("/RSeStorage/B{token}");
        let bytes = stream(file, &path, limits.max_stream_bytes)?;
        if bytes.get(..17)
            != Some(&[
                0x9e, 0xc2, 0x2b, 0xa4, 0xd4, 0x11, 0xe8, 0x01, 0x60, 0x00, 0x2d, 0xb3, 0xee, 0x29,
                0xfb, 0xb0, 4,
            ])
            || bytes.get(17) != Some(&meta.body_form)
        {
            return Err(Error("saved segment envelope mismatch".into()));
        }
        let (body, codec) =
            rse::inflate_budgeted(&bytes[18..], limits.max_inflated_bytes, expanded)?;
        if codec != meta.codec || !matches!((meta.body_form, codec), (1, "zlib") | (2, "zstd")) {
            return Err(Error("saved segment codec mismatch".into()));
        }
        let records = rse::record_table(&body, &meta, reg.major, work, false)?.records;
        Ok(Self {
            major: reg.major,
            path,
            body,
            records,
        })
    }

    pub fn get(&self, raw: u32) -> Option<&rse::Record> {
        let slot = (raw & 0x7fff_ffff).checked_sub(1)? as usize;
        self.records
            .binary_search_by_key(&slot, |r| r.ordinal)
            .ok()
            .map(|i| &self.records[i])
    }
    pub fn data(&self, r: &rse::Record) -> &[u8] {
        &self.body[r.start..r.end]
    }
    pub fn span(&self, id: &str, r: &rse::Record) -> SourceSpan {
        let mut s = SourceSpan::stream(id, &self.path, r.start, r.end);
        s.byte_domain = "inflated_stream";
        s
    }
}

pub(crate) fn refs(r: &mut Reader<'_>, kind: u16, work: &mut usize) -> Result<Vec<u32>> {
    if r.u16()? != kind {
        return Err(Error("unexpected reference list kind".into()));
    }
    r.u16()?;
    let n = r.count(*work)?;
    rse::charge(work, n)?;
    if n > 0 {
        r.skip(if kind == 2 { 8 } else { 4 })?;
    }
    let bytes = r.take(n * 4)?;
    Ok(bytes
        .chunks_exact(4)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
        .collect())
}

pub(crate) fn head_b(major: u8) -> usize {
    22 + if major >= 28 { 4 } else { 0 }
        + if major >= 25 {
            8
        } else if major >= 23 {
            4
        } else {
            0
        }
}

pub(crate) fn finite(r: &mut Reader<'_>) -> Result<f64> {
    let n = f64::from_bits(r.u64()?);
    if !n.is_finite() {
        return Err(Error("non-finite saved number".into()));
    }
    Ok(n)
}
