//! Bounded revision identities and observed major23/31 object-ID intervals.
//! Revision membership establishes stored identity, never current drawing state.
//! Old-container drawings store table versions 1 and 2, or no table at all
//! (their object-ID intervals then carry the revision identities themselves).
use super::*;
use crate::{property::guid, read::Reader, rse, Error, Result};
use std::{borrow::Cow, collections::BTreeSet};

#[derive(Debug, Serialize)]
pub struct RevisionTable {
    pub source: SourceSpan,
    pub entries: Vec<Revision>,
}
/// `flags` and `kind` are the version 3 fields. Entries of table versions 1
/// and 2 follow the identity with 4 and 20 unresolved bytes, which stay in
/// `source`; both fields are zero there.
#[derive(Debug, Serialize)]
pub struct Revision {
    pub id: String,
    pub flags: u32,
    pub kind: u16,
    pub source: SourceSpan,
}

pub(super) fn decode(bytes: &[u8], source: SourceSpan, work: &mut usize) -> Result<RevisionTable> {
    let mut r = Reader::new(bytes);
    // Versions 1 and 2 (old-container drawings of RSeDb schemas 21 and 26)
    // store fixed-width entries: the identity and an unresolved payload.
    let payload = match r.u32()? {
        1 => Some(4),
        2 => Some(20),
        3 => None,
        _ => return Err(Error("unsupported drawing revision table version".into())),
    };
    let count = r.count(1_000_000)?;
    rse::charge(work, count)?;
    let mut entries = Vec::new();
    let mut ids = BTreeSet::new();
    for _ in 0..count {
        let start = r.pos;
        let id = guid(&r.id()?);
        if !ids.insert(id.clone()) {
            return Err(Error("duplicate drawing revision identity".into()));
        }
        let (mut flags, mut kind) = (0, 0);
        if let Some(payload) = payload {
            r.skip(payload)?;
        } else {
            flags = r.u32()?;
            kind = r.u16()?;
            if kind == u16::MAX {
                match r.u8()? {
                    0 => r.skip(16)?,
                    1 => r.skip(8)?,
                    _ => {
                        return Err(Error(
                            "unsupported drawing revision payload selector".into(),
                        ))
                    }
                }
            }
        }
        let mut span = source.clone();
        span.start_offset += start;
        span.end_offset = source.start_offset + r.pos;
        entries.push(Revision {
            id,
            flags,
            kind,
            source: span,
        });
    }
    r.finish()?;
    Ok(RevisionTable { source, entries })
}

