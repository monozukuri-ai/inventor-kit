//! Synthetic old-container drawings. RSeDb schemas 12, 16, 21 and 26 keep the
//! registry in the database stream and every stream of a saved state in the
//! `V<n>` storage of that database; their Meta streams are versions 3 to 5.
//! No production bytes.
use super::*;
use crate::Limits;
use std::io::{Cursor, Write};

type Cfb = cfb::CompoundFile<Cursor<Vec<u8>>>;
const DRAWING: &str = "bbf9fdf1-52dc-11d0-8c04-0800090be8ec";
const PART: &str = "4d29b490-49b2-11d0-93c3-7e0706000000";
const ASSEMBLY: &str = "e60f81e1-49b3-11d0-93c3-7e0706000000";
const SM_KIND: &str = "DlSheetSmSegmentType";
const DL_KIND: &str = "DlSheetDlSegmentType";
/// Type a79eacc7-11d1-c281-6000-a38ab46bceb0 (stored line).
const LINE: [u8; 16] = [
    0xc7, 0xac, 0x9e, 0xa7, 0xd1, 0x11, 0x81, 0xc2, 0x60, 0x00, 0xa3, 0x8a, 0xb4, 0x6b, 0xce, 0xb0,
];
const DATABASE: [u8; 16] = [0xdb; 16];
const SM: [u8; 16] = [2; 16];
const DL: [u8; 16] = [3; 16];
const EXTERNAL: [u8; 16] = [0xee; 16];
const OLD_REVISION: [u8; 16] = [4; 16];
const NEW_REVISION: [u8; 16] = [5; 16];

/// The generations observed on production drawings: RSeDb schema, segment
/// major, Meta stream version and revision table version.
#[derive(Clone, Copy, Debug)]
struct Generation {
    schema: u32,
    major: u8,
    meta: u16,
    revisions: Option<u32>,
}
const GENERATIONS: [Generation; 6] = [
    Generation {
        schema: 12,
        major: 5,
        meta: 3,
        revisions: None,
    },
    Generation {
        schema: 16,
        major: 6,
        meta: 3,
        revisions: None,
    },
    Generation {
        schema: 16,
        major: 7,
        meta: 3,
        revisions: None,
    },
    Generation {
        schema: 21,
        major: 8,
        meta: 4,
        revisions: Some(1),
    },
    Generation {
        schema: 26,
        major: 9,
        meta: 4,
        revisions: Some(2),
    },
    Generation {
        schema: 26,
        major: 10,
        meta: 5,
        revisions: Some(3),
    },
];

fn word(out: &mut Vec<u8>, n: u32) {
    out.extend(n.to_le_bytes());
}
fn text(out: &mut Vec<u8>, s: &str) {
    word(out, s.len() as u32);
    out.extend(s.as_bytes());
}
fn wide(out: &mut Vec<u8>, s: &str) {
    word(out, s.encode_utf16().count() as u32);
    for c in s.encode_utf16() {
        out.extend(c.to_le_bytes());
    }
}
fn zlib(data: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::ZlibEncoder::new(Vec::new(), Default::default());
    e.write_all(data).unwrap();
    e.finish().unwrap()
}
fn put(c: &mut Cfb, path: &str, data: &[u8]) {
    c.create_stream(path).unwrap().write_all(data).unwrap();
}

/// A stored line with object key (0, `object`): two class layers, each closed
/// by its length marker, then the endpoints. Returns the payload and its
/// block-table words (the record length, then the markers in pre-order).
fn line(object: u16) -> (Vec<u8>, Vec<u32>) {
    let mut payload = vec![];
    word(&mut payload, 0);
    payload.extend(object.to_le_bytes());
    word(&mut payload, 6);
    payload.extend([0; 20]);
    word(&mut payload, 30);
    for v in [0f64, 0., 0., 1., 1., 0.] {
        payload.extend(v.to_le_bytes());
    }
    let blocks = vec![0x8000_0000 | payload.len() as u32, 30, 6];
    (payload, blocks)
}

/// Reference tables of a Meta stream; `segments` is the entry count and the
/// payload of section 7.
#[derive(Default, Clone)]
struct Tables {
    ranges: Vec<u8>,
    segments: (u32, Vec<u8>),
    namespaces: Vec<u8>,
    objects: Vec<u8>,
}

fn meta_stream(version: u16, name: &str, id: [u8; 16], blocks: &[u32], tables: &Tables) -> Vec<u8> {
    let range = match version {
        3 => 32,
        4 => 20,
        _ => 10,
    };
    // Every section is [count][payload][4 + payload length]; the last word
    // also leads the next section when the body is read backwards.
    fn section(body: &mut Vec<u8>, count: u32, payload: &[u8]) {
        word(body, count);
        body.extend(payload);
        word(body, 4 + payload.len() as u32);
    }
    let mut body = vec![0; 14];
    let words: Vec<u8> = blocks.iter().flat_map(|b| b.to_le_bytes()).collect();
    section(&mut body, blocks.len() as u32, &words);
    section(
        &mut body,
        (tables.ranges.len() / range) as u32,
        &tables.ranges,
    );
    section(&mut body, 0, &[]);
    section(&mut body, 1, &[LINE.as_slice(), &[0; 12]].concat());
    section(&mut body, 0xff00ff00, &[]);
    section(&mut body, 0, &[]);
    section(&mut body, tables.segments.0, &tables.segments.1);
    section(
        &mut body,
        (tables.namespaces.len() / 20) as u32,
        &tables.namespaces,
    );
    section(&mut body, 0, &[]);
    section(
        &mut body,
        (tables.objects.len() / 8) as u32,
        &tables.objects,
    );
    word(&mut body, 18);
    body.extend([0; 72 + 16]);
    let mut out = vec![];
    text(&mut out, &format!("RSe Meta Stream Version {version}"));
    out.extend(version.to_le_bytes());
    out.extend([0; 16]);
    wide(&mut out, name);
    out.extend(id);
    out.extend([0; 12]);
    if version <= 6 {
        word(&mut out, 7);
        text(&mut out, "");
        word(&mut out, 0x4000_0000);
    } else {
        text(&mut out, "");
    }
    text(&mut out, "01/01/2000 00:00:00");
    out.push(1);
    out.extend(zlib(&body));
    out
}

