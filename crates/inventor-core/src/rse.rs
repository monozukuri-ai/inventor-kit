//! RSe31/Meta8 framing, independently implemented from the documented layout.
//! cadmpeg's Apache-2.0 reference implementation and CC-BY-4.0 format notes
//! informed this implementation; see THIRD_PARTY_NOTICES.md.
use crate::{read::Reader, Error, Limits, Result};
use std::io::Read;

#[derive(Debug, Clone)]
pub(crate) struct Segment {
    pub name: String,
    pub kind: String,
    pub id: [u8; 16],
    pub major: u8,
    pub start_offset: usize,
    pub end_offset: usize,
    pub revision_id: [u8; 16],
    pub state: u32,
    pub state_words: [u32; 6],
    pub type_words: [u32; 2],
    pub version: [u8; 8],
    pub version_state: u32,
    pub objects: Vec<RegistryObject>,
    pub nodes: Vec<RegistryNode>,
}

#[derive(Debug, Clone)]
pub(crate) struct RegistryObject {
    pub revision_id: [u8; 16],
    pub flags: [u8; 9],
    pub segment_id: [u8; 16],
    pub state: u32,
    pub node_count: usize,
    pub start: usize,
    pub end: usize,
}
#[derive(Debug, Clone)]
pub(crate) struct RegistryNode {
    pub index: u32,
    pub list_index: i16,
    pub id: [u8; 16],
    pub start: usize,
    pub end: usize,
}
pub(crate) struct RegistryTable {
    pub segments: Vec<Segment>,
    pub tail_offset: usize,
    pub tail_word: u32,
    pub identifier_lists: [Vec<[u8; 16]>; 2],
}

/// Registry entries share one grammar across RSeDb schemas 29 to 31. Schema 31
/// ends with two lists of 16-byte identifiers; schemas 30 and 29 (production
/// drawings saved by Inventor 11, 2008 and 2009) end with two lists of UTF-16 class
/// names, which are bounded and skipped and never select a segment. Schema 29
/// node records are 18 bytes instead of 22 (12 bytes after the index words).
///
/// The old container (see `legacy_database`) keeps the registry inside its
/// RSeDb stream. Schema 26 entries are those of schema 29. Schema 21 entries
/// store one type word instead of two. Schemas 12 and 16 also store one type
/// word, lead every reference with its own word instead of one word before
/// the list, and store neither a node list nor a tail: the registry ends with
/// its last entry.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RegistryGrammar {
    Schema31,
    Schema30,
    Schema29,
    Schema21,
    Schema16,
}
impl RegistryGrammar {
    pub fn for_schema(schema: Option<u32>) -> Self {
        match schema {
            Some(30) => Self::Schema30,
            Some(26 | 29) => Self::Schema29,
            Some(21) => Self::Schema21,
            Some(12 | 16) => Self::Schema16,
            _ => Self::Schema31,
        }
    }
    fn type_words(self) -> usize {
        if matches!(self, Self::Schema21 | Self::Schema16) {
            1
        } else {
            2
        }
    }
    fn short_nodes(self) -> bool {
        matches!(self, Self::Schema29 | Self::Schema21)
    }
}

pub(crate) fn registry(bytes: &[u8]) -> Result<Vec<Segment>> {
    registry_budgeted(bytes, &mut { usize::MAX })
}

pub(crate) fn registry_with_grammar(
    bytes: &[u8],
    work: &mut usize,
    grammar: RegistryGrammar,
) -> Result<Vec<Segment>> {
    Ok(registry_table_with_grammar(bytes, work, false, grammar)?.segments)
}

pub(crate) fn charge(budget: &mut usize, n: usize) -> Result<()> {
    if n > *budget {
        *budget = 0;
        return Err(Error("RSe aggregate work limit exceeded".into()));
    }
    *budget -= n;
    Ok(())
}

pub(crate) fn registry_budgeted(bytes: &[u8], work: &mut usize) -> Result<Vec<Segment>> {
    Ok(registry_table_budgeted(bytes, work, false)?.segments)
}

pub(crate) fn registry_table_budgeted(
    bytes: &[u8],
    work: &mut usize,
    keep_wire: bool,
) -> Result<RegistryTable> {
    registry_table_with_grammar(bytes, work, keep_wire, RegistryGrammar::Schema31)
}

fn registry_table_with_grammar(
    bytes: &[u8],
    work: &mut usize,
    keep_wire: bool,
    grammar: RegistryGrammar,
) -> Result<RegistryTable> {
    let mut r = Reader::new(bytes);
    let table = registry_entries(&mut r, work, keep_wire, grammar)?;
    r.finish()?;
    Ok(table)
}