/// Section 2 holds nondecreasing revision indices and 48-bit upper
/// bounds. The first bound >= an object key identifies its namespace revision;
/// the last entry identifies the stored segment revision. Native resaves and
/// all 484 references in the ten regression drawings exercise this relation.
///
/// The row follows the Meta stream version of the target's profile. Versions
/// 5 to 8 store 10 bytes: the index and the bound. Version 4 appends ten
/// unresolved bytes. Version 3 (old-container drawings without a revision
/// table) leads with the revision identity itself instead of an index, then
/// the bound and ten unresolved bytes; its rows are ordered by their bounds
/// and compared by position. Production drawings of those versions follow
/// the same relation.
pub(super) fn binding(
    doc: &DrawingInventory,
    target: &SegmentInventory,
    object: &[u8],
    namespace: &[u8],
    segment: &[u8],
    work: &mut usize,
) -> Result<Vec<SourceSpan>> {
    if object.len() != 8 || namespace.len() != 20 || segment.len() != 32 {
        return Err(Error("invalid revision reference widths".into()));
    }
    let (width, inline) = match super::profile::get(target.registry.major).map(|p| p.meta_version())
    {
        Some(3) => (32, true),
        Some(4) => (20, false),
        Some(_) => (10, false),
        None => return Err(Error("unsupported revision range profile".into())),
    };
    let revisions = match (&doc.revisions, inline) {
        (Some(table), false) => Some(table),
        (None, true) => None,
        (None, false) => return Err(Error("missing drawing revision table".into())),
        (Some(_), true) => {
            return Err(Error("revision table beside inline revision ranges".into()))
        }
    };
    let meta = target
        .meta
        .as_ref()
        .ok_or_else(|| Error("missing target revision ranges".into()))?;
    let mut tables = meta.reference_tables.iter().filter(|t| t.section == 2);
    let table = tables
        .next()
        .ok_or_else(|| Error("missing object revision ranges".into()))?;
    if tables.next().is_some()
        || table.count == 0
        || table.count.checked_mul(width) != Some(table.bytes.len())
        || table
            .source
            .end_offset
            .checked_sub(table.source.start_offset)
            != Some(table.bytes.len())
    {
        return Err(Error("invalid object revision ranges".into()));
    }
    rse::charge(work, table.count)?;
    let key = ((scene::long(&object[2..6]) as u64) << 16) | scene::short(&object[6..]) as u64;
    // A row's revision: its index in the document table, or its own position
    // when the row carries the identity.
    let mut previous = None;
    let mut identity = None;
    let mut last = None;
    let mut requested_context = None;
    let requested_id = guid(&segment[16..32]);
    let id_of = |revision: usize, entry: &[u8]| match revisions {
        Some(table) => Cow::Borrowed(table.entries[revision].id.as_str()),
        None => Cow::Owned(guid(&entry[..16])),
    };
    for (i, entry) in table.bytes.chunks_exact(width).enumerate() {
        let (revision, bound) = if inline {
            (i, &entry[16..22])
        } else {
            (scene::long(entry) as usize, &entry[4..10])
        };
        let mut raw = [0u8; 8];
        raw[..6].copy_from_slice(bound);
        let upper = u64::from_le_bytes(raw);
        if revisions.is_some_and(|table| revision >= table.entries.len())
            || previous.is_some_and(|(r, bound)| revision < r || upper < bound)
        {
            return Err(Error("unordered or dangling object revision range".into()));
        }
        if identity.is_none() && key <= upper {
            identity = Some((revision, i));
        }
        if id_of(revision, entry) == requested_id {
            requested_context = Some((revision, i));
        }
        previous = Some((revision, upper));
        last = Some((revision, i));
    }
    let (identity, slot) =
        identity.ok_or_else(|| Error("object key outside revision ranges".into()))?;
    let (latest, latest_slot) = last.unwrap();
    // A segment that was not rewritten by the last save keeps naming the
    // target context it was saved with (seen on every observed profile but
    // major28). Admit that historical context only if the target's own
    // ordered ranges contain it after this object's creation; the latest
    // context is the ordinary case of the same rule.
    // This binds the stored object key; it does not reconstruct that old state.
    let (current, last_slot) = requested_context
        .filter(|(r, _)| *r >= identity)
        .ok_or_else(|| Error("missing or pre-creation target context".into()))?;
    let row = |slot: usize| &table.bytes[slot * width..(slot + 1) * width];
    if id_of(identity, row(slot)) != guid(&namespace[..16]) {
        return Err(Error("display revision/object identity mismatch".into()));
    }
    let span = |slot| {
        let mut s = table.source.clone();
        s.start_offset += slot * width;
        s.end_offset = s.start_offset + width;
        s
    };
    // A row that carries its identity is its own evidence.
    let mut evidence = vec![span(slot)];
    evidence.extend(revisions.map(|table| table.entries[identity].source.clone()));
    evidence.push(span(last_slot));
    evidence.extend(revisions.map(|table| table.entries[current].source.clone()));
    if last_slot != latest_slot {
        evidence.push(span(latest_slot));
        evidence.extend(revisions.map(|table| table.entries[latest].source.clone()));
    }
    Ok(evidence)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn revision_wire_is_bounded_unique_and_exact() {
        let mut bytes = [3u32.to_le_bytes(), 3u32.to_le_bytes()].concat();
        for (id, kind, selector) in [
            (1u8, 0u16, None),
            (2, 65535, Some(0u8)),
            (3, 65535, Some(1)),
        ] {
            bytes.extend([id; 16]);
            bytes.extend(7u32.to_le_bytes());
            bytes.extend(kind.to_le_bytes());
            if let Some(selector) = selector {
                bytes.push(selector);
                bytes.extend(vec![0; if selector == 0 { 16 } else { 8 }]);
            }
        }
        let parse = |b: &[u8], work: &mut usize| {
            decode(b, SourceSpan::stream("test", "/R", 10, 10 + b.len()), work)
        };
        let table = parse(&bytes, &mut 10).unwrap();
        assert_eq!(table.entries.len(), 3);
        assert_eq!(table.entries[0].source.start_offset, 18);
        assert_eq!(table.entries[2].source.end_offset, 10 + bytes.len());
        assert_eq!(table.entries[1].flags, 7);
        for n in 0..bytes.len() {
            assert!(parse(&bytes[..n], &mut 10).is_err());
        }
        assert!(parse(&bytes, &mut 2).is_err());
        for mutation in 0..4 {
            let mut b = bytes.clone();
            match mutation {
                0 => b.push(0),
                1 => b[0] = 4,
                2 => b[30..46].fill(1), // Duplicate full revision GUID.
                3 => b[52] = 2,         // Unknown variable-payload selector.
                _ => unreachable!(),
            }
            assert!(parse(&b, &mut 10).is_err(), "mutation {mutation}");
        }
    }

    #[test]
    fn older_revision_tables_store_fixed_width_entries() {
        // Versions 1 and 2: the identity, then 4 or 20 unresolved bytes.
        for (version, payload) in [(1u32, 4usize), (2, 20)] {
            let mut bytes = [version.to_le_bytes(), 3u32.to_le_bytes()].concat();
            for id in [1u8, 2, 3] {
                bytes.extend([id; 16]);
                bytes.extend(vec![0xff; payload]);
            }
            let parse = |b: &[u8], work: &mut usize| {
                decode(b, SourceSpan::stream("test", "/R", 10, 10 + b.len()), work)
            };
            let table = parse(&bytes, &mut 10).unwrap();
            assert_eq!(table.entries.len(), 3);
            assert_eq!(table.entries[1].id, guid(&[2; 16]));
            // The unresolved payload stays in the entry's span.
            assert_eq!((table.entries[1].flags, table.entries[1].kind), (0, 0));
            let entry = 16 + payload;
            assert_eq!(table.entries[1].source.start_offset, 18 + entry);
            assert_eq!(table.entries[1].source.end_offset, 18 + 2 * entry);
            assert_eq!(table.entries[2].source.end_offset, 10 + bytes.len());
            for n in 0..bytes.len() {
                assert!(parse(&bytes[..n], &mut 10).is_err());
            }
            assert!(parse(&bytes, &mut 2).is_err());
            let mut longer = bytes.clone();
            longer.push(0);
            assert!(parse(&longer, &mut 10).is_err());
            let mut repeated = bytes.clone();
            repeated[8 + entry..8 + entry + 16].fill(1);
            assert!(parse(&repeated, &mut 10).is_err());
            // The entry width follows the version word.
            let mut other = bytes.clone();
            other[0] = 3 - version as u8;
            assert!(parse(&other, &mut 10).is_err());
            for unknown in [0u8, 4] {
                let mut other = bytes.clone();
                other[0] = unknown;
                assert!(parse(&other, &mut 10).is_err());
            }
        }
    }
}
