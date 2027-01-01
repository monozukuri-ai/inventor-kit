# Changelog

Release notes of published versions are in [docs](docs/README.md)
(`release-notes-vX.Y.Z.md`). This file collects changes that are not released yet.

## Unreleased

- Read saved 2016 and 2019 IPT B-reps (ASM 22100 and 22400).
- Add `inspect_part_history_file` and `--history` for stored numeric parameters,
  2D sketches, ordered browser entries and extrusion properties.
- Read saved references and placements in the observed 2017 and 2021 IAM
  section profiles. `AssemblyDocument.constraints` and `--assembly-records`
  expose saved constraint targets and parameters.

- Hole notes, sets of chained and ordinate dimensions, notes with leaders,
  frames and tables that a sheet stores as annotation nodes of its own are
  displayed. Each owns one local display and frames with the shared local or
  leader display layout, but its node type was not in the decoder table, so
  the node was an omission (`sheet_node_not_decoded`) and its texts, leaders
  and dimension lines were not reached
  (`not_reached_from_stored_sheet_bindings`): a part drawing lost the values
  of its chained dimensions and its hole notes while the other dimensions were
  shown. The hole note and the chained set are pinned by a public major 26
  part drawing (a new regression fixture); the other node types were seen on
  production drawings and are admitted on the generations that store them
  (majors 11 to 14 and 15 to 22 each as a block). The local annotation
  displays of majors 25, 26 and 28 and the local display record of major 23
  now frame on every generation, the leader display of majors 26 and 28 also
  on majors 23, 24, 29 and 31, the balloon display also on majors 24, 29 and
  31, and the external display of the extended records also on majors 24, 28,
  29 and 31. Two of the major 25 and 26 revision, section and detail nodes
  also frame on the other generations that store them. One node type whose
  display reference is not always a local slot stays an omission.
- A display reference may name a historical target context on every profile.
  Majors 24, 27, 28, 29 and 31 required the target's latest revision, so a
  sheet whose saved display was not rewritten by the document's last save was
  `unavailable` (`display revision/object identity mismatch`) although its
  display space decoded (`display_space_not_in_document_sheet_list`). Seen on
  production drawings of majors 24, 27, 29 and 31. As before on majors 23, 25,
  26 and 30, the context is admitted only inside the target's own ordered
  revision ranges, after the object's creation; any other context reports
  `missing or pre-creation target context`.
- A display group with a cross-segment child (an untagged reference) is omitted
  on every profile (`cross_segment_display_children_not_supported`), as on
  major 23. On the other majors one such child made the sheet `unavailable`
  (`unsupported local display reference tag`); seen on a production major 29
  drawing.
- The expanded bytes of a drawing's bulk streams earn the input-size
  allowances of the work budgets: `Limits.max_inflated_bytes` (one bulk
  stream) and `Limits.max_total_inflated_bytes` (the document) are multiplied
  by the allowances, at most four (256 MiB and 512 MiB with the defaults), in
  the inventory and when saved view caches are read again for their images. A
  sheet whose view caches expand past 64 MiB stopped with `decompression byte
  limit exceeded`. Meta streams, parts and assemblies keep the unscaled limits.
- An allowance is earned per started MiB of RSe stream bytes (it was 2 MiB);
  the maximum stays four. A sheet of dense line work within `max_display_items`
  ran out of reference visits (`RSe aggregate work limit exceeded`).
- A saved view whose bitmap cache has the empty box as its bounds (minimum
  `+DBL_MAX`, maximum `-DBL_MAX`) no longer makes its sheet `unavailable`
  (`invalid view bitmap bounds`). The view is kept without its image and
  flagged `view_cache_bounds_empty`, and the cache record is listed in the
  sheet's omissions with the same reason. Since saved views of major 30 decode,
  one such view discarded the border, the other views and the annotations of
  its sheet. Other inverted or zero-sized bounds are still rejected.