/// The registry at the reader's position; offsets are those of its stream.
fn registry_entries(
    r: &mut Reader<'_>,
    work: &mut usize,
    keep_wire: bool,
    grammar: RegistryGrammar,
) -> Result<RegistryTable> {
    let n = r.count(65536)?;
    charge(work, n)?;
    let mut entries = Vec::new();
    for _ in 0..n {
        let start_offset = r.pos;
        let name = r.utf16()?;
        let id = r.id()?;
        let revision_id = r.id()?;
        let state = r.u32()?;
        let object_count = r.count(1_000_000)?;
        charge(work, object_count)?;
        let state_words = [r.u32()?, r.u32()?, r.u32()?, r.u32()?, r.u32()?, r.u32()?];
        let kind = r.utf16()?;
        let mut type_words = [r.u32()?, 0];
        if grammar.type_words() == 2 {
            type_words[1] = r.u32()?;
        }
        let version: [u8; 8] = r.take(8)?.try_into().unwrap();
        let major = version[2];
        let inline_references = grammar == RegistryGrammar::Schema16;
        let version_state = if inline_references { 0 } else { r.u32()? };
        let mut node_count = 1;
        let mut objects = Vec::new();
        for _ in 0..object_count {
            let start = r.pos;
            if inline_references {
                r.u32()?; // The reference's own leading word, retained in its span.
            }
            let revision_id = r.id()?;
            let flags = r.take(9)?.try_into().unwrap();
            let segment_id = r.id()?;
            let state = r.u32()?;
            if !inline_references {
                node_count = r.count(1_000_000)?;
            }
            if keep_wire {
                objects.push(RegistryObject {
                    revision_id,
                    flags,
                    segment_id,
                    state,
                    node_count,
                    start,
                    end: r.pos,
                });
            }
        }
        // Observed on production IDWs: an entry may store 0 here. It is read as
        // "no nodes follow"; a misread entry still fails on the next name/id.
        let count = node_count.saturating_sub(1);
        charge(work, count)?;
        let mut nodes = Vec::new();
        for _ in 0..count {
            let start = r.pos;
            let index = r.u32()?;
            let list_index = r.u16()? as i16;
            let id = if grammar.short_nodes() {
                r.skip(12)?;
                [0; 16]
            } else {
                r.id()?
            };
            if keep_wire {
                nodes.push(RegistryNode {
                    index,
                    list_index,
                    id,
                    start,
                    end: r.pos,
                });
            }
        }
        entries.push(Segment {
            name,
            kind,
            id,
            major,
            start_offset,
            end_offset: r.pos,
            revision_id,
            state,
            state_words,
            type_words,
            version,
            version_state,
            objects,
            nodes,
        });
    }
    let tail_offset = r.pos;
    let mut tail_word = 0;
    let mut identifier_lists = [Vec::new(), Vec::new()];
    if grammar != RegistryGrammar::Schema16 {
        tail_word = r.u32()?;
        for ids in &mut identifier_lists {
            let n = r.count(1_000_000)?;
            charge(work, n)?;
            for _ in 0..n {
                if grammar == RegistryGrammar::Schema31 {
                    ids.push(r.id()?);
                } else {
                    let name = r.utf16()?;
                    charge(work, name.len())?;
                }
            }
        }
    }
    Ok(RegistryTable {
        segments: entries,
        tail_offset,
        tail_word,
        identifier_lists,
    })
}

/// RSeDb schemas of the old container, observed on production drawings of
/// segment majors 5 to 10. Every stream of a saved state lives in the `V<n>`
/// storage of its database, and the database stream itself holds the segment
/// registry; there is no RSeSegInfo stream.
pub(crate) fn legacy_schema(schema: u32) -> bool {
    matches!(schema, 12 | 16 | 21 | 26)
}

pub(crate) struct LegacyDatabase {
    /// The counted text that ends the schema 29-31 header. Schemas 21 and 26
    /// store it at the same place; schemas 12 and 16 store none.
    pub name: Option<String>,
    pub registry: RegistryTable,
}

fn skip_utf16(r: &mut Reader<'_>) -> Result<()> {
    let n = r.count(4096)?;
    r.skip(n * 2)
}

