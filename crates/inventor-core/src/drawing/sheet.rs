use super::fields::Fields;
use crate::{Error, Result};

// Observed on annotation endpoints and table corners. Keep its position and
// flags inspectable, but do not infer a printed point or a nonprinting grip.
pub(super) fn point_marker(f: &mut Fields<'_, '_>) -> Result<()> {
    f.word("header_flags")?;
    f.short("object_id")?;
    f.layer()?;
    f.word("marker_flags_unresolved")?;
    f.word("attribute_reference")?;
    f.r.skip(4)?;
    f.word("owner_reference")?;
    f.r.skip(4)?;
    f.layer()?;
    f.doubles("marker_position", 3)?;
    if f.profile.layered {
        // Meta6/7 end a layer nine (major11) or ten bytes into the trailing
        // bytes, so their Meta8 split (three floats and a short) is not
        // assumed here. Majors 6-8 end it after the two floats.
        f.floats("marker_parameters_unresolved", 2)?;
        match f.profile.marker_suffix() {
            0 => (),
            1 => f.byte("marker_suffix_unresolved")?,
            _ => f.short("marker_suffix_unresolved")?,
        }
        f.layer()?;
        f.word("marker_layer_tail_unresolved")?;
    } else {
        f.floats("marker_parameters_unresolved", 3)?;
        f.short("marker_suffix_unresolved")?;
    }
    f.r.finish()
}

// Meta6/7 (majors 11-14) end the object key, the following eight bytes and,
// after the name, three more spans with layer markers; Meta8 has none.
fn document_prefix(f: &mut Fields<'_, '_>) -> Result<()> {
    f.r.skip(6)?;
    f.layer()?;
    f.r.skip(8)?;
    f.layer()?;
    f.r.skip(f.profile.document_prefix - 14)
}

pub(super) fn document(f: &mut Fields<'_, '_>) -> Result<()> {
    document_prefix(f)?;
    f.text("document_name")?;
    f.references("preceding_references_unresolved")?;
    for span in f.profile.document_spans() {
        f.r.skip(span)?;
        f.layer()?;
    }
    f.references("sheet_references_candidate")?;
    // Deliberately a prefix observation: the document's remaining collections
    // and active-state selection are still covered by the opaque payload span.
    Ok(())
}

pub(super) fn name(f: &mut Fields<'_, '_>) -> Result<()> {
    document_prefix(f)?;
    f.text("name")?;
    // Prefix observation, like the document name. The following collections
    // vary with sheet contents and remain covered by the opaque payload span.
    Ok(())
}

pub(super) fn links(f: &mut Fields<'_, '_>) -> Result<()> {
    // Full object key used by the SM definition reference, not a record ordinal.
    f.word("header_flags")?;
    f.short("object_id")?;
    f.layer()?;
    for span in [8, 8, 4, 0] {
        f.r.skip(span)?;
        f.layer()?;
    }
    f.r.skip(f.profile.document_prefix - 26)?;
    f.references("references_unresolved")?;
    f.layer()?;
    f.r.skip(5)?;
    f.layer()?;
    f.r.skip(1)?;
    f.layer()?;
    f.r.skip(5)?;
    for name in ["dc_segment_name", "dl_segment_name", "sm_segment_name"] {
        f.text(name)?;
    }
    // No name-based owner resolution. The remaining state/units are not decoded.
    f.r.skip(28)?;
    f.references("sheet_table_references_unresolved")?;
    f.r.skip(8)?;
    f.references("sheet_auxiliary_references_unresolved")?;
    // This separate collection has a different tag; only the empty layout is
    // observed. Reject populated variants until their element grammar is known.
    f.require(0x30000006)?;
    f.require(0)?;
    f.r.skip(8)?;
    f.references("sheet_content_references_unresolved")?;
    f.r.skip(92)?;
    f.text("name")?;
    if f.profile.link_texts == 0 {
        // Through major24 one word follows the name. It is zero in every
        // observed input and is not interpreted.
        f.r.skip(4)?;
    }
    // From major25 two counted texts follow the name. The pinned inputs store
    // them empty (their counts are the zero words read here before);
    // production drawings fill either one. What they name is not established,
    // so they stay unresolved fields.
    for name in [
        "sheet_link_text_unresolved",
        "sheet_link_second_text_unresolved",
    ]
    .into_iter()
    .take(f.profile.link_texts)
    {
        f.text(name)?;
    }
    let extra = f.r.bytes.len().saturating_sub(f.r.pos);
    if f.profile.major >= 29 && (1..=16).contains(&extra) {
        // Bytes that are not one of the counted texts. Keep them visible as
        // an unresolved field rather than discarding the sheet.
        let start = f.r.pos;
        let tail = f.r.take(extra)?.to_vec();
        f.add(
            "sheet_link_tail_unresolved",
            start,
            super::FieldValue::U32(tail.iter().map(|b| u32::from(*b)).collect()),
        );
    }
    f.r.finish()
}

