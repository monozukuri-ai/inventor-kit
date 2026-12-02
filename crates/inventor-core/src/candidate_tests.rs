use super::*;
use candidate::ReadOptions;
use std::io::Write;

fn compressed(data: &[u8]) -> Vec<u8> {
    let mut c = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    c.write_all(data).unwrap();
    c.finish().unwrap()
}
fn rewrite(c: &mut cfb::CompoundFile<Cursor<Vec<u8>>>, path: &str, data: &[u8]) {
    c.create_stream(path).unwrap().write_all(data).unwrap();
}
fn bytes(c: &mut cfb::CompoundFile<Cursor<Vec<u8>>>, path: &str) -> Vec<u8> {
    let mut b = vec![];
    c.open_stream(path).unwrap().read_to_end(&mut b).unwrap();
    b
}
/// Build controlled tables from independently specified carrier counts/flags.
/// These are mutation tests, not Inventor Model State oracle files.
fn carriers(flags: &[u8], history_only: bool) -> Vec<u8> {
    let mut c =
        cfb::CompoundFile::open(Cursor::new(tests::container(false, false, false))).unwrap();
    let mut m = bytes(&mut c, "/RSeStorage/Mone");
    let meta = rse::meta(&m, &Limits::default()).unwrap();
    let old = rse::inflate(&m[meta.compressed_offset..], 4096).unwrap().0;
    let mut table = old[..14].to_vec();
    table.extend_from_slice(&(flags.len() as u32).to_le_bytes());
    let b = bytes(&mut c, "/RSeStorage/Bone");
    let expanded = rse::inflate(&b[18..], 4096).unwrap().0;
    let record = rse::records(&expanded, &meta, 25).unwrap().remove(0);
    let template = &expanded[record.start..record.end];
    let mut bulk = vec![];
    for (i, &enabled) in flags.iter().enumerate() {
        let mut payload = template.to_vec();
        if history_only {
            let end = payload.len() - 18;
            let parsed =
                acis_core::sab::parse_sab(&payload[14..end], "fixture", &Default::default())
                    .unwrap();
            let mut kernel = payload[14..14 + parsed.header.data_offset].to_vec();
            kernel[27..31].copy_from_slice(&1u32.to_le_bytes());
            kernel.extend_from_slice(b"\x0d\x0bdelta_state");
            let footer = payload[end..].to_vec();
            payload.truncate(14);
            payload.extend(kernel);
            payload.extend(footer);
        }
        let n = payload.len();
        payload[n - 14] = enabled;
        payload[n - 18..n - 14].copy_from_slice(&(0x8000_0001u32 + i as u32).to_le_bytes());
        table.extend_from_slice(&(0x8000_0000u32 | n as u32).to_le_bytes());
        bulk.extend_from_slice(&0u32.to_le_bytes());
        bulk.extend_from_slice(&payload);
        bulk.extend_from_slice(&(n as u32).to_le_bytes());
        bulk.push(0);
    }
    table.extend_from_slice(&(4 + 4 * flags.len() as u32).to_le_bytes());
    table.extend_from_slice(&old[26..]); // old section 1: prefix14 + count4 + block4 + span4
    bulk.extend_from_slice(&u32::MAX.to_le_bytes());
    m.truncate(meta.compressed_offset);
    m.extend(compressed(&table));
    let mut b = vec![0; 18];
    b.extend(compressed(&bulk));
    rewrite(&mut c, "/RSeStorage/Mone", &m);
    rewrite(&mut c, "/RSeStorage/Bone", &b);
    c.into_inner().into_inner()
}
#[test]
fn multiple_typed_candidates_are_not_collapsed_and_explicit_ids_are_content_bound() {
    let data = carriers(&[1, 1], false);
    let limits = Limits::default();
    let inventory = inspect_candidates(&data, "a", &limits).unwrap();
    assert!(inventory.model.is_none());
    assert!(inventory.kernel_bytes.is_none());
    assert_eq!(inventory.summary.geometry.candidates.len(), 2);
    assert_eq!(inventory.summary.geometry.selection.status, "not_requested");
    let d = read(&data, "a", &limits).unwrap();
    assert!(d.model.is_none());
    assert_eq!(d.summary.geometry.selection.status, "ambiguous");
    for c in &inventory.summary.geometry.candidates {
        let options = ReadOptions {
            candidate_id: Some(c.id.clone()),
            ..Default::default()
        };
        let selected = read_with_options(&data, "renamed", &limits, &options).unwrap();
        assert!(selected.model.is_some());
        assert_eq!(
            selected.summary.geometry.selection.state_verification,
            "unverified"
        );
        assert_eq!(
            selected.summary.carrier.unwrap().record_ordinal,
            c.record_ordinal
        );
        assert_eq!(
            candidate::sha256(selected.kernel_bytes.as_ref().unwrap()),
            c.kernel_sha256.as_ref().unwrap().as_str()
        );
        let different =
            read_with_options(&carriers(&[1, 0], false), "a", &limits, &options).unwrap();
        assert!(different.model.is_none());
        assert_eq!(different.summary.geometry.selection.status, "not_found");
    }
}
#[test]
fn failed_candidates_and_unknown_flags_never_select_the_successful_neighbor() {
    let data = carriers(&[1, 3], false);
    let limits = Limits::default();
    let d = read(&data, "x", &limits).unwrap();
    assert!(d.model.is_none());
    assert_eq!(d.summary.geometry.candidates.len(), 2);
    assert_eq!(d.summary.geometry.selection.status, "ambiguous");
    assert!(d.summary.geometry.candidates[1].carrier.is_none());
    let options = ReadOptions {
        candidate_id: Some(d.summary.geometry.candidates[0].id.clone()),
        ..Default::default()
    };
    assert!(read_with_options(&data, "x", &limits, &options)
        .unwrap()
        .model
        .is_some());
    let data = carriers(&[0], false);
    let d = read(&data, "x", &limits).unwrap();
    assert!(d.model.is_none());
    assert_eq!(d.summary.geometry.selection.status, "state_unverified");
    let options = ReadOptions {
        candidate_id: Some(d.summary.geometry.candidates[0].id.clone()),
        ..Default::default()
    };
    let explicit = read_with_options(&data, "x", &limits, &options).unwrap();
    assert!(explicit.model.is_some());
    assert_eq!(
        explicit.summary.geometry.candidates[0].suppression,
        "unresolved"
    );
}
#[test]
fn history_only_needs_replay_and_current_state_requires_independent_evidence() {
    let limits = Limits::default();
    let data = carriers(&[1], true);
    let d = read(&data, "x", &limits).unwrap();
    assert!(d.model.is_none());
    assert!(d.kernel_bytes.is_some());
    let c = &d.summary.geometry.candidates[0];
    assert_eq!(c.table_status, "history_only");
    assert!(c.history_source.is_some());
    assert_eq!(c.history_replay, "required_unimplemented");
    let data = carriers(&[1], false);
    let options = ReadOptions {
        require_current_state: true,
        ..Default::default()
    };
    let d = read_with_options(&data, "x", &limits, &options).unwrap();
    assert!(d.model.is_none());
    assert_eq!(d.summary.geometry.selection.status, "state_unverified");
    let mut options = options;
    options.candidate_id = Some(d.summary.geometry.candidates[0].id.clone());
    assert!(read_with_options(&data, "x", &limits, &options)
        .unwrap()
        .model
        .is_none());
}
#[test]
fn multiple_databases_preserve_inventory_but_do_not_choose_a_database() {
    let mut c = cfb::CompoundFile::open(Cursor::new(carriers(&[1], false))).unwrap();
    let db = bytes(&mut c, "/RSeStorage/V24/RSeDb");
    c.create_storage_all("/RSeStorage/V25").unwrap();
    rewrite(&mut c, "/RSeStorage/V25/RSeDb", &db);
    let data = c.into_inner().into_inner();
    let d = read(&data, "x", &Limits::default()).unwrap();
    assert!(d.model.is_none());
    assert_eq!(d.summary.document.databases.len(), 2);
    assert_eq!(d.summary.document.segments.len(), 1);
    assert_eq!(d.summary.geometry.candidates.len(), 1);
    assert_eq!(d.summary.geometry.selection.status, "database_unresolved");
    let options = ReadOptions {
        candidate_id: Some(d.summary.geometry.candidates[0].id.clone()),
        ..Default::default()
    };
    let d = read_with_options(&data, "x", &Limits::default(), &options).unwrap();
    assert!(d.model.is_some());
    assert_eq!(
        d.summary.geometry.candidates[0].database_binding,
        "unresolved"
    );
}
#[test]
fn candidate_and_aggregate_expansion_budgets_prevent_automatic_partial_selection() {
    let data = carriers(&[1, 1], false);
    for limits in [
        Limits {
            max_candidates: 1,
            ..Default::default()
        },
        Limits {
            max_total_inflated_bytes: 1,
            ..Default::default()
        },
        Limits {
            max_records: 1,
            ..Default::default()
        },
    ] {
        let d = read(&data, "x", &limits).unwrap();
        assert!(d.model.is_none());
        assert_eq!(d.summary.geometry.status, "partial");
        assert!(d
            .summary
            .geometry
            .diagnostics
            .iter()
            .any(|d| d.message.contains("limit") || d.message.contains("exceeds")));
    }
}
#[test]
fn multiple_brep_segments_and_a_missing_pair_keep_other_candidates_visible() {
    let mut c = cfb::CompoundFile::open(Cursor::new(carriers(&[1], false))).unwrap();
    let r = bytes(&mut c, "/RSeStorage/RSeSegInfo");
    let entries = rse::registry(&r).unwrap();
    let mut second = r[entries[0].start_offset..entries[0].end_offset].to_vec();
    let offset = second.windows(16).position(|w| w == [1; 16]).unwrap();
    second[offset..offset + 16].fill(2);
    let mut registry = 2u32.to_le_bytes().to_vec();
    registry.extend_from_slice(&r[4..entries[0].end_offset]);
    registry.extend(second);
    registry.extend_from_slice(&r[entries[0].end_offset..]);
    rewrite(&mut c, "/RSeStorage/RSeSegInfo", &registry);
    let mut meta = bytes(&mut c, "/RSeStorage/Mone");
    let offset = meta.windows(16).position(|w| w == [1; 16]).unwrap();
    meta[offset..offset + 16].fill(2);
    rewrite(&mut c, "/RSeStorage/Mtwo", &meta);
    let bulk = bytes(&mut c, "/RSeStorage/Bone");
    rewrite(&mut c, "/RSeStorage/Btwo", &bulk);
    let data = c.into_inner().into_inner();
    let d = read(&data, "x", &Limits::default()).unwrap();
    assert!(d.model.is_none());
    assert_eq!(d.summary.geometry.candidates.len(), 2);
    assert_eq!(d.summary.geometry.selection.status, "ambiguous");
    let mut c = cfb::CompoundFile::open(Cursor::new(data)).unwrap();
    c.remove_stream("/RSeStorage/Btwo").unwrap();
    let data = c.into_inner().into_inner();
    let d = read(&data, "x", &Limits::default()).unwrap();
    assert!(d.model.is_none());
    assert_eq!(d.summary.geometry.candidates.len(), 1);
    assert_eq!(d.summary.geometry.selection.status, "incomplete");
    let options = ReadOptions {
        candidate_id: Some(d.summary.geometry.candidates[0].id.clone()),
        ..Default::default()
    };
    assert!(read_with_options(&data, "x", &Limits::default(), &options)
        .unwrap()
        .model
        .is_some());
}