/// An old-container database: a header, the documents it names, and the
/// registry. Candidate grammar, observed on production drawings only (no
/// pinned fixture). Nothing is located by searching for its shape: every
/// field is read in order, counted texts and both lists are bounded, and the
/// registry that follows must end the stream.
///
/// ```text
/// id 16, schema u32
/// schemas 12, 16:  64 bytes: two [version 8][time 8] pairs, 16 bytes after each
/// schemas 21, 26:  32 bytes (two such pairs), text, 48 bytes (16 bytes, a
///                  third pair, the revision identifier of the registry entries)
/// schema 26:       2 bytes
/// documents:       count u32 (this database included), next index u32
///   this database  schema 12:      id 16 (its own), text, storage, 8 bytes, text x 2, 1 byte
///                  schemas 16, 21: storage, 16 bytes
///                  schema 26:      storage, 8 bytes, text, 8 bytes
///   each other     index u32 (ascending, below the next index), id 16, then
///                  schema 12:      4 bytes, text x 2, 8 bytes, text x 2, 1 byte
///                  schemas 16-26:  text x 2, 12 bytes, text x 2, 12 bytes
/// second list:     count u32, next index u32, then per entry
///                  index u32 (ascending, below the next index), 18 bytes, text,
///                  20 bytes, text, 4 bytes
/// registry         (`RegistryGrammar`)
/// ```
///
/// `text` is a counted UTF-16 text. `storage` is one that names the storage of
/// the database (`V<n>`, or its digits from schema 16 on), so a database is
/// read only in the storage it was saved in. The fixed-width runs are skipped
/// without interpretation. Those inside the two lists were zero on the
/// observed drawings except for small counters; a payload that one of their
/// words might announce would leave the registry unreadable, which is
/// reported. The second list was observed non-empty only with schema 21.
pub(crate) fn legacy_database(
    bytes: &[u8],
    storage: &str,
    work: &mut usize,
) -> Result<LegacyDatabase> {
    let mut r = Reader::new(bytes);
    let id = r.id()?;
    let schema = r.u32()?;
    if !legacy_schema(schema) {
        return Err(Error(format!("unsupported RSeDb schema {schema}")));
    }
    let mut name = None;
    if schema >= 21 {
        r.skip(32)?;
        name = Some(r.utf16()?);
        r.skip(48)?;
        if schema == 26 {
            r.skip(2)?;
        }
    } else {
        r.skip(64)?;
    }
    let count = r.count(65536)?;
    let next = r.u32()? as usize;
    if count == 0 || next < count {
        return Err(Error("invalid RSeDb document list".into()));
    }
    charge(work, count)?;
    if schema == 12 {
        if r.id()? != id {
            return Err(Error(
                "RSeDb document list does not start with its database".into(),
            ));
        }
        skip_utf16(&mut r)?;
    }
    let named = r.utf16()?;
    if named != storage && Some(named.as_str()) != storage.strip_prefix('V') {
        return Err(Error("RSeDb names another storage".into()));
    }
    match schema {
        12 => {
            r.skip(8)?;
            skip_utf16(&mut r)?;
            skip_utf16(&mut r)?;
            r.skip(1)?;
        }
        26 => {
            r.skip(8)?;
            skip_utf16(&mut r)?;
            r.skip(8)?;
        }
        _ => r.skip(16)?,
    }
    let mut previous = 0;
    for _ in 1..count {
        let index = r.u32()? as usize;
        if index <= previous || index >= next {
            return Err(Error("unordered RSeDb document list".into()));
        }
        previous = index;
        r.skip(16)?; // Database identifier of the referenced file.
        if schema == 12 {
            r.skip(4)?;
            skip_utf16(&mut r)?;
            skip_utf16(&mut r)?;
            r.skip(8)?;
            skip_utf16(&mut r)?;
            skip_utf16(&mut r)?;
            r.skip(1)?;
        } else {
            skip_utf16(&mut r)?;
            skip_utf16(&mut r)?;
            r.skip(12)?;
            skip_utf16(&mut r)?;
            skip_utf16(&mut r)?;
            r.skip(12)?;
        }
    }
    let count = r.count(65536)?;
    let next = r.u32()? as usize;
    if next < count {
        return Err(Error("invalid RSeDb second list".into()));
    }
    charge(work, count)?;
    let mut previous = None;
    for _ in 0..count {
        let index = r.u32()? as usize;
        if previous.is_some_and(|p| index <= p) || index >= next {
            return Err(Error("unordered RSeDb second list".into()));
        }
        previous = Some(index);
        r.skip(18)?;
        skip_utf16(&mut r)?;
        r.skip(20)?;
        skip_utf16(&mut r)?;
        r.skip(4)?;
    }
    let registry = registry_entries(
        &mut r,
        work,
        false,
        RegistryGrammar::for_schema(Some(schema)),
    )?;
    r.finish()?;
    Ok(LegacyDatabase { name, registry })
}

/// Exactly one compressed member, bounded both while streaming and before return.
pub(crate) fn inflate(data: &[u8], limit: usize) -> Result<(Vec<u8>, &'static str)> {
    inflate_budgeted(data, limit, &mut { limit })
}

/// Charge emitted bytes even when decompression or later framing fails. This
/// prevents many corrupt members from repeatedly spending the same allowance.
pub(crate) fn inflate_budgeted(
    data: &[u8],
    limit: usize,
    remaining: &mut usize,
) -> Result<(Vec<u8>, &'static str)> {
    let limit = limit.min(*remaining);
    let mut out = Vec::new();
    let mut chunk = [0; 16 * 1024];
    let codec = if data.starts_with(&[0x28, 0xb5, 0x2f, 0xfd]) {
        let used = zstd::zstd_safe::find_frame_compressed_size(data)
            .map_err(|e| Error(format!("zstd frame: {e}")))?;
        if used != data.len() {
            return Err(Error("trailing data after zstd frame".into()));
        }
        let mut decoder =
            zstd::stream::read::Decoder::new(data).map_err(|e| Error(e.to_string()))?;
        decoder
            .window_log_max(26)
            .map_err(|e| Error(e.to_string()))?;
        loop {
            let cap = chunk
                .len()
                .min(limit.saturating_sub(out.len()).saturating_add(1));
            let n = decoder.read(&mut chunk[..cap]).map_err(|e| {
                // A Read error need not disclose bytes written before failure.
                // Exhaust the allowance rather than retry an uncharged decode.
                *remaining = 0;
                Error(e.to_string())
            })?;
            if n == 0 {
                break;
            }
            *remaining = remaining.saturating_sub(n);
            if n > limit.saturating_sub(out.len()) {
                return Err(Error("decompression byte limit exceeded".into()));
            }
            out.extend_from_slice(&chunk[..n]);
        }
        "zstd"
    } else {
        let mut decoder = flate2::Decompress::new(true);
        loop {
            let before_in = decoder.total_in();
            let before_out = decoder.total_out();
            let cap = chunk
                .len()
                .min(limit.saturating_sub(out.len()).saturating_add(1));
            let result = decoder.decompress(
                &data[before_in as usize..],
                &mut chunk[..cap],
                flate2::FlushDecompress::None,
            );
            let produced = (decoder.total_out() - before_out) as usize;
            *remaining = remaining.saturating_sub(produced);
            let status = result.map_err(|e| Error(e.to_string()))?;
            if produced > limit.saturating_sub(out.len()) {
                return Err(Error("decompression byte limit exceeded".into()));
            }
            out.extend_from_slice(&chunk[..produced]);
            if status == flate2::Status::StreamEnd {
                if decoder.total_in() as usize != data.len() {
                    return Err(Error("trailing data after zlib member".into()));
                }
                break;
            }
            if decoder.total_in() == before_in && produced == 0 {
                return Err(Error("incomplete zlib member".into()));
            }
        }
        "zlib"
    };
    Ok((out, codec))
}