pub(super) fn space(f: &mut Fields<'_, '_>) -> Result<()> {
    placement(f)?;
    if f.r.u8()? != 1 {
        return Err(Error("unknown drawing space branch".into()));
    }
    f.layer()?;
    f.require(2)?;
    f.doubles("origin_and_extent_candidate", 4)?;
    f.r.finish()
}

pub(super) fn placement(f: &mut Fields<'_, '_>) -> Result<()> {
    f.r.skip(6)?;
    f.layer()?;
    f.r.skip(9)?;
    f.layer()?;
    f.references("references_unresolved")?;
    f.layer()?;
    f.word("display_reference")?;
    f.layer()?;
    // Majors 6-8 close the same empty layer without the branch byte.
    if f.profile.placement_branch() && f.r.u8()? != 1 {
        return Err(Error("unknown drawing placement branch".into()));
    }
    f.layer()?;
    f.word("definition_reference")?;
    f.compact()
}

pub(super) fn sketch_placement(f: &mut Fields<'_, '_>) -> Result<()> {
    placement(f)?;
    if f.r.u8()? != 1 {
        return Err(Error("unknown sheet sketch suffix".into()));
    }
    f.layer()?;
    f.word("sketch_suffix_reference_unresolved")?;
    f.r.finish()
}

// Saved border instance observed in major24/26/28 captures; production
// drawings of the candidate majors 11-22, 25, 27 and 30 store the same layout.
// Both trailing references are retained; neither establishes document state or
// ownership.
pub(super) fn border_placement(f: &mut Fields<'_, '_>) -> Result<()> {
    placement(f)?;
    if f.r.u8()? != 1 {
        return Err(Error("unknown drawing border suffix".into()));
    }
    f.layer()?;
    f.word("border_suffix_reference_unresolved")?;
    f.layer()?;
    f.word("border_other_reference_unresolved")?;
    f.r.finish()
}

fn local_display_prefix(f: &mut Fields<'_, '_>) -> Result<()> {
    f.r.skip(6)?;
    f.layer()?;
    f.r.skip(9)?;
    f.layer()?;
    f.references("references_unresolved")?;
    f.layer()?;
    f.word("display_reference")?;
    f.layer()?;
    f.word("definition_reference")?;
    if f.r.u8()? != 1 {
        return Err(Error("unknown local annotation display branch".into()));
    }
    // Meta6/7 also close an empty layer here.
    f.layer()?;
    f.layer()
}

pub(super) fn local_display(f: &mut Fields<'_, '_>) -> Result<()> {
    local_display_prefix(f)?;
    f.r.finish()
}

pub(super) fn leader_display(f: &mut Fields<'_, '_>) -> Result<()> {
    local_display_prefix(f)?;
    f.word("leader_suffix_reference_unresolved")?;
    f.r.finish()
}

pub(super) fn table_display(f: &mut Fields<'_, '_>) -> Result<()> {
    placement(f)?;
    if f.r.u8()? != 1 {
        return Err(Error("unknown table display suffix".into()));
    }
    f.layer()?;
    f.word("table_suffix_reference_unresolved")?;
    f.r.finish()
}