fn bulk(envelope: u8, records: &[&[u8]]) -> Vec<u8> {
    let mut body = vec![];
    for r in records {
        word(&mut body, 0x100);
        body.extend(*r);
        word(&mut body, r.len() as u32);
    }
    word(&mut body, u32::MAX);
    let mut out = profile::BULK_HEADER.to_vec();
    out[16] = envelope;
    out[17] = 1;
    out.extend(zlib(&body));
    out
}

/// A section 7 entry: segment, revision and database identifiers, then the
/// counted texts (and the word) of the schema.
fn segment_entry(schema: u32, segment: [u8; 16], revision: [u8; 16]) -> Vec<u8> {
    let mut out = [segment, revision, DATABASE].concat();
    if schema == 12 {
        for t in ["sheet.idw", "", "", "V7", "x"] {
            wide(&mut out, t);
        }
    } else {
        for t in ["sheet.idw", "", "", "7", "", "n"] {
            wide(&mut out, t);
        }
        word(&mut out, 1);
    }
    out
}
/// A section 2 row of the Meta version: the revision (its identity in
/// version 3, else its index), the 48-bit upper bound and the unresolved tail.
fn range(version: u16, index: u32, id: [u8; 16], upper: u64) -> Vec<u8> {
    let mut out = if version == 3 {
        id.to_vec()
    } else {
        index.to_le_bytes().to_vec()
    };
    out.extend(&upper.to_le_bytes()[..6]);
    if version <= 4 {
        out.extend([0; 10]);
    }
    out
}
fn revision_table(version: u32, ids: &[[u8; 16]]) -> Vec<u8> {
    let mut out = vec![];
    word(&mut out, version);
    word(&mut out, ids.len() as u32);
    for id in ids {
        out.extend(id);
        out.extend(vec![
            0;
            match version {
                1 => 4,
                2 => 20,
                _ => 6,
            }
        ]);
    }
    out
}