pub(crate) struct Meta {
    /// Meta stream version (6, 7 or 8; 3, 4 or 5 in the old container).
    /// Block tables below version 8 also list the inline layer markers of
    /// each record; see `layered_record_table`.
    pub version: u16,
    pub id: [u8; 16],
    pub name: String,
    pub blocks: Vec<u32>,
    pub types: Vec<[u8; 16]>,
    pub inflated_bytes: usize,
    pub compressed_offset: usize,
    pub codec: &'static str,
    pub state_words: [u32; 3],
    pub block_table_offset: usize,
    pub type_table_offset: usize,
    pub reference_sections: Vec<MetaSection>,
    pub header_words: [u16; 8],
    pub timestamps: [String; 2],
    pub body_form: u8,
    pub body_header: [u16; 7],
    pub sections: Vec<MetaSection>,
    pub terminal_id: [u8; 16],
    pub type_fields: Vec<[(u16, u32); 2]>,
}
#[derive(Clone)]
pub(crate) struct MetaSection {
    pub number: u8,
    pub count: usize,
    pub offset: usize,
    pub bytes: Vec<u8>,
    /// Start of every entry in `bytes` when the entries are not fixed-width
    /// (`SegmentTable::Legacy`); empty otherwise.
    pub entry_offsets: Vec<usize>,
}

/// Meta stream versions a caller admits. Versions 3 to 5 exist only in the
/// old container (`legacy_database`), whose drawing profiles select them;
/// every other reader keeps rejecting them.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum MetaVersions {
    Current,
    Legacy,
}
impl MetaVersions {
    fn admits(self, version: u16) -> bool {
        match self {
            Self::Current => META_STREAM_VERSIONS.contains(&version),
            Self::Legacy => LEGACY_META_STREAM_VERSIONS.contains(&version),
        }
    }
}

/// Entry grammar of Meta section 7, the table of referenced segments.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SegmentTable {
    /// Meta 6 to 8: 32 bytes, a segment and a revision identifier. The width
    /// is checked where an entry is addressed.
    Fixed,
    /// Old container: the same two identifiers, the identifier of the
    /// database that holds the segment, `texts` counted UTF-16 texts and,
    /// with `word`, a u32. Entries are framed here and never opened.
    Legacy { texts: usize, word: bool },
}

/// Bounded layouts selected by the caller's segment profile, never by retrying
/// a failed parse. Extra descriptors do not widen the low-byte record selector.
#[derive(Clone, Copy)]
pub(crate) struct MetaLayout {
    pub type_limit: usize,
    pub tagged_section9: bool,
    pub keep_wire_sections: bool,
    pub part31_meta6: bool,
    /// Drawing profiles of majors 5-14 only: a block table below Meta8 also
    /// lists layer markers, so `Limits::max_records` bounds its records, not
    /// its words.
    pub layered_blocks: bool,
    pub versions: MetaVersions,
    pub segment_table: SegmentTable,
}
impl MetaLayout {
    pub const STANDARD: Self = Self {
        type_limit: 256,
        tagged_section9: false,
        keep_wire_sections: false,
        part31_meta6: false,
        layered_blocks: false,
        versions: MetaVersions::Current,
        segment_table: SegmentTable::Fixed,
    };
    pub const DRAWING_DOC_DC: Self = Self {
        type_limit: 4096,
        tagged_section9: true,
        keep_wire_sections: false,
        part31_meta6: false,
        layered_blocks: false,
        versions: MetaVersions::Current,
        segment_table: SegmentTable::Fixed,
    };
    pub const DRAWING_SHEET_DC: Self = Self {
        type_limit: 256,
        tagged_section9: true,
        keep_wire_sections: false,
        part31_meta6: false,
        layered_blocks: false,
        versions: MetaVersions::Current,
        segment_table: SegmentTable::Fixed,
    };
    pub const PART31: Self = Self {
        type_limit: 256,
        tagged_section9: true,
        keep_wire_sections: true,
        part31_meta6: true,
        layered_blocks: false,
        versions: MetaVersions::Current,
        segment_table: SegmentTable::Fixed,
    };
}
/// Meta stream versions whose header grammar (8 words, name, id, 3 state words,
/// 2 timestamps, body form, zlib body) was observed: 8 (pinned fixtures), 7
/// (production drawings of majors 12-14, saved by Inventor 2008-2010) and 6
/// (production major11 drawings), which stores a fourth state word and a 32-bit
/// time value between its two timestamps. All three share the body grammar.
pub(crate) const META_STREAM_VERSIONS: &[u16] = &[6, 7, 8];
/// Meta stream versions of the old container, observed on production
/// drawings of majors 5-7 (version 3), 8 and 9 (version 4) and 10 (version 5).
/// They store the version 6 header. Their body differs in two tables: a row
/// of section 2 is 32 bytes in version 3 (it leads with the revision
/// identifier itself) and 20 bytes in version 4 (a revision index, like later
/// versions, and ten more bytes), and the entries of section 7 are not
/// fixed-width (`SegmentTable::Legacy`).
pub(crate) const LEGACY_META_STREAM_VERSIONS: &[u16] = &[3, 4, 5];