- IDW drawings saved by Inventor 11 and 2008 to 2010 (segment majors 11 to 14)
  are read as candidate profiles
  (`idw-rse29-meta6-major11-zlib-framing-candidate`,
  `idw-rse30-meta7-major12-zlib-framing-candidate` and likewise for 13,
  `idw-rse31-meta7-major14-zlib-framing-candidate`; typed fields
  `idw-majorNN-typed-fields-candidate`). Major 14 was rejected with
  `drawing.unsupported_profile`, majors 11 to 13 already at their RSeDb schema
  (`drawing.ambiguous_owner`). They store the major 15 layouts, but every class
  layer and nested section of a record ends with a u32 marker holding its byte
  length, and the Meta block table lists the same values after each record's
  length word. Records are therefore numbered without those words, and each
  decoded record must close exactly the listed sections. Sheets, saved views
  (RGBA caches where stored), annotations (including the local annotation and
  leader displays that majors 15 to 22 now frame, below), triangle batches with
  index flags 0 and border placements are displayed, and color mask 8 is read
  as on the other majors (below); sheet definitions keep the prefix-only
  observation. Observed per-major differences are listed in
  [the drawing guide](docs/drawing.md#observed-segment-profiles). Point markers of
  these majors keep two floats in `marker_parameters_unresolved`, a short (a
  byte on major 11) in `marker_suffix_unresolved` and the new
  `marker_layer_tail_unresolved`. Their displays are `experimental_partial`;
  nothing about them is qualified.
- RSeDb schemas 29 and 30 are admitted for drawings only. Their registry keeps
  the schema 31 entries but ends with two lists of class names, and schema 29
  node records are 18 bytes. Meta stream version 6, which stores a fourth state
  word and a 32-bit time value in its header, is read. Parts and assemblies
  still require schema 31. Schemas 26 and 21 (no RSeSegInfo stream, Meta stream
  versions 5 and 4) remain unsupported.
- Each drawing profile admits only the Meta stream version it was observed with
  (6 for major 11, 7 for majors 12 to 14, 8 from major 15); a mismatch fails
  before decompression with `drawing.meta_framing_unavailable`. Version 7
  streams were also read for majors 15 to 31 before.
- In Meta6/7 block tables `Limits.max_records` bounds the records, not the
  words, and framing charges the layer markers once.
- `scripts/check_legacy_drawings.py` rechecks a local directory of private
  major 11 to 14 drawings (`--input` or `INVENTOR_KIT_LEGACY_DRAWINGS`) and
  reports structural counts only.
- Saved views of IDW drawings saved by Inventor 2026 (segment major 30) decode.
  Their view placements store two reference lists before the view name, like
  majors 26 to 29; the candidate profile expected the third list of major 31,
  so every view placement failed to frame and its model edges were not
  displayed (`not_reached_from_stored_sheet_bindings`). Major 30 also frames
  the splines, ellipses, filled SM disks and the local, leader, sketch, table,
  border and external annotation placements with the layouts of majors 25 to
  28; they were omitted (`display_type_not_decoded`, `sheet_node_not_decoded`).
  The display stays `experimental_partial`.
- Display color mask 8 outside major 24 is read like the native-matched
  major 24 override and flagged `display_color_mask8_unverified`, as
  `docs/drawing.md` describes; the element and its subtree were omitted
  (`display_color_mask_not_interpreted`). Other masks still omit their subtree.
  The pinned major 28 regression drawing displays one more element (1,651).
- The candidate majors 15 to 22 and 27 frame the local annotation displays of
  majors 25, 26 and 28, majors 15 to 22 also the leader display of majors 26
  and 28, and major 27 the local display of majors 23 and 25 and the border
  placement. Their annotations were omitted (`sheet_node_not_decoded`).
- IDW drawings saved by Inventor 2015 and 2016 (segment majors 19 and 20) and
  Inventor 2021 (segment major 25) are read as candidate profiles
  (`idw-rse31-meta8-major19-zlib-framing-candidate` and likewise for 20 and 25;
  typed fields `idw-majorNN-typed-fields-candidate`). They were rejected with
  `drawing.unsupported_profile`. Majors 19 and 20 use the major 23 layouts, like
  the other candidates from 15 to 22. Major 25 uses the major 26 layouts
  (sheet-link suffix, font table, RGBA view caches, triangle batches, the major 26
  extended records and the border, local display and filled-disk layouts),
  frames the `FBAttributeSegment` like major 24, and its view placements have no
  suffix GUID. Their displays are `experimental_partial`; nothing about them is
  qualified.
- Saved views of the candidate majors 15 to 22 (Inventor 2011 to 2018) decode.
  Their view placements use an older layout: 16-bit view flags, a 16-bit word
  between the two view reference lists and one (major 15) or two unresolved
  trailing bytes. The views, their RGBA caches and the model edges they reference
  are displayed; before, these drawings showed the sheet annotations only. New
  unresolved view fields: `view_list_separator_unresolved` and
  `view_tail_unresolved`; `view_flags_unresolved` is 16-bit on these majors.
  They also admit the border placement of majors 24, 26 and 28.
- Major 26, and the major 25 candidate, admit a historical target context in a
  display reference, as majors 23 and 30 do: only when the target's own ordered
  revision ranges contain it after the object's creation. Sheets that referenced
  such a context were unavailable (`display revision/object identity mismatch`).
- Large multi-sheet drawings no longer stop with `RSe aggregate work limit
  exceeded`. Container framing (`Limits.max_records`), sheet binding and display
  expansion (`DrawingLimits.max_reference_visits`) earn one allowance per started
  2 MiB of RSe stream bytes, at most four: 2,000,000 framing work items and
  12,000,000 reference visits with the default limits. Smaller inputs, including
  highly compressed ones, keep a single allowance, and lowering a limit lowers
  every allowance. The inventory's `usage.work_items` can therefore exceed
  `max_records`.
- Typed-field parsing (`DrawingLimits.max_field_values`) earns the same
  allowances: one per started 2 MiB of RSe stream bytes, at most four
  (4,000,000 typed field values with the default limit). Drawings whose typed
  fields needed more than one allowance lost the remaining record observations
  (`drawing.fields_unavailable`, `RSe aggregate work limit exceeded`) and could
  end without a display. Smaller inputs keep a single allowance, lowering the
  limit lowers every allowance, and the inventory's `usage.field_work_items` can
  therefore exceed `max_field_values`.
- A stroke override of width 0 keeps the inherited width and is flagged
  `stroke_override_width_zero_unverified`; it made the whole sheet display
  unavailable (`invalid stroke override width`). Other negative widths than the
  inherited -1 still fail closed.
- From major 25 a sheet definition stores two counted texts after the sheet
  name. They were read as fixed zero words (the counts of the empty texts of
  the pinned inputs), so a drawing that fills one of them lost every sheet
  (`unconsumed structure suffix` and `sheet definition not decoded`;
  `unqualified drawing field layout` on major 26). Seen on production
  drawings of majors 26, 28 and 31. The texts are read as the
  unresolved fields `sheet_link_text_unresolved` and
  `sheet_link_second_text_unresolved`; what they name is not established. The
  few bytes that production major 29 and 30 drawings store after the name are
  these texts. `sheet_link_tail_unresolved` remains for bytes that are not a
  counted text, and the major 26 word `sheet_link_suffix_unresolved` is gone.
- A stroke override may store a dash of zero length: a dot, as in the line
  type definitions of AutoCAD. It made the whole sheet display unavailable
  (`unsupported signed dash sequence`). `style.dash` keeps the zero, and the
  SVG output draws the dot as long as the line is wide
  (`data-dash-dots="stroke-width"`). A zero gap, a negative dash and an odd
  count still fail closed. A consumer that required every dash length to be
  positive has to accept a zero dash.
- A local display reference is looked up in the sheet segment's index by
  record slot. The lookup made a pass over the segment and charged the
  reference-visit allowance once per record for every annotation, so a sheet
  with many annotations stopped with `RSe aggregate work limit exceeded`
  although its display fits `max_display_items`.
- Expanded polyline points (`DrawingLimits.max_polyline_points`) earn the
  allowances of large drawings: one per started MiB of RSe stream bytes, at
  most four (4,000,000 points with the default limit). A drawing of dense line
  work within `max_display_items` ended without a display (`drawing polyline
  point limit exceeded`). Smaller inputs keep a single allowance, and lowering
  the limit lowers every allowance.
- Saved views of IDW drawings saved by Inventor 2020 (segment major 24)
  decode. The view placement was not in the decoder table of this profile, so
  each view was an omission (`sheet_node_not_decoded`) and the saved edges of
  its display were not reached (`not_reached_from_stored_sheet_bindings`): a
  sheet showed its border, title block and annotations without the views.
  Seen on production drawings. The placements store the major 23 layout
  (32-bit view flags, two reference lists and no suffix GUID), and the saved
  caches of their views store the RGBA layout of majors 23, 25 and 26.
  `sheet.views` lists these views (they count against
  `DrawingLimits.max_views`), and a cache is delivered as a PNG image under the
  image limits; one that does not frame stays an omission
  (`view_cache_not_decoded`). No fixture pins the two layouts. The splines and
  ellipses of this profile are still not decoded, so a view can lack those
  edges (`display_type_not_decoded`).
- B-splines and ellipses of IDW drawings saved by Inventor 2020 (segment major
  24) decode, as do three sheet nodes of that profile: the two that frame with
  the sketch placement layout and the one that frames with the table display
  layout. These five record types were not admitted on the profile, so the
  curved edges of a view were omissions (`display_type_not_decoded`), and each
  of those nodes was an omission (`sheet_node_not_decoded`) whose lines and
  texts were not reached (`not_reached_from_stored_sheet_bindings`). Seen on
  production drawings: the records store the major 23 layouts and frame to
  their last byte. No fixture pins the layouts on this profile.
- A stored ellipse whose frame cannot be drawn stays undecoded and is an
  omission of its own (`display_type_not_decoded`, with a
  `drawing.fields_unavailable` diagnostic), like a B-spline whose arrays do not
  validate. Such a record (a radius that is not positive, axes that are not
  unit and orthogonal, or an angle range that is empty or longer than one
  turn) decoded and then discarded the display of its whole sheet. This
  applies to every generation that decodes ellipses.
- IDW drawings saved by Inventor 6 to 10 (segment majors 6 to 10) are
  displayed. They use an older container: every saved state lives in a `V<n>`
  storage of `/RSeStorage` whose RSeDb stream (schemas 16, 21 and 26) also
  holds the segment registry, with Meta stream versions 3 to 5 and revision
  tables of versions 1 and 2, or none. Such a drawing ended without a stored
  display (`unsupported RSeDb schema`). The database stream is read in order
  to its last byte and must name the storage it is read from; of several
  storages the highest-numbered one is read (`rse.database_storage_selected`,
  a candidate rule) and the streams of the others are listed as
  `storage_not_selected`. `MetaReferenceTable.entry_offsets` lists the entry
  starts of a section whose entries are not fixed-width (section 7 of these
  drawings). The profiles are candidates observed on production drawings: the
  layered major 11 record layouts with the differences listed in
  [docs/drawing.md](docs/drawing.md). No fixture pins them. Major 5 (schema
  12) is framed but ends without a stored display, and the old container
  stays unsupported for parts and assemblies.
- Majors 6 to 8 store no layer table: an object's width and line type are read
  from its stroke override with mask 1 when it stores lengths (list type 2).
  The other form observed keeps the inherited stroke
  (`stroke_override_form_not_interpreted`). Later majors are read from mask 8
  only, as before.
- Ellipses that a major 6 drawing stores in the plane of its sheet decode (a
  record type of their own). Only the observed frame is read, a reflection;
  the sense of the angle was not established, so an arc that is not the whole
  ellipse is displayed and flagged (`planar_ellipse_arc_sense_unverified`).
- View placements of majors 6 to 10 store no bounds for the saved view cache:
  the view is kept and its image is an omission (`view_cache_bounds_absent`).
- `scripts/check_legacy_drawings.py` also rechecks private drawings of majors
  6 to 10.