struct Entry<'a> {
    name: &'a str,
    kind: &'a str,
    id: [u8; 16],
    major: u8,
    references: usize,
    nodes: usize,
}
fn registry(schema: u32, entries: &[Entry<'_>]) -> Vec<u8> {
    let mut out = vec![];
    word(&mut out, entries.len() as u32);
    for e in entries {
        wide(&mut out, e.name);
        out.extend(e.id);
        out.extend(NEW_REVISION);
        word(&mut out, 0);
        word(&mut out, e.references as u32);
        out.extend([0; 24]);
        wide(&mut out, e.kind);
        out.extend(vec![0; if schema == 26 { 8 } else { 4 }]);
        out.extend([0, 0, e.major, 0x80, 0, 0, 0, 0]);
        if schema <= 16 {
            // Every reference leads with its own word; no node list.
            for _ in 0..e.references {
                word(&mut out, 0);
                out.extend([0; 16 + 9 + 16]);
                word(&mut out, 0);
            }
        } else {
            word(&mut out, 0);
            for _ in 0..e.references {
                out.extend([0; 16 + 9 + 16]);
                word(&mut out, 0);
                word(&mut out, e.nodes as u32 + 1);
            }
            for n in 0..e.nodes {
                word(&mut out, n as u32);
                out.extend([0; 2 + 12]);
            }
        }
    }
    if schema >= 21 {
        word(&mut out, 1);
        for count in [2, 1] {
            word(&mut out, count);
            for _ in 0..count {
                wide(&mut out, "SMxDisplayList");
            }
        }
    }
    out
}

/// A database stream: header, `references` other documents, `second` entries
/// of the second list, then the registry.
fn database(
    schema: u32,
    storage: &str,
    references: usize,
    second: usize,
    registry: &[u8],
) -> Vec<u8> {
    // Indices leave a gap: the next index exceeds the count.
    let indices: Vec<u32> = (0..references as u32).map(|n| n + 2).collect();
    database_with(
        schema,
        storage,
        &indices,
        references as u32 + 3,
        second,
        registry,
    )
}
fn database_with(
    schema: u32,
    storage: &str,
    indices: &[u32],
    next: u32,
    second: usize,
    registry: &[u8],
) -> Vec<u8> {
    let mut out = DATABASE.to_vec();
    word(&mut out, schema);
    if schema >= 21 {
        out.extend([0; 32]);
        wide(&mut out, "saved");
        out.extend([0; 48]);
        if schema == 26 {
            out.extend([0; 2]);
        }
    } else {
        out.extend([0; 64]);
    }
    word(&mut out, indices.len() as u32 + 1);
    word(&mut out, next);
    let number = storage.trim_start_matches('V');
    match schema {
        12 => {
            out.extend(DATABASE);
            wide(&mut out, "sheet.idw");
            wide(&mut out, storage);
            out.extend([0; 8]);
            wide(&mut out, "a");
            wide(&mut out, "b");
            out.push(2);
        }
        26 => {
            wide(&mut out, number);
            out.extend([0; 8]);
            wide(&mut out, "sheet.idw");
            out.extend([0; 8]);
        }
        _ => {
            wide(&mut out, number);
            out.extend([0; 16]);
        }
    }
    for (n, index) in indices.iter().enumerate() {
        word(&mut out, *index);
        out.extend([0xe0 + n as u8; 16]);
        if schema == 12 {
            out.extend([5, 0, 1, 0]);
            wide(&mut out, "part.ipt");
            wide(&mut out, "V3");
            out.extend([0; 8]);
            wide(&mut out, "a");
            wide(&mut out, "b");
            out.push(1);
        } else {
            wide(&mut out, "part.ipt");
            wide(&mut out, "3");
            out.extend([0; 12]);
            wide(&mut out, "");
            wide(&mut out, "part");
            out.extend([0; 12]);
        }
    }
    word(&mut out, second as u32);
    word(&mut out, second as u32);
    for n in 0..second {
        word(&mut out, n as u32);
        out.extend([0; 18]);
        wide(&mut out, "q");
        out.extend([0; 20]);
        wide(&mut out, "r");
        word(&mut out, 14);
    }
    out.extend(registry);
    out
}

/// The saved state of one storage: a sheet-space segment whose two references
/// address lines 7 and 3 of a display-list segment that stores `lines`, a
/// template and an embedded document.
fn add_storage(c: &mut Cfb, g: Generation, storage: &str, lines: &[u16], meta: u16) {
    let root = format!("/RSeStorage/{storage}");
    c.create_storage_all(format!("{root}/Templates")).unwrap();
    c.create_storage_all(format!("{root}/RSeEmbeddings/Embedding1"))
        .unwrap();
    let entries = [
        Entry {
            name: "DLSheet1SMSegment",
            kind: SM_KIND,
            id: SM,
            major: g.major,
            references: 2,
            nodes: 3,
        },
        Entry {
            name: "DLSheet1DLSegment",
            kind: DL_KIND,
            id: DL,
            major: g.major,
            references: 1,
            nodes: 0,
        },
    ];
    put(
        c,
        &format!("{root}/RSeDb"),
        &database(g.schema, storage, 2, 2, &registry(g.schema, &entries)),
    );
    let envelope = if g.major <= 8 { 3 } else { 4 };
    let (payload, blocks) = line(9);
    put(
        c,
        &format!("{root}/Msm"),
        &meta_stream(meta, "DLSheet1SMSegment", SM, &blocks, &sm_tables(g)),
    );
    put(c, &format!("{root}/Bsm"), &bulk(envelope, &[&payload]));
    let records: Vec<_> = lines.iter().map(|object| line(*object)).collect();
    let blocks: Vec<u32> = records.iter().flat_map(|(_, b)| b.clone()).collect();
    let payloads: Vec<&[u8]> = records.iter().map(|(p, _)| p.as_slice()).collect();
    let tables = Tables {
        ranges: [
            range(meta, 0, OLD_REVISION, 5),
            range(meta, 1, NEW_REVISION, 0xffff_ffff_ffff),
        ]
        .concat(),
        ..Default::default()
    };
    put(
        c,
        &format!("{root}/Mdl"),
        &meta_stream(meta, "DLSheet1DLSegment", DL, &blocks, &tables),
    );
    put(c, &format!("{root}/Bdl"), &bulk(envelope, &payloads));
    if let Some(version) = g.revisions {
        put(
            c,
            &format!("{root}/RSeDbRevisionInfo"),
            &revision_table(version, &[OLD_REVISION, NEW_REVISION]),
        );
    }
    put(c, &format!("{root}/Templates/Mtemplate"), b"not a document");
    put(c, &format!("{root}/Templates/Btemplate"), b"not a document");
    put(
        c,
        &format!("{root}/RSeEmbeddings/Embedding1/Membedded"),
        b"not a Meta stream",
    );
}
fn new_file(clsid: &str) -> Cfb {
    let mut c = Cfb::create(Cursor::new(vec![])).unwrap();
    c.set_storage_clsid("/", clsid.parse().unwrap()).unwrap();
    c
}
fn container(clsid: &str, g: Generation) -> Vec<u8> {
    let mut c = new_file(clsid);
    add_storage(&mut c, g, "V7", &[7, 3], g.meta);
    c.into_inner().into_inner()
}
fn mutate(data: &[u8], edit: impl FnOnce(&mut Cfb)) -> Vec<u8> {
    let mut c = Cfb::open(Cursor::new(data.to_vec())).unwrap();
    edit(&mut c);
    c.into_inner().into_inner()
}
fn get(c: &mut Cfb, path: &str) -> Vec<u8> {
    use std::io::Read;
    let mut b = vec![];
    c.open_stream(path).unwrap().read_to_end(&mut b).unwrap();
    b
}
fn read(data: &[u8]) -> DrawingInventory {
    inspect(data, "synthetic.idw", &Limits::default()).unwrap()
}
fn codes(diagnostics: &[Diagnostic]) -> Vec<&str> {
    diagnostics.iter().map(|d| d.code.as_str()).collect()
}
/// The record a reference of the sheet space reaches, or the reader's error.
fn resolve(d: &DrawingInventory, raw: u32) -> Result<(usize, bool), String> {
    let (target, object, _, verified) = super::scene::resolve_cached(
        d,
        &d.segments[0],
        raw,
        DL_KIND,
        &mut 1000,
        &mut Default::default(),
    )
    .map_err(|e| e.to_string())?;
    assert_eq!(target.registry.kind, DL_KIND);
    Ok((object.record_ordinal, verified))
}
/// A reference bound to record `ordinal` of its target. The typed layouts of
/// major5 are the least established: where its records stay undecoded, the
/// lookup stops at the object key, after the tables and revisions agreed.
fn reaches(g: Generation, d: &DrawingInventory, raw: u32, ordinal: usize) {
    match resolve(d, raw) {
        Ok(found) => assert_eq!(found, (ordinal, true), "{g:?} reference {raw}"),
        Err(e) => assert!(
            g.major == 5 && e == "display object key is not decoded",
            "{g:?} reference {raw}: {e}"
        ),
    }
}

#[test]
fn old_container_drawings_frame_the_segments_of_their_storage() {
    for g in GENERATIONS {
        let d = read(&container(DRAWING, g));
        assert_eq!(d.metadata.databases.len(), 1, "{g:?}");
        let db = &d.metadata.databases[0];
        assert_eq!(
            (db.stream.as_str(), db.schema, db.status),
            ("/RSeStorage/V7/RSeDb", Some(g.schema), "decoded"),
            "{g:?} {:?}",
            codes(&d.metadata.diagnostics)
        );
        // Schemas 21 and 26 store the text that ends the schema 29-31 header.
        assert_eq!(db.name.as_deref(), (g.schema >= 21).then_some("saved"));
        assert_eq!(d.metadata.stages.registry, "decoded");
        assert_eq!(d.metadata.geometry_profile.rse_db_schema, Some(g.schema));
        assert_eq!(d.status, "framed_subset", "{g:?} {:?}", d.diagnostics);
        assert!(d.diagnostics.is_empty());
        assert_eq!(d.segments.len(), 2);
        for (s, records) in d.segments.iter().zip([1, 2]) {
            assert_eq!(s.status, "framed", "{g:?} {:?}", s.diagnostics);
            assert!(s.diagnostics.is_empty(), "{g:?} {:?}", s.diagnostics);
            assert_eq!(s.registry.major, g.major);
            assert_eq!(s.registry.source.stream, "/RSeStorage/V7/RSeDb");
            assert_eq!(s.profile, Some(super::profile::name(g.major)));
            assert!(s.profile.unwrap().contains(&format!(
                "rse{}-meta{}-major{}-zlib-framing-candidate",
                g.schema, g.meta, g.major
            )));
            assert_eq!(s.records.len(), records);
            // Records are numbered densely: layer markers are not slots.
            assert_eq!(
                s.records.iter().map(|r| r.ordinal).collect::<Vec<_>>(),
                (0..records).collect::<Vec<_>>()
            );
            let block = &s.records[0].meta_block_source;
            assert_eq!(block.end_offset - block.start_offset, 12);
            // The stored line keeps its major11 layout in majors 6-10.
            if g.major > 5 {
                assert_eq!(s.observations.len(), records);
                assert_eq!(s.observations[0].proposed_role, "stored_line_candidate");
            }
            let meta = s.meta.as_ref().unwrap();
            assert!(meta.source.stream.starts_with("/RSeStorage/V7/M"));
            assert!(s
                .bulk
                .as_ref()
                .unwrap()
                .source
                .stream
                .starts_with("/RSeStorage/V7/B"));
        }
        assert_eq!(d.metadata.segments[0].name, "DLSheet1SMSegment");
        assert_eq!(d.metadata.segments[1].kind, DL_KIND);
        // Only the streams directly in the storage own segments.
        let scopes: Vec<_> = d.identities.iter().map(|i| (i.scope, i.status)).collect();
        assert_eq!(
            scopes
                .iter()
                .filter(|s| **s == ("document", "unique_owner"))
                .count(),
            2
        );
        assert!(scopes.contains(&("template", "opaque_namespace")));
        assert!(scopes.contains(&("other", "opaque_namespace")));
        assert_eq!(scopes.len(), 4);
        let unclaimed: Vec<_> = d
            .unclaimed_streams
            .iter()
            .map(|u| (u.source.stream.as_str(), u.reason))
            .collect();
        assert!(unclaimed.contains(&(
            "/RSeStorage/V7/Templates/Mtemplate",
            "template_not_admitted"
        )));
        assert!(unclaimed.contains(&(
            "/RSeStorage/V7/RSeEmbeddings/Embedding1/Membedded",
            "stream_not_framed"
        )));
        assert!(!unclaimed.iter().any(|(path, _)| path.ends_with("/RSeDb")));
        assert_eq!(unclaimed.len(), 3 + usize::from(g.revisions.is_some()));
        assert_eq!(
            d.revisions.as_ref().map(|r| r.entries.len()),
            g.revisions.map(|_| 2)
        );
    }
}

#[test]
fn old_container_references_reach_their_records() {
    for g in GENERATIONS {
        let data = container(DRAWING, g);
        let d = read(&data);
        // Object 7 lives in the revision the sheet space names; object 3 in
        // an older revision that the target still ranges.
        reaches(g, &d, 1, 0);
        reaches(g, &d, 2, 1);
        assert!(resolve(&d, 0).is_err());
        assert!(resolve(&d, 4).is_err());
        // A segment of another file is named, never opened or guessed.
        assert_eq!(resolve(&d, 3).unwrap_err(), "missing display segment");
        // Section 7 entries are addressed by their offsets, not a 32-byte
        // stride: the display list is the second entry.
        let table = &d.segments[0].meta.as_ref().unwrap().reference_tables;
        let segments = table.iter().find(|t| t.section == 7).unwrap();
        assert_eq!(segments.count, 2);
        assert!(segments.bytes.len() > 2 * 48);
        assert_eq!(segments.bytes[..16], EXTERNAL);
        assert_eq!(
            segments.source.end_offset - segments.source.start_offset,
            segments.bytes.len()
        );

        // The older namespace must be the revision that ranges the object.
        let wrong_namespace = mutate(&data, |c| {
            let mut tables = sm_tables(g);
            tables.namespaces[20..36].fill(9);
            replace_sm(c, g, &tables);
        });
        let d = read(&wrong_namespace);
        assert_eq!(d.segments[0].status, "framed");
        reaches(g, &d, 1, 0);
        assert_eq!(
            resolve(&d, 2).unwrap_err(),
            "display revision/object identity mismatch",
            "{g:?}"
        );
        // The named context must be one the target ranges after the object.
        let wrong_context = mutate(&data, |c| {
            let mut tables = sm_tables(g);
            let at = tables.segments.1.len() / 2 + 16;
            tables.segments.1[at..at + 16].fill(9);
            replace_sm(c, g, &tables);
        });
        assert_eq!(
            resolve(&read(&wrong_context), 2).unwrap_err(),
            "missing or pre-creation target context",
            "{g:?}"
        );
        // A target that no longer ranges the object key.
        let unranged = mutate(&data, |c| {
            let tables = Tables {
                ranges: [
                    range(g.meta, 0, OLD_REVISION, 2),
                    range(g.meta, 1, NEW_REVISION, 2),
                ]
                .concat(),
                ..Default::default()
            };
            replace_dl(c, g, &tables);
        });
        assert_eq!(
            resolve(&read(&unranged), 2).unwrap_err(),
            "object key outside revision ranges",
            "{g:?}"
        );
        // Bounds must not decrease.
        let unordered = mutate(&data, |c| {
            let tables = Tables {
                ranges: [
                    range(g.meta, 0, OLD_REVISION, 5),
                    range(g.meta, 1, NEW_REVISION, 4),
                ]
                .concat(),
                ..Default::default()
            };
            replace_dl(c, g, &tables);
        });
        assert_eq!(
            resolve(&read(&unordered), 2).unwrap_err(),
            "unordered or dangling object revision range",
            "{g:?}"
        );
        // The revision table and the range rows must belong together: rows
        // with a revision index need the table, rows with the identity itself
        // (Meta3) admit none.
        let other_table = mutate(&data, |c| {
            let path = "/RSeStorage/V7/RSeDbRevisionInfo";
            if g.revisions.is_some() {
                c.remove_stream(path).unwrap();
            } else {
                put(c, path, &revision_table(1, &[OLD_REVISION, NEW_REVISION]));
            }
        });
        let d = read(&other_table);
        assert_eq!(d.revisions.is_some(), g.revisions.is_none());
        assert_eq!(
            resolve(&d, 2).unwrap_err(),
            if g.revisions.is_some() {
                "missing drawing revision table"
            } else {
                "revision table beside inline revision ranges"
            },
            "{g:?}"
        );
    }
}
/// Tables of the sheet space. Section 7 names a segment of another file,
/// then the display list. Object 7 belongs to the revision the sheet space
/// names, object 3 to an older one that the display list still ranges, and
/// the third object to the other file.
fn sm_tables(g: Generation) -> Tables {
    let mut objects = vec![];
    for (namespace, object) in [(0u16, 7u16), (1, 3), (2, 7)] {
        objects.extend(namespace.to_le_bytes());
        word(&mut objects, 0);
        objects.extend(object.to_le_bytes());
    }
    Tables {
        segments: (
            2,
            [
                segment_entry(g.schema, EXTERNAL, NEW_REVISION),
                segment_entry(g.schema, DL, NEW_REVISION),
            ]
            .concat(),
        ),
        namespaces: [(NEW_REVISION, 1u16), (OLD_REVISION, 1), (NEW_REVISION, 0)]
            .iter()
            .flat_map(|(id, segment)| [id.as_slice(), &segment.to_le_bytes(), &[0; 2]].concat())
            .collect(),
        objects,
        ..Default::default()
    }
}
fn replace_sm(c: &mut Cfb, g: Generation, tables: &Tables) {
    let (_, blocks) = line(9);
    put(
        c,
        "/RSeStorage/V7/Msm",
        &meta_stream(g.meta, "DLSheet1SMSegment", SM, &blocks, tables),
    );
}
fn replace_dl(c: &mut Cfb, g: Generation, tables: &Tables) {
    let blocks: Vec<u32> = [7, 3].iter().flat_map(|object| line(*object).1).collect();
    put(
        c,
        "/RSeStorage/V7/Mdl",
        &meta_stream(g.meta, "DLSheet1DLSegment", DL, &blocks, tables),
    );
}

#[test]
fn old_container_reads_the_highest_numbered_storage() {
    for g in GENERATIONS {
        // Two saved states: the older one stores one line, the newer two.
        let mut c = new_file(DRAWING);
        add_storage(&mut c, g, "V19", &[7], g.meta);
        add_storage(&mut c, g, "V20", &[7, 3], g.meta);
        let d = read(&c.into_inner().into_inner());
        assert_eq!(d.metadata.databases.len(), 2);
        assert!(d.metadata.databases.iter().all(|db| db.status == "decoded"));
        assert!(codes(&d.metadata.diagnostics).contains(&"rse.database_storage_selected"));
        assert_eq!(d.status, "framed_subset", "{g:?} {:?}", d.diagnostics);
        assert_eq!(d.segments[1].records.len(), 2);
        for s in &d.segments {
            assert_eq!(s.registry.source.stream, "/RSeStorage/V20/RSeDb");
            assert!(s
                .meta
                .as_ref()
                .unwrap()
                .source
                .stream
                .starts_with("/RSeStorage/V20/"));
        }
        // The other storage is inventoried and left alone.
        let other: Vec<_> = d
            .unclaimed_streams
            .iter()
            .filter(|u| u.source.stream.starts_with("/RSeStorage/V19/"))
            .collect();
        assert_eq!(other.len(), 8 + usize::from(g.revisions.is_some()));
        assert!(other.iter().all(|u| u.reason == "storage_not_selected"));
        assert!(d
            .identities
            .iter()
            .filter(|i| i.source.stream.starts_with("/RSeStorage/V19/"))
            .all(|i| i.scope == "other" && i.status == "opaque_namespace"));

        // Numbers are compared as numbers: V9 is older than V10.
        let mut c = new_file(DRAWING);
        add_storage(&mut c, g, "V9", &[7], g.meta);
        add_storage(&mut c, g, "V10", &[7, 3], g.meta);
        let d = read(&c.into_inner().into_inner());
        assert_eq!(d.segments[1].records.len(), 2);
        assert_eq!(
            d.segments[1].registry.source.stream,
            "/RSeStorage/V10/RSeDb"
        );

        // Two storages with one number select nothing.
        let mut c = new_file(DRAWING);
        add_storage(&mut c, g, "V7", &[7, 3], g.meta);
        add_storage(&mut c, g, "V07", &[7, 3], g.meta);
        let d = read(&c.into_inner().into_inner());
        assert_eq!(d.status, "identity_only");
        assert!(d.segments.is_empty());
        assert_eq!(codes(&d.diagnostics), ["drawing.ambiguous_owner"]);
        assert!(codes(&d.metadata.diagnostics).contains(&"rse.database_selection_unavailable"));
        assert!(d
            .unclaimed_streams
            .iter()
            .all(|u| u.reason == "database_owner_unresolved"));
    }
    // Storages of different schemas select nothing either.
    let mut c = new_file(DRAWING);
    add_storage(&mut c, GENERATIONS[1], "V1", &[7, 3], 3);
    add_storage(&mut c, GENERATIONS[4], "V2", &[7, 3], 4);
    let d = read(&c.into_inner().into_inner());
    assert_eq!(d.status, "identity_only");
    assert!(d.segments.is_empty());
    assert!(codes(&d.metadata.diagnostics).contains(&"rse.database_selection_unavailable"));
}

#[test]
fn old_container_databases_and_streams_fail_closed() {
    for g in GENERATIONS {
        let data = container(DRAWING, g);
        let unavailable = |data: &[u8]| {
            let d = read(data);
            assert_eq!(d.metadata.databases[0].status, "unavailable", "{g:?}");
            assert!(codes(&d.metadata.diagnostics).contains(&"rse.database_unavailable"));
            assert!(codes(&d.metadata.diagnostics).contains(&"rse.database_selection_unavailable"));
            assert_eq!(d.status, "identity_only");
            assert!(d.segments.is_empty() && d.metadata.segments.is_empty());
            assert_eq!(codes(&d.diagnostics), ["drawing.ambiguous_owner"]);
            assert_eq!(d.usage.expanded_bytes, 0);
        };
        let db = get(
            &mut Cfb::open(Cursor::new(data.clone())).unwrap(),
            "/RSeStorage/V7/RSeDb",
        );
        // A database is read to its last byte, and only in its own storage.
        let mut longer = db.clone();
        longer.push(0);
        unavailable(&mutate(&data, |c| put(c, "/RSeStorage/V7/RSeDb", &longer)));
        unavailable(&mutate(&data, |c| {
            put(c, "/RSeStorage/V7/RSeDb", &db[..db.len() - 1])
        }));
        let mut elsewhere = new_file(DRAWING);
        add_storage(&mut elsewhere, g, "V8", &[7, 3], g.meta);
        unavailable(&mutate(&elsewhere.into_inner().into_inner(), |c| {
            put(c, "/RSeStorage/V8/RSeDb", &db)
        }));

        // A profile admits only the Meta version it was observed with, and
        // rejects the others before any decompression.
        for other in [3u16, 4, 5] {
            if other == g.meta {
                continue;
            }
            let mut c = new_file(DRAWING);
            add_storage(&mut c, g, "V7", &[7, 3], other);
            let d = read(&c.into_inner().into_inner());
            for s in &d.segments {
                assert_eq!(s.status, "unavailable", "{g:?} with Meta {other}");
                assert!(s.records.is_empty());
                assert_eq!(codes(&s.diagnostics), ["drawing.meta_framing_unavailable"]);
            }
            assert_eq!(d.usage.expanded_bytes, 0);
        }
        // Meta versions of the schema 29-31 container identify no segment here.
        for other in [6u16, 7, 8] {
            let mut c = new_file(DRAWING);
            add_storage(&mut c, g, "V7", &[7, 3], other);
            let d = read(&c.into_inner().into_inner());
            assert!(codes(&d.diagnostics).contains(&"drawing.meta_identity_unavailable"));
            assert!(d.segments.iter().all(|s| s.status == "ambiguous_owner"));
            assert_eq!(d.usage.expanded_bytes, 0);
        }
        // The B stream envelope follows the generation.
        let envelope = if g.major <= 8 { 4 } else { 3 };
        let (payload, _) = line(9);
        let d = read(&mutate(&data, |c| {
            put(c, "/RSeStorage/V7/Bsm", &bulk(envelope, &[&payload]))
        }));
        assert_eq!(d.segments[0].status, "unavailable");
        assert_eq!(
            codes(&d.segments[0].diagnostics),
            ["drawing.bulk_framing_unavailable"]
        );
        assert_eq!(d.segments[1].status, "framed");
        assert_eq!(d.status, "partial");
        // Section 7 entries are framed with the texts of their generation.
        let d = read(&mutate(&data, |c| {
            let mut tables = sm_tables(g);
            let other = if g.schema == 12 { 16 } else { 12 };
            tables.segments = (1, segment_entry(other, DL, NEW_REVISION));
            replace_sm(c, g, &tables);
        }));
        assert_eq!(
            codes(&d.segments[0].diagnostics),
            ["drawing.meta_framing_unavailable"],
            "{g:?}"
        );
        // A stream beside the storage owns nothing.
        let d = read(&mutate(&data, |c| {
            let meta = get(c, "/RSeStorage/V7/Msm");
            c.remove_stream("/RSeStorage/V7/Msm").unwrap();
            put(c, "/RSeStorage/Msm", &meta);
        }));
        assert_eq!(d.segments[0].status, "missing_meta");
        assert_eq!(d.segments[1].status, "framed");
    }
}

#[test]
fn old_containers_stay_unsupported_for_parts_and_assemblies() {
    for g in GENERATIONS {
        for clsid in [PART, ASSEMBLY] {
            let doc =
                crate::inspect(&container(clsid, g), "synthetic", &Limits::default()).unwrap();
            let info = &doc.summary.document;
            assert_eq!(info.databases[0].status, "unsupported");
            assert_eq!(info.databases[0].name, None);
            assert!(info.segments.is_empty());
            assert_eq!(info.stages.registry, "unavailable");
            let messages: Vec<_> = info
                .diagnostics
                .iter()
                .filter(|d| d.code.starts_with("rse."))
                .map(|d| (d.code.as_str(), d.message.clone()))
                .collect();
            assert_eq!(
                messages,
                [
                    (
                        "rse.database_unavailable",
                        format!("unsupported RSeDb schema {}", g.schema)
                    ),
                    (
                        "rse.database_selection_unavailable",
                        "Registry requires every RSeDb to use the supported schema; found 1 database candidates".into()
                    ),
                ]
            );
        }
    }
}

#[test]
fn old_container_profiles_share_the_major11_choices_they_were_observed_with() {
    let p11 = super::profile::get(11).unwrap();
    for g in GENERATIONS {
        let p = super::profile::get(g.major).unwrap_or_else(|| panic!("major {}", g.major));
        assert_eq!(p.meta_version(), g.meta);
        assert!(p.candidate() && p.layered);
        assert!(super::profile::name(g.major).contains("candidate"));
        assert!(p.fields_name().contains(&format!("major{}-", g.major)));
        for kind in [
            "DlDocDcSegmentType",
            "DlBRxSegmentType",
            "DlDirectorySegmentType",
            "AppSegmentType",
            "DlSheetDcSegmentType",
            SM_KIND,
            DL_KIND,
        ] {
            assert!(super::profile::admits(kind, g.major));
        }
        assert!(!super::profile::admits("FBAttributeSegment", g.major));
        // The B stream envelope byte is 3 through major8 and 4 from major9 on;
        // the codec is zlib.
        let envelope = if g.major <= 8 { 3 } else { 4 };
        let payload = zlib(b"synthetic record bytes");
        for (byte, codec, admitted) in [
            (envelope, 1, true),
            (7 - envelope, 1, false),
            (envelope, 2, false),
            (2, 1, false),
            (5, 1, false),
        ] {
            let mut b = profile::BULK_HEADER.to_vec();
            b[16] = byte;
            b[17] = codec;
            b.extend(&payload);
            assert_eq!(
                profile::bulk_for_major(&b, g.major).is_ok(),
                admitted,
                "{g:?} envelope {byte} codec {codec}"
            );
            // Schema 29-31 profiles keep requiring their envelope byte 4.
            assert_eq!(
                profile::bulk_for_major(&b, 11).is_ok(),
                (byte, codec) == (4, 1)
            );
        }
        // These choices are those of major11. Where the typed layouts of
        // majors 6-10 differ, `layered_tests` pins each difference; major5
        // is framed only.
        assert_eq!(p.typed(), g.major != 5);
        assert_eq!(p.text_suffix(), p11.text_suffix());
        assert_eq!(p.point_list_suffix(), p11.point_list_suffix());
        assert_eq!(p.layer_binding_flags(), p11.layer_binding_flags());
        assert_eq!(p.layer_flags(), p11.layer_flags());
        assert_eq!(p.font_tail(), p11.font_tail());
        assert_eq!(
            p.triangle_flags(),
            p11.triangle_flags().filter(|_| p.typed())
        );
        assert_eq!(p.legacy_view_tail, p11.legacy_view_tail);
        assert_eq!(
            (
                p.document_prefix,
                p.link_texts,
                p.reference_flags,
                p.layer_prefix
            ),
            (
                p11.document_prefix,
                p11.link_texts,
                p11.reference_flags,
                p11.layer_prefix
            )
        );
        assert_eq!(
            (
                p.zstd,
                p.compact_references,
                p.legacy_fonts,
                p.legacy_records
            ),
            (
                p11.zstd,
                p11.compact_references,
                p11.legacy_fonts,
                p11.legacy_records
            )
        );
    }
    for major in [0, 4, 32] {
        assert!(super::profile::get(major).is_none());
    }
}

// ---------------------------------------------------------------------------
// Grammar units: the database stream, its registry forms and the Meta tables.

fn entries(major: u8) -> [Entry<'static>; 2] {
    [
        Entry {
            name: "DLSheet1SMSegment",
            kind: SM_KIND,
            id: SM,
            major,
            references: 2,
            nodes: 3,
        },
        Entry {
            name: "DLSheet1DLSegment",
            kind: DL_KIND,
            id: DL,
            major,
            references: 0,
            nodes: 0,
        },
    ]
}

#[test]
fn old_databases_are_read_in_order_to_their_last_byte() {
    use crate::rse;
    for g in GENERATIONS {
        let registry = registry(g.schema, &entries(g.major));
        for (references, second) in [(0, 0), (2, 0), (0, 2), (3, 1)] {
            let bytes = database(g.schema, "V7", references, second, &registry);
            let db = rse::legacy_database(&bytes, "V7", &mut 1000)
                .unwrap_or_else(|e| panic!("{g:?} {references}/{second}: {e}"));
            assert_eq!(db.name.as_deref(), (g.schema >= 21).then_some("saved"));
            let segments = &db.registry.segments;
            assert_eq!(segments.len(), 2);
            assert_eq!(
                (segments[0].name.as_str(), segments[0].id, segments[0].major),
                ("DLSheet1SMSegment", SM, g.major)
            );
            assert_eq!(segments[1].kind, DL_KIND);
            // Registry offsets are those of the database stream. Schemas 12
            // and 16 end with the last entry; later ones with two name lists.
            assert_eq!(
                segments[0].start_offset,
                bytes.len() - registry.len() + 4,
                "{g:?}"
            );
            assert_eq!(segments[1].end_offset, db.registry.tail_offset);
            assert_eq!(db.registry.tail_offset == bytes.len(), g.schema <= 16);
            // Every prefix and every suffix is rejected: nothing is searched for.
            for n in 0..bytes.len() {
                assert!(
                    rse::legacy_database(&bytes[..n], "V7", &mut 1000).is_err(),
                    "{g:?} prefix {n}"
                );
            }
            let mut longer = bytes.clone();
            longer.push(0);
            assert!(rse::legacy_database(&longer, "V7", &mut 1000).is_err());
            // The database names the storage it was saved in.
            for storage in ["V8", "V70", "V", ""] {
                assert!(rse::legacy_database(&bytes, storage, &mut 1000).is_err());
            }
            // Documents, list entries and registry entries are charged.
            let mut work = 1000;
            rse::legacy_database(&bytes, "V7", &mut work).unwrap();
            assert!(work <= 1000 - (1 + references + second + 2));
            assert!(rse::legacy_database(&bytes, "V7", &mut 1).is_err());
            // A schema word of another generation does not fit the stream.
            for other in [12u32, 16, 21, 26, 29, 30, 31, 11, 27] {
                if other == g.schema {
                    continue;
                }
                let mut bad = bytes.clone();
                bad[16..20].copy_from_slice(&other.to_le_bytes());
                assert!(
                    rse::legacy_database(&bad, "V7", &mut 1000).is_err(),
                    "{g:?} read as schema {other}"
                );
            }
        }
        // Referenced documents are numbered in ascending order below the
        // next index, after this database.
        for (indices, next) in [
            (&[3u32, 2][..], 5u32),
            (&[2, 2], 5),
            (&[0, 1], 5),
            (&[2, 5], 5),
            (&[1, 2], 2),
        ] {
            let bytes = database_with(g.schema, "V7", indices, next, 0, &registry);
            assert!(
                rse::legacy_database(&bytes, "V7", &mut 1000).is_err(),
                "{g:?} {indices:?} below {next}"
            );
        }
        assert!(rse::legacy_database(
            &database_with(g.schema, "V7", &[1, 4], 5, 0, &registry),
            "V7",
            &mut 1000
        )
        .is_ok());
    }
    // A schema 12 document list starts with its own database.
    let registry = registry(12, &entries(5));
    let mut bytes = database(12, "V7", 1, 0, &registry);
    assert_eq!(bytes[92..108], DATABASE);
    bytes[92] ^= 1;
    assert!(rse::legacy_database(&bytes, "V7", &mut 1000).is_err());
    // Schemas outside the old container are not read here.
    for schema in [11u32, 29, 31] {
        let mut bytes = database(16, "V7", 0, 0, &registry);
        bytes[16..20].copy_from_slice(&schema.to_le_bytes());
        assert!(!rse::legacy_schema(schema));
        assert!(rse::legacy_database(&bytes, "V7", &mut 1000).is_err());
    }
    for schema in [12u32, 16, 21, 26] {
        assert!(rse::legacy_schema(schema));
    }
}

#[test]
fn old_registries_follow_the_grammar_of_their_schema() {
    use crate::rse::{self, RegistryGrammar};
    // Schema 26 entries are those of schema 29.
    let grammars = [
        (12, RegistryGrammar::Schema16),
        (16, RegistryGrammar::Schema16),
        (21, RegistryGrammar::Schema21),
        (26, RegistryGrammar::Schema29),
    ];
    for (schema, grammar) in grammars {
        assert!(RegistryGrammar::for_schema(Some(schema)) == grammar);
        let bytes = registry(schema, &entries(6));
        let segments = rse::registry_with_grammar(&bytes, &mut 1000, grammar).unwrap();
        assert_eq!(segments.len(), 2);
        assert_eq!(segments[0].major, 6);
        assert_eq!(segments[1].name, "DLSheet1DLSegment");
        for other in [
            RegistryGrammar::Schema31,
            RegistryGrammar::Schema30,
            RegistryGrammar::Schema29,
            RegistryGrammar::Schema21,
            RegistryGrammar::Schema16,
        ] {
            assert_eq!(
                rse::registry_with_grammar(&bytes, &mut 1000, other).is_ok(),
                other == grammar,
                "schema {schema}"
            );
        }
        for n in 0..bytes.len() {
            assert!(rse::registry_with_grammar(&bytes[..n], &mut 1000, grammar).is_err());
        }
        let mut longer = bytes.clone();
        longer.push(0);
        assert!(rse::registry_with_grammar(&longer, &mut 1000, grammar).is_err());
    }
}

#[test]
fn old_meta_tables_are_framed_by_their_version_and_generation() {
    use crate::rse::{self, MetaVersions, SegmentTable};
    let limits = Limits::default();
    for g in GENERATIONS {
        let (_, blocks) = line(9);
        let mut tables = sm_tables(g);
        tables.ranges = [
            range(g.meta, 0, OLD_REVISION, 5),
            range(g.meta, 1, NEW_REVISION, 9),
        ]
        .concat();
        let bytes = meta_stream(g.meta, "DLSheet1SMSegment", SM, &blocks, &tables);
        let layout = super::profile::meta_layout(SM_KIND, g.major);
        assert!(layout.versions == MetaVersions::Legacy && layout.layered_blocks);
        assert!(
            layout.segment_table
                == SegmentTable::Legacy {
                    texts: if g.schema == 12 { 5 } else { 6 },
                    word: g.schema != 12,
                }
        );
        let parse = |bytes: &[u8], layout| {
            rse::meta_layout_budgeted(bytes, &limits, &mut { 1 << 20 }, &mut { 1000 }, layout)
        };
        let meta = parse(&bytes, layout).unwrap_or_else(|e| panic!("{g:?}: {e}"));
        assert_eq!((meta.version, meta.id, meta.blocks.len()), (g.meta, SM, 3));
        assert_eq!(meta.timestamps[1], "01/01/2000 00:00:00");
        assert_eq!(
            rse::meta_identity_of(&bytes, MetaVersions::Legacy).unwrap(),
            (SM, "DLSheet1SMSegment".to_string())
        );
        let section = |number| {
            meta.reference_sections
                .iter()
                .find(|s| s.number == number)
                .unwrap()
        };
        // Range rows are 32, 20 or 10 bytes.
        assert_eq!(section(2).count, 2);
        assert_eq!(section(2).bytes, tables.ranges);
        assert_eq!(
            section(2).bytes.len(),
            2 * match g.meta {
                3 => 32,
                4 => 20,
                _ => 10,
            }
        );
        // Section 7 keeps its bytes and the start of every entry.
        assert_eq!(section(7).count, 2);
        assert_eq!(section(7).bytes, tables.segments.1);
        assert_eq!(section(7).entry_offsets, [0, tables.segments.1.len() / 2]);
        assert!(section(8).entry_offsets.is_empty() && section(10).entry_offsets.is_empty());
        assert_eq!((section(8).count, section(10).count), (3, 3));

        // Other readers and the schema 29-31 drawing profiles reject the stream.
        assert!(rse::meta(&bytes, &limits).is_err());
        assert!(rse::meta_identity(&bytes).is_err());
        assert!(parse(&bytes, super::profile::meta_layout(SM_KIND, 11)).is_err());
        assert!(parse(&bytes, super::profile::meta_layout(SM_KIND, 31)).is_err());
        // An entry count that the entries do not fill, or overfill.
        for count in [1, 3] {
            let mut tables = tables.clone();
            tables.segments.0 = count;
            let bytes = meta_stream(g.meta, "DLSheet1SMSegment", SM, &blocks, &tables);
            assert!(parse(&bytes, layout).is_err(), "{g:?} count {count}");
        }
        // A text longer than its entry.
        let mut cut = tables.clone();
        cut.segments.1.truncate(tables.segments.1.len() - 2);
        let bytes = meta_stream(g.meta, "DLSheet1SMSegment", SM, &blocks, &cut);
        assert!(parse(&bytes, layout).is_err());
        // Range rows of another version do not fill the section. (Rows whose
        // total length happens to fit are other rows all the same; their
        // contents are rejected where a reference is resolved.)
        let width = section(2).bytes.len() / 2;
        for other in [3u16, 4, 5] {
            let mut tables = tables.clone();
            tables.ranges = [
                range(other, 0, OLD_REVISION, 5),
                range(other, 1, NEW_REVISION, 9),
            ]
            .concat();
            if tables.ranges.len().is_multiple_of(width) {
                continue;
            }
            let bytes = meta_stream(g.meta, "DLSheet1SMSegment", SM, &blocks, &tables);
            assert!(parse(&bytes, layout).is_err(), "{g:?} rows of Meta {other}");
        }
    }
}