fn meta_version(r: &mut Reader<'_>, versions: MetaVersions) -> Result<u16> {
    let text = r.text()?;
    let version = r.u16()?;
    let expected = format!("RSe Meta Stream Version {version}");
    if text != expected || !versions.admits(version) {
        return Err(Error("unsupported RSe meta profile".into()));
    }
    Ok(version)
}

/// The Meta stream version, read before any decompression.
pub(crate) fn meta_stream_version(bytes: &[u8]) -> Result<u16> {
    meta_stream_version_of(bytes, MetaVersions::Current)
}

pub(crate) fn meta_stream_version_of(bytes: &[u8], versions: MetaVersions) -> Result<u16> {
    meta_version(&mut Reader::new(bytes), versions)
}

pub(crate) fn meta_identity(bytes: &[u8]) -> Result<([u8; 16], String)> {
    meta_identity_of(bytes, MetaVersions::Current)
}

pub(crate) fn meta_identity_of(bytes: &[u8], versions: MetaVersions) -> Result<([u8; 16], String)> {
    let mut r = Reader::new(bytes);
    meta_version(&mut r, versions)?;
    r.skip(16)?;
    let name = r.utf16()?;
    Ok((r.id()?, name))
}
pub(crate) fn meta(bytes: &[u8], limits: &Limits) -> Result<Meta> {
    meta_budgeted(bytes, limits, &mut { limits.max_inflated_bytes }, &mut {
        usize::MAX
    })
}

pub(crate) fn meta_budgeted(
    bytes: &[u8],
    limits: &Limits,
    expanded: &mut usize,
    work: &mut usize,
) -> Result<Meta> {
    meta_layout_budgeted(bytes, limits, expanded, work, MetaLayout::STANDARD)
}

