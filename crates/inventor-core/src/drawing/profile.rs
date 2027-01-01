//! Observed framing profile, not a qualified drawing semantic profile.
use crate::{Error, Result};

/// Independently observed wire choices. Compression does not identify the
/// document, font, reference, or bitmap layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BitmapLayout {
    Rgba,
    Monochrome,
}
#[derive(Clone, Copy)]
pub(super) struct Profile {
    pub major: u8,
    pub zstd: bool,
    pub document_prefix: usize,
    /// Counted texts after the name of a sheet definition (none through
    /// major24, where one uninterpreted word follows the name).
    pub link_texts: usize,
    pub reference_flags: u32,
    pub compact_references: bool,
    pub legacy_fonts: bool,
    pub layer_prefix: usize,
    pub empty_attributes: bool,
    /// Majors 15-22 store 16-bit view flags, a 16-bit word between the two
    /// view reference lists and this many unresolved trailing bytes.
    pub legacy_view_tail: Option<usize>,
    pub view_extra_references: bool,
    pub view_suffix_guid: bool,
    pub bitmap: Option<BitmapLayout>,
    pub legacy_records: bool,
    /// Majors 5-14 (Meta stream versions 3 to 7) end each class layer and
    /// nested section of a record with an inline u32 length marker.
    pub layered: bool,
}
impl Profile {
    /// Framing observed only on production drawings (no pinned fixture).
    /// Candidates admit prefix fallbacks that pinned profiles keep rejecting.
    pub fn candidate(self) -> bool {
        matches!(self.major, 5..=22 | 25 | 27 | 30)
    }
    /// Meta stream version observed with this profile.
    pub fn meta_version(self) -> u16 {
        match self.major {
            5..=7 => 3,
            8 | 9 => 4,
            10 => 5,
            11 => 6,
            12..=14 => 7,
            _ => 8,
        }
    }
    /// Majors 5-10 were observed only in the old container (RSeDb schemas 12
    /// to 26), whose Meta streams are versions 3 to 5.
    pub fn old_container(self) -> bool {
        self.major <= 10
    }
    /// Envelope byte of the B stream, before its codec byte.
    pub fn bulk_envelope(self) -> u8 {
        if self.major <= 8 {
            3
        } else {
            4
        }
    }
    /// Byte spans of the 36 bytes between the document's first reference list
    /// and its sheet list. Meta6/7 end a layer after each; production major11/12
    /// drawings place the first boundary four bytes later than major13/14.
    pub fn document_spans(self) -> [usize; 3] {
        match self.major {
            // Production major6-9 drawings end the third span four bytes
            // earlier.
            6..=9 => [16, 4, 12],
            ..=12 => [16, 4, 16],
            _ => [12, 8, 16],
        }
    }
    /// Majors 5-10 (Inventor 5 to 10, Meta stream versions 3 to 5) are framed
    /// like major11. Typed layouts are established for majors 6-10 only, as
    /// the major11 layouts with the differences of the methods below; every
    /// one was observed on production drawings (no pinned fixture).
    pub fn typed(self) -> bool {
        self.major != 5
    }
    /// Sheet placements of majors 6-8 have no branch byte between the display
    /// reference and the definition reference.
    pub fn placement_branch(self) -> bool {
        self.major > 8
    }
    /// View placements of majors 7-10 end after the style word, without the
    /// bounds of the saved view cache. Major6 follows its neighbour: no
    /// drawing of that generation with a view placement was observed.
    pub fn view_bounds(self) -> bool {
        self.major > 10
    }
    /// Unresolved bytes between the two floats of a point marker and the
    /// marker that ends its layer: none (majors 6-8), one (9-11) or two.
    pub fn marker_suffix(self) -> usize {
        match self.major {
            ..=8 => 0,
            9..=11 => 1,
            _ => 2,
        }
    }
    /// Stroke override tail: the floats that end the stroke section and the
    /// words after it. Majors 6 and 7 store one and one, major8 two and one.
    pub fn stroke_tail(self) -> (usize, usize) {
        match self.major {
            ..=7 => (1, 1),
            8 => (2, 1),
            _ => (3, 2),
        }
    }
    /// Saved triangle batches of majors 6-10 end with two words that are not
    /// always zero; later majors store zeros.
    pub fn triangle_tail_zero(self) -> bool {
        self.major > 10
    }
    /// Attribute lists of majors 6-8 keep empty slots (zero entries).
    pub fn empty_attribute_slots(self) -> bool {
        self.major < 9
    }
    /// The mask of the stroke override that carries an object's own width and
    /// line type. Majors 6-8 have no layer table and store both in a mask-1
    /// override; later majors are read from mask 8 only.
    pub fn stroke_mask(self) -> u32 {
        if self.major < 9 {
            1
        } else {
            8
        }
    }
    /// Major9 layer definitions store 20 more bytes before the name and nest
    /// the name and the following word as a section.
    pub fn layer_name_section(self) -> bool {
        self.major == 9
    }
    /// Production major11/12 text records end after the style index, without
    /// the zero byte later majors store.
    pub fn text_suffix(self) -> bool {
        self.major > 12
    }
    /// Production major11 drawings omit the trailing zero byte of point lists
    /// and the flags byte of layer bindings, keep one of the three layer flag
    /// bytes, and end a font entry with one float instead of two floats and
    /// three flag bytes.
    pub fn point_list_suffix(self) -> bool {
        self.major > 11
    }
    pub fn layer_binding_flags(self) -> bool {
        self.major > 11
    }
    pub fn layer_flags(self) -> usize {
        if self.major <= 11 {
            1
        } else {
            3
        }
    }
    /// Font entry tail: floats, then unresolved flag bytes.
    pub fn font_tail(self) -> (usize, usize) {
        match self.major {
            ..=11 => (1, 0),
            _ if self.legacy_fonts => (2, 3),
            _ => (3, 0),
        }
    }
    pub fn triangle_flags(self) -> Option<u32> {
        match self.major {
            6..=14 | 25 | 26 => Some(0),
            27..=30 => Some(8),
            _ => None,
        }
    }
    pub fn extended_record(self, type_id: &str) -> bool {
        self.legacy_records
            // Production major30 drawings frame all of them with the same
            // layouts.
            || (matches!(self.major, 25 | 26 | 30)
                && matches!(
                    type_id,
                    "afd5ceeb-11d1-e071-0008-87a406e5dc09"
                        | "d3a55702-11d1-ebbb-62ae-0297584063da"
                        | "69c12b31-11d2-1c34-6000-1c9feb49cdb0"
                        | "6589a70e-11d1-a4a7-6000-2fa5602d6bb0"
                        | "4e52b139-11d1-d3ba-6000-46bead9287b0"
                        | "05a6bf7b-45c2-fb50-9998-0ab04f9c8c86"
                ))
            || (matches!(self.major, 27 | 28)
                && matches!(
                    type_id,
                    "d3a55702-11d1-ebbb-62ae-0297584063da"
                        | "afd5ceeb-11d1-e071-0008-87a406e5dc09"
                        | "69c12b31-11d2-1c34-6000-1c9feb49cdb0"
                        | "4e52b139-11d1-d3ba-6000-46bead9287b0"
                ))
    }
    pub fn fields_name(self) -> &'static str {
        match self.major {
            5 => "idw-major5-typed-fields-candidate",
            6 => "idw-major6-typed-fields-candidate",
            7 => "idw-major7-typed-fields-candidate",
            8 => "idw-major8-typed-fields-candidate",
            9 => "idw-major9-typed-fields-candidate",
            10 => "idw-major10-typed-fields-candidate",
            11 => "idw-major11-typed-fields-candidate",
            12 => "idw-major12-typed-fields-candidate",
            13 => "idw-major13-typed-fields-candidate",
            14 => "idw-major14-typed-fields-candidate",
            15 => "idw-major15-typed-fields-candidate",
            16 => "idw-major16-typed-fields-candidate",
            17 => "idw-major17-typed-fields-candidate",
            18 => "idw-major18-typed-fields-candidate",
            19 => "idw-major19-typed-fields-candidate",
            20 => "idw-major20-typed-fields-candidate",
            21 => "idw-major21-typed-fields-candidate",
            22 => "idw-major22-typed-fields-candidate",
            23 => "idw-major23-typed-fields-v1",
            24 => "idw-major24-typed-fields-v1",
            25 => "idw-major25-typed-fields-candidate",
            26 => "idw-major26-typed-fields-v1",
            27 => "idw-major27-typed-fields-candidate",
            28 => "idw-major28-typed-fields-v1",
            29 => "idw-major29-typed-fields-v1",
            30 => "idw-major30-typed-fields-candidate",
            31 => "idw-major31-typed-fields-v1",
            _ => unreachable!("profiles are constructed only by get"),
        }
    }
}
pub(super) fn get(major: u8) -> Option<Profile> {
    let mut p = Profile {
        major,
        zstd: false,
        document_prefix: 30,
        link_texts: 0,
        reference_flags: 0,
        compact_references: true,
        legacy_fonts: true,
        layer_prefix: 19,
        empty_attributes: true,
        legacy_view_tail: None,
        view_extra_references: false,
        view_suffix_guid: false,
        bitmap: Some(BitmapLayout::Rgba),
        legacy_records: true,
        layered: false,
    };
    match major {
        23 => (),
        // Candidates observed on production drawings of majors 11-14
        // (Inventor 11 and 2008-2010, Meta stream versions 6 and 7): the major15
        // layouts with inline layer markers. Their view placements end with
        // one unresolved byte (majors 12-14) or none (major11).
        //
        // Majors 5-10 (old container, Meta stream versions 3 to 5) are framed
        // the same way. Majors 6-10 take the typed layouts of major11 with
        // the differences of the methods above; major5 is framed only
        // (`typed`).
        5..=14 => {
            p.legacy_view_tail = Some(usize::from(major > 11));
            p.layered = true;
        }
        // Candidate profiles observed on production drawings (no native
        // captures yet): framed like their nearest observed neighbour. Their
        // view placements keep an older layout; major15 ends it with one
        // unresolved byte, majors 16-22 with two.
        15..=22 => p.legacy_view_tail = Some(if major == 15 { 1 } else { 2 }),
        24 => {
            p.layer_prefix = 21;
            // Production major24 drawings store the major23 view placement
            // and RGBA view cache layouts, and the major23 layouts of the
            // extended records (B-spline, ellipse, sketch placements and table
            // display), so `legacy_records` stays set. No fixture pins them:
            // the regression input of this profile has no view.
        }
        // Production major25 drawings (candidate) use the major26 layouts,
        // except that their view placements have no suffix GUID.
        25 | 26 => {
            p.link_texts = 2;
            p.legacy_fonts = false;
            p.layer_prefix = 21;
            p.view_suffix_guid = major == 26;
            p.bitmap = Some(BitmapLayout::Rgba);
            p.legacy_records = false;
        }
        27..=31 => {
            p.zstd = major >= 30;
            // Production major27 drawings keep the 30-byte document prefix of
            // major26 while their SM layouts follow major28.
            p.document_prefix = if major == 27 { 30 } else { 34 };
            p.link_texts = 2;
            p.reference_flags = 0x10;
            p.compact_references = major <= 28;
            p.legacy_fonts = false;
            p.layer_prefix = 21;
            p.empty_attributes = major != 31;
            // Only major31 view placements carry a third reference list.
            // Production major30 drawings store the major28/29 view layout
            // (two lists, then the view name).
            p.view_extra_references = major == 31;
            p.view_suffix_guid = true;
            p.bitmap = if major <= 28 {
                Some(BitmapLayout::Rgba)
            } else if major >= 30 {
                Some(BitmapLayout::Monochrome)
            } else {
                None
            };
            p.legacy_records = false;
        }
        _ => return None,
    }
    Some(p)
}