/// Rewrite the controlled container to another segment major and SAB save
/// version. A mutation test of the profile gate, not an Inventor-saved file.
fn profiled(major: u8, save_version: u32) -> Vec<u8> {
    let mut c =
        cfb::CompoundFile::open(Cursor::new(tests::container(false, false, false))).unwrap();
    let mut registry = bytes(&mut c, "/RSeStorage/RSeSegInfo");
    let at = registry
        .windows(8)
        .position(|w| w == [0, 0, 25, 0, 0, 0, 0, 0])
        .unwrap();
    registry[at + 2] = major;
    let b = bytes(&mut c, "/RSeStorage/Bone");
    let mut bulk = rse::inflate(&b[18..], 4096).unwrap().0;
    let magic = b"ASM BinaryFile4";
    let at = bulk.windows(magic.len()).position(|w| w == magic).unwrap() + magic.len();
    bulk[at..at + 4].copy_from_slice(&save_version.to_le_bytes());
    if major < 23 {
        // Older carriers have no versioned padding byte in the footer. Keep the
        // record length by growing one header string of the table by a byte.
        let end = b"End-of-ASM-data";
        let footer = bulk.windows(end.len()).position(|w| w == end).unwrap() + end.len();
        bulk.remove(footer + 9);
        let date = b"\x07\x04date";
        let at = bulk.windows(date.len()).position(|w| w == date).unwrap();
        bulk[at + 1] = 5;
        bulk.insert(at + date.len(), b'2');
    }
    let mut b = b[..18].to_vec();
    b.extend(compressed(&bulk));
    rewrite(&mut c, "/RSeStorage/RSeSegInfo", &registry);
    rewrite(&mut c, "/RSeStorage/Bone", &b);
    c.into_inner().into_inner()
}
#[test]
fn observed_major_without_a_pinned_fixture_is_read_as_a_candidate_profile() {
    let limits = Limits::default();
    let pinned = read(&profiled(25, 22600), "a", &limits).unwrap();
    let c = &pinned.summary.geometry.candidates[0];
    assert_eq!(c.profile_status, "supported_stored_table");
    assert!(c
        .diagnostics
        .iter()
        .all(|d| d.code != "candidate.profile_candidate"));

    // Majors on both sides of the footer change (23) are candidates.
    for (major, save_version) in [
        (21, 22200),
        (22, 22300),
        (24, 22500),
        (27, 22800),
        (29, 23000),
    ] {
        let candidate = read(&profiled(major, save_version), "a", &limits).unwrap();
        let c = &candidate.summary.geometry.candidates[0];
        assert_eq!(
            c.profile_status, "candidate_stored_table",
            "major {major}: {:?}",
            c.diagnostics
        );
        assert!(c
            .diagnostics
            .iter()
            .any(|d| d.code == "candidate.profile_candidate"));
        assert_eq!(candidate.summary.geometry.selection.status, "selected");
        assert!(candidate.model.is_some(), "major {major}");
        let carrier = c.carrier.as_ref().unwrap();
        assert_eq!(
            (carrier.segment_major, carrier.save_version),
            (major, Some(save_version))
        );
    }

    // A candidate pairs one major with one save version; nothing is extrapolated.
    for (major, save_version) in [
        (21, 22300),
        (22, 22600),
        (24, 22600),
        (27, 22900),
        (29, 23100),
    ] {
        let mismatch = read(&profiled(major, save_version), "a", &limits).unwrap();
        let c = &mismatch.summary.geometry.candidates[0];
        assert_eq!(c.profile_status, "unsupported", "major {major}");
        assert!(mismatch.model.is_none(), "major {major}");
    }
    for (major, version) in [(20, 22100), (23, 22400)] {
        let doc = read(&profiled(major, version), "saved", &limits).unwrap();
        assert!(doc.model.is_some());
        assert_eq!(
            doc.summary.geometry.candidates[0].profile_status,
            "supported_stored_table"
        );
        assert_eq!(
            doc.model.unwrap().metadata().save_version,
            Some(version.into())
        );
    }
    for (major, version) in [
        (20, 22400),
        (23, 22100),
        (23, 22600),
        (18, 22100),
        (32, 22400),
    ] {
        let doc = read(&profiled(major, version), "mismatch", &limits).unwrap();
        assert!(doc.model.is_none());
    }
}