pub(crate) fn meta_layout_budgeted(
    bytes: &[u8],
    limits: &Limits,
    expanded: &mut usize,
    work: &mut usize,
    layout: MetaLayout,
) -> Result<Meta> {
    let mut r = Reader::new(bytes);
    let version = meta_version(&mut r, layout.versions)?;
    let header_words = [
        r.u16()?,
        r.u16()?,
        r.u16()?,
        r.u16()?,
        r.u16()?,
        r.u16()?,
        r.u16()?,
        r.u16()?,
    ];
    let name = r.utf16()?;
    let id = r.id()?;
    let state_words = [r.u32()?, r.u32()?, r.u32()?];
    let timestamps = if version <= 6 {
        r.u32()?; // Fourth state word, retained in the opaque header.
        let first = r.text()?;
        r.u32()?; // 32-bit time value, retained in the opaque header.
        [first, r.text()?]
    } else {
        [r.text()?, r.text()?]
    };
    let body_form = r.u8()?;
    let compressed_offset = r.pos;
    let (body, codec) = inflate_budgeted(&bytes[r.pos..], limits.max_inflated_bytes, expanded)?;
    let mut r = Reader::new(&body);
    let body_header = [
        r.u16()?,
        r.u16()?,
        r.u16()?,
        r.u16()?,
        r.u16()?,
        r.u16()?,
        r.u16()?,
    ];
    let mut blocks = Vec::new();
    let mut types = Vec::new();
    let mut type_footer = 0;
    let mut block_table_offset = 0;
    let mut type_table_offset = 0;
    let mut reference_sections = Vec::new();
    let mut sections = Vec::new();
    let mut type_fields = Vec::new();
    let range_bytes = match version {
        3 => 32,
        4 => 20,
        _ => 10,
    };
    for (section, size) in [(1, 4), (2, range_bytes), (3, 28), (4, 28)] {
        let layered = section == 1 && layout.layered_blocks && version < 8;
        // A layered table's words are bounded by the inflated body; its
        // records are checked against max_records below.
        let n = r.count(if layered {
            limits.max_inflated_bytes / 4
        } else {
            limits.max_records
        })?;
        charge(work, n)?;
        if section == 4 && n > layout.type_limit {
            return Err(Error(format!(
                "RSe type table exceeds {}",
                layout.type_limit
            )));
        }
        let offset = r.pos;
        let payload = r.take(n * size)?;
        if layout.keep_wire_sections {
            sections.push(MetaSection {
                number: section,
                count: n,
                offset,
                bytes: payload.to_vec(),
                entry_offsets: Vec::new(),
            });
        }
        if section == 2 {
            reference_sections.push(MetaSection {
                number: 2,
                count: n,
                offset,
                bytes: payload.to_vec(),
                entry_offsets: Vec::new(),
            });
        }
        if section == 1 {
            block_table_offset = offset;
            blocks = payload
                .chunks_exact(4)
                .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
                .collect::<Vec<u32>>();
            if layered
                && blocks.iter().filter(|b| **b & 0x8000_0000 != 0).count() > limits.max_records
            {
                return Err(Error(format!(
                    "Meta6/7 record count exceeds {}",
                    limits.max_records
                )));
            }
        }
        if section == 4 {
            type_table_offset = offset;
            types = payload
                .chunks_exact(28)
                .map(|b| b[..16].try_into().unwrap())
                .collect();
            type_fields = payload
                .chunks_exact(28)
                .map(|b| {
                    [
                        (
                            u16::from_le_bytes(b[16..18].try_into().unwrap()),
                            u32::from_le_bytes(b[18..22].try_into().unwrap()),
                        ),
                        (
                            u16::from_le_bytes(b[22..24].try_into().unwrap()),
                            u32::from_le_bytes(b[24..28].try_into().unwrap()),
                        ),
                    ]
                })
                .collect();
            type_footer = r.pos;
        }
        if r.u32()? as usize != 4 + n * size {
            return Err(Error("RSe forward section span mismatch".into()));
        }
    }
    let mut end = body
        .len()
        .checked_sub(16)
        .ok_or_else(|| Error("truncated meta terminal id".into()))?;
    let mut payload_len = 72;
    for number in (5..=11).rev() {
        let start = end
            .checked_sub(payload_len + 8)
            .ok_or_else(|| Error("meta backward span underflow".into()))?;
        let mut tail = Reader::new(&body[start..end]);
        let previous = tail.u32()? as usize;
        let count = tail.u32()? as usize;
        let meta6_discriminator = number == 6 && layout.part31_meta6;
        if number != 5 && !meta6_discriminator && count > limits.max_records {
            return Err(Error(format!("meta section {number} count limit exceeded")));
        }
        if number != 5 && !meta6_discriminator {
            charge(work, count)?;
        }
        if previous < 4 {
            return Err(Error("invalid meta backward span".into()));
        }
        let size = match number {
            8 => Some(20),
            9 if !layout.tagged_section9 => Some(19),
            10 => Some(8),
            11 => Some(4),
            _ => None,
        };
        if let Some(size) = size {
            if count.checked_mul(size) != Some(payload_len) {
                return Err(Error("meta backward section length mismatch".into()));
            }
        }
        if number == 9 && layout.tagged_section9 {
            // DC section 9 is a tagged sequence, not a fixed-width table.
            // The original SampleBg's 30 bytes are 11 + 19, not 2 * 15.
            // Native 2027.1 controls also exercise 11, 19 and 11 + 11 + 19.
            let mut entries = Reader::new(&body[start + 8..end]);
            for _ in 0..count {
                entries.u16()?; // reference category, retained in the opaque span
                match entries.u8()? {
                    1 | 2 => entries.skip(16)?,
                    3 => entries.skip(8)?,
                    _ => return Err(Error("unsupported DC meta section 9 tag".into())),
                }
            }
            entries.finish()?;
        }
        if meta6_discriminator {
            part31_meta6(&body[start + 4..end], limits, work)?;
        }
        let mut entry_offsets = Vec::new();
        if let (7, SegmentTable::Legacy { texts, word }) = (number, layout.segment_table) {
            let mut entries = Reader::new(&body[start + 8..end]);
            for _ in 0..count {
                entry_offsets.push(entries.pos);
                entries.skip(48)?;
                for _ in 0..texts {
                    skip_utf16(&mut entries)?;
                }
                if word {
                    entries.u32()?;
                }
            }
            entries.finish()?;
        }
        if matches!(number, 7 | 8 | 10) {
            reference_sections.push(MetaSection {
                number,
                count,
                offset: start + 8,
                bytes: body[start + 8..end].to_vec(),
                entry_offsets: entry_offsets.clone(),
            });
        }
        if layout.keep_wire_sections {
            sections.push(MetaSection {
                number,
                count,
                offset: start + 8,
                bytes: body[start + 8..end].to_vec(),
                entry_offsets,
            });
        }
        end = start;
        payload_len = previous - 4;
    }
    if end != type_footer {
        return Err(Error("meta section chain does not join type footer".into()));
    }
    Ok(Meta {
        version,
        id,
        name,
        blocks,
        types,
        inflated_bytes: body.len(),
        compressed_offset,
        codec,
        state_words,
        block_table_offset,
        type_table_offset,
        reference_sections,
        header_words,
        timestamps,
        body_form,
        body_header,
        sections,
        terminal_id: body[body.len() - 16..].try_into().unwrap(),
        type_fields,
    })
}

/// RSe31 Meta6 starts with a bitmap discriminator, not an item count. The
/// three-byte empty terminator can share the u32 framing slot with an allocator
/// byte. Validate its grammar and budgets instead of exempting an opaque blob.
fn part31_meta6(bytes: &[u8], limits: &Limits, work: &mut usize) -> Result<()> {
    let mut r = Reader::new(bytes);
    let mut pages = 0usize;
    let mut previous_end = 0u32;
    loop {
        let kind = r.u8()?;
        if r.u16()? != 0 {
            return Err(Error("invalid Meta6 bitmap short".into()));
        }
        if kind == 0 {
            break;
        }
        pages += 1;
        if pages > 4096.min(limits.max_records) {
            return Err(Error("Meta6 bitmap page budget".into()));
        }
        charge(work, 1)?;
        let start = r.u32()?;
        if start % 256 != 0 || start < previous_end || start >= 65536 {
            return Err(Error("invalid Meta6 bitmap extent".into()));
        }
        previous_end = match kind {
            1 => {
                let occupied = r.u32()?;
                let mixed = r.u32()?;
                if mixed & !occupied != 0 {
                    return Err(Error("invalid Meta6 bitmap masks".into()));
                }
                for _ in 0..mixed.count_ones() {
                    if matches!(r.u8()?, 0 | 255) {
                        return Err(Error("noncanonical Meta6 bitmap byte".into()));
                    }
                }
                start + 256
            }
            2 => {
                if r.u16()? != 0 {
                    return Err(Error("invalid Meta6 range short".into()));
                }
                let end = r.u32()?;
                if end % 256 != 0 || end <= start || end > 65536 {
                    return Err(Error("invalid Meta6 range".into()));
                }
                end
            }
            _ => return Err(Error("unknown Meta6 bitmap discriminator".into())),
        };
    }
    if r.u32()? > 65536 {
        return Err(Error("Meta6 allocator budget".into()));
    }
    let count = r.u16()? as usize;
    if count > 64.min(limits.max_records) {
        return Err(Error("Meta6 context budget".into()));
    }
    charge(work, count)?;
    let mut previous = None;
    for _ in 0..count {
        r.id()?;
        let index = r.u32()?;
        if previous.is_some_and(|p| index <= p) {
            return Err(Error("unordered Meta6 contexts".into()));
        }
        previous = Some(index);
    }
    let count = r.u16()? as usize;
    if count > 4096.min(limits.max_records) {
        return Err(Error("Meta6 terminal budget".into()));
    }
    charge(work, count)?;
    r.skip(count * 6)?;
    r.finish()
}