pub(super) fn name(major: u8) -> &'static str {
    match major {
        5 => "idw-rse12-meta3-major5-zlib-framing-candidate",
        6 => "idw-rse16-meta3-major6-zlib-framing-candidate",
        7 => "idw-rse16-meta3-major7-zlib-framing-candidate",
        8 => "idw-rse21-meta4-major8-zlib-framing-candidate",
        9 => "idw-rse26-meta4-major9-zlib-framing-candidate",
        10 => "idw-rse26-meta5-major10-zlib-framing-candidate",
        11 => "idw-rse29-meta6-major11-zlib-framing-candidate",
        12 => "idw-rse30-meta7-major12-zlib-framing-candidate",
        13 => "idw-rse30-meta7-major13-zlib-framing-candidate",
        14 => "idw-rse31-meta7-major14-zlib-framing-candidate",
        15 => "idw-rse31-meta8-major15-zlib-framing-candidate",
        16 => "idw-rse31-meta8-major16-zlib-framing-candidate",
        17 => "idw-rse31-meta8-major17-zlib-framing-candidate",
        18 => "idw-rse31-meta8-major18-zlib-framing-candidate",
        19 => "idw-rse31-meta8-major19-zlib-framing-candidate",
        20 => "idw-rse31-meta8-major20-zlib-framing-candidate",
        21 => "idw-rse31-meta8-major21-zlib-framing-candidate",
        22 => "idw-rse31-meta8-major22-zlib-framing-candidate",
        25 => "idw-rse31-meta8-major25-zlib-framing-candidate",
        27 => "idw-rse31-meta8-major27-zlib-framing-candidate",
        30 => "idw-rse31-meta8-major30-zstd-framing-candidate",
        23 => "idw-rse31-meta8-major23-zlib-framing-v1",
        24 => "idw-rse31-meta8-major24-zlib-framing-v1",
        26 => "idw-rse31-meta8-major26-zlib-framing-v1",
        28 => "idw-rse31-meta8-major28-zlib-framing-v1",
        29 => "idw-rse31-meta8-major29-zlib-framing-v1",
        31 => "idw-rse31-meta8-major31-zstd-framing-v3",
        _ => "unsupported",
    }
}
pub(super) fn meta_layout(kind: &str, major: u8) -> crate::rse::MetaLayout {
    let layout = match kind {
        "DlDocDcSegmentType" => crate::rse::MetaLayout::DRAWING_DOC_DC,
        "DlSheetDcSegmentType" => crate::rse::MetaLayout::DRAWING_SHEET_DC,
        // Production major30 App (layer table) segments carry the schema-31
        // part-style Meta6 discriminator observed on IPT files.
        "AppSegmentType" if major >= 30 => crate::rse::MetaLayout::PART31,
        _ => crate::rse::MetaLayout::STANDARD,
    };
    let profile = get(major);
    let old_container = profile.is_some_and(|p| p.old_container());
    crate::rse::MetaLayout {
        layered_blocks: profile.is_some_and(|p| p.layered),
        versions: if old_container {
            crate::rse::MetaVersions::Legacy
        } else {
            crate::rse::MetaVersions::Current
        },
        // Section 7 entries of the old container end with five counted texts
        // (major5, RSeDb schema 12) or six and a word (majors 6-10).
        segment_table: match major {
            5 => crate::rse::SegmentTable::Legacy {
                texts: 5,
                word: false,
            },
            _ if old_container => crate::rse::SegmentTable::Legacy {
                texts: 6,
                word: true,
            },
            _ => crate::rse::SegmentTable::Fixed,
        },
        ..layout
    }
}
pub(super) const BULK_HEADER: [u8; 18] = [
    0x9e, 0xc2, 0x2b, 0xa4, 0xd4, 0x11, 0xe8, 0x01, 0x60, 0x00, 0x2d, 0xb3, 0xee, 0x29, 0xfb, 0xb0,
    0x04, 0x02,
];