/// Production major8-10 drawings store two more words after the suffix
/// reference of this transformed display.
pub(super) fn early_table_display(f: &mut Fields<'_, '_>) -> Result<()> {
    placement(f)?;
    if f.r.u8()? != 1 {
        return Err(Error("unknown table display suffix".into()));
    }
    f.layer()?;
    f.word("table_suffix_reference_unresolved")?;
    f.word("table_suffix_second_unresolved")?;
    f.word("table_suffix_third_unresolved")?;
    f.r.finish()
}

pub(super) fn image(f: &mut Fields<'_, '_>) -> Result<()> {
    f.r.skip(15)?;
    f.doubles("image_height_width", 2)?;
    f.word("image_handle")?;
    f.compact()?;
    f.word("image_color")?;
    f.byte("image_format")?;
    f.word("image_reference")?;
    f.r.finish()
}

// The observed view cache has a separate local bitmap reference. The display
// group referenced by the common prefix also contains interaction graphics;
// its rectangles must not be mistaken for the projected model edges.
pub(super) fn view_placement(f: &mut Fields<'_, '_>) -> Result<()> {
    placement(f)?;
    if f.r.u8()? != 1 {
        return Err(Error("unknown view placement suffix".into()));
    }
    f.layer()?;
    f.word("view_definition_copy_unresolved")?;
    f.layer()?;
    let legacy_tail = f.profile.legacy_view_tail;
    // Production major15-22 drawings: 16-bit flags and a 16-bit word between
    // the two lists instead of 32-bit flags, then unresolved trailing bytes.
    if legacy_tail.is_some() {
        f.short("view_flags_unresolved")?;
    } else {
        f.word("view_flags_unresolved")?;
    }
    f.references("view_references_unresolved")?;
    if legacy_tail.is_some() {
        f.short("view_list_separator_unresolved")?;
    }
    f.references("view_auxiliary_references_unresolved")?;
    if f.profile.view_extra_references {
        f.references("view_other_references_unresolved")?;
    }
    f.text("view_name_unresolved")?;
    f.word("view_bitmap_reference")?;
    f.word("view_style_unresolved")?;
    if f.profile.view_bounds() {
        f.doubles("view_bitmap_bounds", 6)?;
    }
    if f.profile.view_suffix_guid {
        f.r.skip(16)?; // Uninterpreted suffix GUID, retained in the payload source.
    }
    for _ in 0..legacy_tail.unwrap_or(0) {
        f.byte("view_tail_unresolved")?;
    }
    f.r.finish()
}

pub(super) fn view_bitmap(f: &mut Fields<'_, '_>) -> Result<()> {
    let layout = f
        .profile
        .bitmap
        .ok_or_else(|| Error("unsupported view bitmap profile".into()))?;
    f.word("header_flags")?;
    f.short("object_id")?;
    f.layer()?;
    if layout == super::profile::BitmapLayout::Rgba && f.r.take(2)? != [1, 1] {
        return Err(Error("unknown RGBA view bitmap layout".into()));
    }
    let start = f.r.pos;
    let height = f.r.u32()?;
    let width = f.r.u32()?;
    f.add(
        "bitmap_height_width",
        start,
        super::FieldValue::U32(vec![height, width]),
    );
    f.require(0)?;
    if f.r.u8()? != 0 {
        return Err(Error("unknown view bitmap layout".into()));
    }
    let pixels = (width as u64) * (height as u64);
    if width == 0 || height == 0 || pixels > 16_777_216 {
        return Err(Error("view bitmap dimensions exceed profile".into()));
    }
    crate::rse::charge(f.work, (pixels as usize).div_ceil(1024))?;
    // Pixels are read only for a reachable placement and under image budgets.
    f.r.skip(pixels as usize * 4)?;
    if layout == super::profile::BitmapLayout::Rgba && f.r.u8()? != 1 {
        return Err(Error("unknown RGBA view bitmap suffix".into()));
    }
    f.r.finish()
}