pub(crate) struct NamedReference {
    pub name: String,
    pub value: u32,
    pub start: usize,
    pub end: usize,
}

fn extended_trailer(
    r: &mut Reader<'_>,
    work: &mut usize,
    keep: bool,
) -> Result<Vec<NamedReference>> {
    let mut references = Vec::new();
    if r.u8()? == 0 {
        return Ok(references);
    }
    let count = r.u32()?;
    if count & 0x8000_0000 != 0 {
        return Ok(references);
    }
    if count > 65536 {
        return Err(Error("trailer property limit".into()));
    }
    charge(work, count as usize)?;
    for _ in 0..count {
        r.text()?;
        match r.u32()? {
            1 => r.skip(3)?,
            3 | 7 => r.skip(4)?,
            8 | 10 => r.skip(6)?,
            11 => r.skip(10)?,
            14 => {
                r.skip(2)?;
                let n = r.count(64 * 1024 * 1024)?;
                r.skip(n)?;
            }
            tag => return Err(Error(format!("unsupported trailer property type {tag}"))),
        }
    }
    if r.u16()? != 6 || r.u16()? != 0x3000 {
        return Err(Error("invalid trailer reference marker".into()));
    }
    let count = r.count(65536)?;
    charge(work, count)?;
    if count > 0 {
        r.skip(8)?;
        for _ in 0..count {
            let start = r.pos;
            let name = r.text()?;
            let value = r.u32()?;
            if keep {
                references.push(NamedReference {
                    name,
                    value,
                    start,
                    end: r.pos,
                });
            }
        }
    }
    Ok(references)
}

pub(crate) struct Record {
    /// Address used by stored references: the block slot (Meta8) or the dense
    /// record index (Meta6/7, whose block table also holds layer markers).
    pub ordinal: usize,
    /// Block slot of the record's length word.
    pub block: usize,
    /// Meta6/7 layer markers listed after the length word, in section pre-order.
    pub layers: Vec<u32>,
    pub kind: [u8; 16],
    pub selector: u32,
    pub start: usize,
    pub end: usize,
    pub frame_end: usize,
    pub references: Vec<NamedReference>,
}

pub(crate) struct RecordTable {
    pub records: Vec<Record>,
    pub terminal_offset: usize,
    pub opaque_start: usize,
}

pub(crate) fn records(data: &[u8], meta: &Meta, major: u8) -> Result<Vec<Record>> {
    Ok(record_table(data, meta, major, &mut { usize::MAX }, false)?.records)
}

pub(crate) fn record_table(
    data: &[u8],
    meta: &Meta,
    major: u8,
    work: &mut usize,
    keep_references: bool,
) -> Result<RecordTable> {
    framed_records(data, meta, major, work, keep_references, false)
}

/// Framing below Meta8, admitted only by drawing profiles that expect it. Production
/// drawings saved through Inventor 2010 end every class layer and nested
/// section of a record with a u32 marker holding the section's byte length;
/// the block table lists the same values after the record's length word, in
/// section pre-order. Those words are not record slots: stored references
/// count records only. A marker must fit inside its record; the field decoder
/// later checks each one at its position.
pub(crate) fn layered_record_table(
    data: &[u8],
    meta: &Meta,
    major: u8,
    work: &mut usize,
    keep_references: bool,
) -> Result<RecordTable> {
    if meta.version >= 8 {
        return Err(Error(
            "layered records require a Meta6/7 block table".into(),
        ));
    }
    framed_records(data, meta, major, work, keep_references, true)
}