pub(super) fn admits(kind: &str, major: u8) -> bool {
    get(major).is_some()
        && (matches!(major, 24 | 25 | 31) || kind != "FBAttributeSegment")
        && matches!(
            kind,
            "DlDocDcSegmentType"
                | "DlBRxSegmentType"
                | "DlDirectorySegmentType"
                | "AppSegmentType"
                | "FBAttributeSegment"
                | "DlSheetDcSegmentType"
                | "DlSheetSmSegmentType"
                | "DlSheetDlSegmentType"
        )
}

#[cfg(feature = "fuzzing")]
pub(super) fn bulk(bytes: &[u8]) -> Result<&[u8]> {
    let major = match bytes.get(..18) {
        Some(header) if header == BULK_HEADER => 31,
        Some(header) if header[..17] == BULK_HEADER[..17] && header[17] == 1 => 23,
        _ => return Err(Error("unsupported drawing B-stream envelope".into())),
    };
    bulk_for_major(bytes, major)
}

pub(super) fn bulk_for_major(bytes: &[u8], major: u8) -> Result<&[u8]> {
    let mut header = BULK_HEADER;
    let profile = get(major).ok_or_else(|| Error("unsupported drawing B-stream major".into()))?;
    header[16] = profile.bulk_envelope();
    header[17] = if profile.zstd { 2 } else { 1 };
    if !bytes.starts_with(&header) {
        return Err(Error(format!(
            "unsupported drawing B-stream header for major {major}"
        )));
    }
    let compressed = &bytes[BULK_HEADER.len()..];
    let valid_codec = if profile.zstd {
        compressed.starts_with(&[0x28, 0xb5, 0x2f, 0xfd])
    } else {
        compressed.len() >= 2
            && compressed[0] == 0x78
            && compressed[1] & 0x20 == 0
            && u16::from_be_bytes([compressed[0], compressed[1]]).is_multiple_of(31)
    };
    if !valid_codec {
        return Err(Error(format!(
            "unsupported drawing B-stream codec for major {major}"
        )));
    }
    Ok(compressed)
}