fn framed_records(
    data: &[u8],
    meta: &Meta,
    major: u8,
    work: &mut usize,
    keep_references: bool,
    layered: bool,
) -> Result<RecordTable> {
    // Every record is charged here and in its Meta block slot. Meta6/7 layer
    // markers were already charged once when the block table was read.
    charge(
        work,
        if layered {
            meta.blocks
                .iter()
                .filter(|b| **b & 0x8000_0000 != 0)
                .count()
        } else {
            meta.blocks.len()
        },
    )?;
    let mut r = Reader::new(data);
    let mut records: Vec<Record> = Vec::new();
    for (index, block) in meta.blocks.iter().enumerate() {
        if block & 0x8000_0000 == 0 {
            if layered {
                let owner = records
                    .last_mut()
                    .ok_or_else(|| Error("Meta6/7 layer marker without a record".into()))?;
                if *block as usize + 4 > owner.end - owner.start {
                    return Err(Error("Meta6/7 layer marker exceeds its record".into()));
                }
                owner.layers.push(*block);
            }
            continue;
        }
        let ordinal = if layered { records.len() } else { index };
        let selector = r.u32()?;
        let kind = *meta
            .types
            .get(selector as u8 as usize)
            .ok_or_else(|| Error("absent RSe type index".into()))?;
        let len = (block & 0x7fff_ffff) as usize;
        let start = r.pos;
        r.skip(len)?;
        let end = r.pos;
        let trailing = r.u32()? as usize;
        if trailing != 0 && trailing != len {
            return Err(Error("RSe trailing record length mismatch".into()));
        }
        let references = if major > 18 {
            extended_trailer(&mut r, work, keep_references)?
        } else {
            Vec::new()
        };
        records.push(Record {
            ordinal,
            block: index,
            layers: Vec::new(),
            kind,
            selector,
            start,
            end,
            frame_end: r.pos,
            references,
        });
    }
    let terminal_offset = r.pos;
    if r.u32()? != u32::MAX {
        return Err(Error("missing RSe bulk terminal marker".into()));
    }
    Ok(RecordTable {
        records,
        terminal_offset,
        opaque_start: r.pos,
    })
}
#[cfg(test)]
mod meta_version_tests {
    use super::*;
    fn header(text: &str, version: u16) -> Vec<u8> {
        let mut bytes = (text.len() as u32).to_le_bytes().to_vec();
        bytes.extend(text.as_bytes());
        bytes.extend(version.to_le_bytes());
        bytes
    }
    #[test]
    fn meta_version_admits_observed_versions_only() {
        for version in [6u16, 7, 8] {
            let bytes = header(&format!("RSe Meta Stream Version {version}"), version);
            let mut r = Reader::new(&bytes);
            assert_eq!(
                meta_version(&mut r, MetaVersions::Current).unwrap(),
                version
            );
            assert_eq!(r.pos, bytes.len());
            // The old container admits none of them.
            assert!(meta_version(&mut Reader::new(&bytes), MetaVersions::Legacy).is_err());
            assert!(meta_stream_version_of(&bytes, MetaVersions::Legacy).is_err());
        }
        for (text, version) in [
            ("RSe Meta Stream Version 5", 5u16),
            ("RSe Meta Stream Version 9", 9),
            ("RSe Meta Stream Version 8", 7),
            ("RSe Meta Stream Version 7", 8),
            ("RSe Meta Stream", 8),
        ] {
            let bytes = header(text, version);
            assert!(
                meta_version(&mut Reader::new(&bytes), MetaVersions::Current).is_err(),
                "{text} / {version}"
            );
        }
    }
    #[test]
    fn old_container_versions_are_admitted_only_on_request() {
        for version in [3u16, 4, 5] {
            let bytes = header(&format!("RSe Meta Stream Version {version}"), version);
            let mut r = Reader::new(&bytes);
            assert_eq!(meta_version(&mut r, MetaVersions::Legacy).unwrap(), version);
            assert_eq!(r.pos, bytes.len());
            // Parts, assemblies and schema 29-31 drawings keep rejecting them.
            assert!(meta_stream_version(&bytes).is_err());
            assert!(meta_identity(&bytes).is_err());
            assert!(meta(&bytes, &Limits::default()).is_err());
        }
        for (text, version) in [
            ("RSe Meta Stream Version 2", 2u16),
            ("RSe Meta Stream Version 3", 4),
            ("RSe Meta Stream Version 5", 3),
        ] {
            let bytes = header(text, version);
            assert!(
                meta_version(&mut Reader::new(&bytes), MetaVersions::Legacy).is_err(),
                "{text} / {version}"
            );
        }
    }
}

#[cfg(test)]
mod meta6_tests {
    use super::*;
    #[test]
    fn empty_bitmap_discriminator_and_bounded_grammar() {
        let mut bytes = vec![0, 0, 0];
        bytes.extend(413u32.to_le_bytes());
        bytes.extend(0u16.to_le_bytes());
        bytes.extend(0u16.to_le_bytes());
        assert!(
            u32::from_le_bytes(bytes[..4].try_into().unwrap())
                > Limits::default().max_records as u32
        );
        assert!(part31_meta6(&bytes, &Limits::default(), &mut 100).is_ok());
        for n in 0..bytes.len() {
            assert!(part31_meta6(&bytes[..n], &Limits::default(), &mut 100).is_err());
        }
        let mut bad = bytes.clone();
        bad.push(0);
        assert!(part31_meta6(&bad, &Limits::default(), &mut 100).is_err());
        let mut bad = bytes.clone();
        bad[1] = 1;
        assert!(part31_meta6(&bad, &Limits::default(), &mut 100).is_err());
        let mut bad = bytes.clone();
        bad[3..7].copy_from_slice(&65537u32.to_le_bytes());
        assert!(part31_meta6(&bad, &Limits::default(), &mut 100).is_err());
        let mut bad = bytes;
        bad[7..9].copy_from_slice(&65u16.to_le_bytes());
        assert!(part31_meta6(&bad, &Limits::default(), &mut 100).is_err());
    }
}
