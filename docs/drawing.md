# IDW reading and saved display

English | [日本語](drawing.ja.md)

The Viewer opens supported IDW drawings by default, reading stored 2D elements
without Inventor, model reprojection or Python CAD imports. The reader provides
**experimental partial support**, currently observed
on schema31 / Meta8 with segment majors 23, 24, 26, 28, 29 (zlib), or 31 (zstd). Drawing correctness, physical
units, complete sheet membership and current state are not qualified.
The reader uses saved display data and does not load related IPT/IAM files or
regenerate drawing views.

```python
from inventor_kit import read_drawing_file

drawing = read_drawing_file("drawing.idw")
print(drawing.status, drawing.units, drawing.diagnostics)
for sheet in drawing.sheets:
    print(sheet.id, sheet.index, sheet.name, sheet.size_in_source_units)
    print(sheet.status, len(sheet.items), sheet.omissions)
    for item in sheet.items:
        print(item.id, item.geometry["kind"], item.source)
```

`read_drawing(bytes, source_id=..., limits=..., drawing_limits=...)` accepts an immutable byte snapshot.
`read_drawing_file(path, limits=..., drawing_limits=...)` bounds the file read. Both return a frozen
`DrawingDocument`; sheets, views, items, image metadata and nested geometry/style mappings
are immutable. Geometry is tagged `polyline`, `curve`, `text` or `image`. Image
assets retain original PNG/JPEG bytes. Supported major23/26/28 splines use the stored
degree, knots, control points, weights and parameter range, sampled into a `polyline`
with 16 segments per nonempty knot span. This approximation has no general geometric
error bound. Elliptical arcs retain their center, two axes and angle range as `curve`.
A stored ellipse whose frame cannot be drawn (a radius that is not positive, axes that are
not unit and orthogonal, or an angle range that is empty or longer than one turn) stays
undecoded and is an omission of its own (`display_type_not_decoded`).
Supported major31 monochrome and major23/26/28 color RGBA view caches are converted
from stored pixels to PNG, retaining the generated asset hash and original record source. Source spans and omission
reasons are retained. `drawing.sheet(id)` selects by input-bound ID; duplicate
sheet names are allowed. IDs include the input SHA-256 and stored record/placement identity. Foreign-input IDs are rejected. They are stable across path changes, not guaranteed across
native resaves. `api_version` is 1; the support status is experimental.

Sheets follow the stored document order. Only unambiguously associated display
content is included. Missing or ambiguous sheet displays remain `unavailable`,
with diagnostics explaining the omission.

`size_in_source_units` retains raw width/height. `units=source_units_unverified`,
`length_unit=None` and `millimeters_per_unit=None` are intentional. Autodesk's
[API database length unit is centimeters](https://help.autodesk.com/cloudhelp/2021/ENU/Inventor-API/files/UOM_Overview.htm);
that fact alone does not prove the unit of this saved wire layout. No automatic
cm-to-mm conversion or dimensional measurement is exposed. `qualified=False`,
`complete=False` and `current_state=unverified` remain true even when a sheet
looks correct.

```sh
python -m inventor_kit.viewer drawing.idw
```

The normal local Viewer provides sheet selection, pan, zoom, fit, text/curve
toggles, text search and element provenance. The IDW path does not require the
`viewer` Python extra or load the browser's 3D renderer. Use `--metadata-only` to
show document information and saved previews without decoding the drawing.
The old `--experimental-drawing` flag is accepted for compatibility and is no
longer necessary. `--allow-partial` does not change IDW display or verify its units.
The Viewer displays supported content in saved source coordinates and labels it
as partial, with unverified units and current state. Identical sheet names include
their order number in the sidebar; the first available sheet opens automatically.
Identification uses the CFB root CLSID, not the filename extension.
Incompatible IPT/IAM selection options appear as worker diagnostics.
The existing process timeout and 16 MiB scene
limit apply; images also obey native byte/pixel limits and the Viewer buffer limit.
Only final successful worker output publishes the drawing and its image resources.
Each selected sheet resource is limited to 32 MiB; all sheet and image resources
are limited to 128 MiB in total.

Unsupported majors preserve metadata/diagnostics and saved thumbnails. Invalid
containers, non-IDW inputs and invalid limits raise `ValueError`. Each native stage
independently applies `Limits`; these are not process memory or elapsed-time bounds.

`DrawingLimits` adds native drawing budgets. Its defaults are also hard ceilings;
callers may lower them to nonnegative integers (booleans are rejected).

```python
from inventor_kit import DrawingLimits, read_drawing_file

drawing = read_drawing_file("drawing.idw", drawing_limits=DrawingLimits(
    max_sheets=32, max_views=128, max_display_items=20_000, max_output_bytes=16 * 1024 * 1024))
```

| Field | Default / hard ceiling | Scope |
| --- | ---: | --- |
| `max_field_values` | 1,000,000 | Typed payload work across the document; numeric values, references and UTF-16 code units are individually charged; large drawings earn further allowances (below) |
| `max_sheets` | 256 | Stored sheet references / candidate display spaces |
| `max_views` | 4,096 | Reachable decoded saved view placements across the drawing |
| `max_display_items` | 100,000 | Expanded items across the drawing |
| `max_polyline_points` | 1,000,000 | Expanded polyline points across the drawing; large drawings earn further allowances (below) |
| `max_text_bytes` | 16 MiB | Expanded UTF-8 text, view names and copied font-family bytes |
| `max_reference_visits` | 3,000,000 | Aggregate reference and copy work across the document, independently for sheet binding, display expansion and image retrieval; large drawings earn further allowances for sheet binding and display expansion (below) |
| `max_nesting_depth` | 128 | Display traversal / ancestor depth |
| `max_image_bytes` | 16 MiB | Aggregate delivered image bytes; view caches charge generated PNG bytes |
| `max_image_pixels` | 16,777,216 | Aggregate embedded image pixels |
| `max_output_bytes` | 96 MiB | Encoded native drawing JSON, including metadata and image data |

Expansion is charged before copying items, points or text, including repeated
placements. Exhausting an expansion budget discards the display rather than
returning a successful prefix; metadata and diagnostics remain available.
Image limits produce unavailable image descriptors. The JSON writer checks its
remaining budget before appending; exceeding it raises `ValueError`. Container
parsing uses `Limits.max_records`; typed-field parsing independently uses
`DrawingLimits.max_field_values`. The latter replaces the previous 500,000
allowance with a 1,000,000 ceiling: the filter-panel assembly needs 573,482 work
units. Each field value still consumes its allowance, and callers can lower
either limit. Container framing charges every record twice (its Meta block slot
and its bulk frame), so one `max_records` allowance frames about 220,000
records, fewer than a large multi-sheet drawing stores. Container framing,
typed-field parsing, sheet binding and display expansion therefore earn one
allowance of `max_records`, `max_field_values` or `max_reference_visits` per
started MiB of RSe stream bytes, at most four (2,000,000 framing work items,
4,000,000 typed field values and 12,000,000 reference visits with the
defaults). Dense line work stores more points than one allowance of
`max_polyline_points` while staying within `max_display_items`, so the
expanded polyline points earn the same allowances (at most 4,000,000 with the
default); the other expansion budgets do not scale. Saved view caches expand far past their stored size, so the
expanded bytes of the bulk streams earn the same allowances:
`Limits.max_inflated_bytes` for one bulk stream and
`Limits.max_total_inflated_bytes` for the document (at most 256 MiB and
512 MiB with the defaults; Meta streams keep the unscaled limit). Smaller
inputs, including highly compressed ones, keep a single allowance, and
lowering a limit lowers every allowance.
Raw cache pixels are bounded by expanded-stream bytes and `max_image_pixels`; each source stream is expanded once. Unknown view layouts remain omissions; the view budget counts decoded placements,
not all possible model projections. These budgets do not bound process RSS or elapsed time. The Viewer uses the defaults; programmatic `Options`
also accepts `drawing_limits`.

`sheet.views` exposes immutable `DrawingView` objects with input-bound IDs,
view names, cache bounds, placement matrices, image references, associated item
IDs and source spans. An absent cache has `image_reference=None` and
`cache_bounds=None`. The Viewer lists these views and can highlight their saved
elements. A placement matrix positions the cache; rotation may already be baked
into its pixels. `rotation`, `parent_view_id` and `view_type` remain `None` rather
than inferring a zero angle, base view or parent relationship. Cache bounds and
matrices retain source coordinates and do not establish a clipping region.

## Displayed content and limitations

Supported saved elements include lines, polylines, circles/arcs, text and images.
Dimensions, leaders, frames, title blocks and simple parts lists can be displayed
when represented by supported saved elements; the API does not expose their
full dimension or table semantics.

Supported monochrome and color RGBA view caches display base, projected, scaled, rotated,
hidden-line and cropped views at their saved raster resolution. Zooming cannot
recover vector detail. Unsupported pixel/alpha layouts produce unavailable assets;
uninterpreted appearance data can omit a branch with a diagnostic reason.

For supported Arial/Tahoma and observed major24 ISOCP/ISOCP_IV25/Vafle text, the Viewer adjusts saved height using browser
font metrics, preserves spaces and separate baselines, and applies supported
bold/italic flags. Japanese text adds local Noto Sans CJK JP, Yu Gothic, Meiryo and
Hiragino fallbacks before sans-serif. Unknown layouts and
browsers without the height adjustment use an explicitly unverified fallback.
Installed fonts affect text width and glyph shape; exact text fidelity is not
guaranteed. The observed AIGDT `n` glyph is displayed as the approximate Unicode
`⌀`, and observed AIGDT `x` as the depth symbol `↧`, while original text and font
remain available through the API. Other legacy symbols are not mapped. These
Unicode fallbacks select local symbol fonts; no proprietary fonts are bundled.

General clipping, draw order, text alignment and annotation coverage remain
unverified. Circular and elliptical arcs use SVG ellipse arcs, including affine
placements and decoded dash lengths, without fixed polyline subdivision. Stored
splines still use the approximation described above. Nearly degenerate projected
ellipses use line segments through endpoints and coordinate extrema, recorded in
the SVG and sidecar. Their analytic deviation is at most 2e-9 source units,
excluding serialization and browser rasterization error. Unknown line-pattern masks
remain unresolved; they are not interpreted as newly supported native line types.
For major23/28, supported saved vector edges and annotations overlay the color cache.
Historical target contexts require matching object identity; this does not reconstruct historical state.
Unknown sketch states, cross-segment display children and missing images remain explicit omissions.

## Observed segment profiles

The additional profiles were enabled in the order 24 → 29 → 28 → 26. Each
profile requires its own registry version, envelope, codec and observed field
layouts. A nearby version number or the same compression codec does not grant
support. Segment major numbers are not Inventor release-year identifiers.

| Segment major | New regression inputs | Saved sheets / views | Display items | View-cache decoder |
| --- | --- | --- | --- | --- |
| 24 | `Template_IACS.idw` | 1 / 0 | 70 | RGBA, observed on production drawings; the regression input has no view |
| 29 | `Toys-R-Us-Rex.idw` | 1 / 3 | 166 | Not enabled |
| 28 | `mateolikescats.idw` | 1 / 5 | 1,651 | RGBA; one saved cache observed |
| 26 | `RespiraWorks.idw`, `starliliko.idw` | 1 / 3 and 1 / 0 | 543 and 90 | RGBA |
| 26 | `RespiraWorks-bottom-assembly.idw`, `RespiraWorks-filter-panel-assembly.idw` | 1 / 3 and 1 / 4 | 550 and 28,820 | RGBA; two saved caches observed |
| 26 | `RespiraWorks-bottom-part.idw` | 1 / 1 | 652 | RGBA |

Point lists resolve their encoding from the owning segment type table. Observed
major26/28/29 triangle batches render filled saved arrowhead geometry. Major28
also admits the observed spline, ellipse and annotation-placement layouts.
Major26 also admits observed splines, balloons, revision tables, and section/detail
annotation placements. The filter-panel assembly displays 28,820 saved elements.
The bottom-part drawing pins the hole note and the set of chained dimensions:
each is a sheet node that owns one local display, framed with the shared local
display layout, and its texts (three hole notes with their diameter signs, and
the values of two chained sets) are displayed.
Shared styles, view references, placements and source bases reduce the same sheet
content from 42,384,840 to 29,480,621 bytes (about 28.1 MiB), preserving item IDs,
source evidence, omissions and the 32 MiB resource ceiling.

These are pinned real-file regression results. Source-preserved Inventor 2027.1
API/PDF captures of the five original inputs corroborated paper dimensions and
11 saved view positions. The 93 matched filled PDF triangles have maximum vertex
distance 0.04381 mm, with no fitted transform. Two additional saved triangles
have no standalone triangular PDF match. Native opening marked all documents
dirty; three had missing external models. This comparison does not qualify
current state, general units or complete rendering. The new captures also
support the observed major24/26/28 border layout, major24 color mask 8, and
major26/28 local annotation/major26 hole-table placements.
`measure_drawing_profiles.py` validates the private capture identities and
reproduces these limited comparisons; the capture bytes are not distributed.
All remain `experimental_partial`. Unknown curve variants, colors, fonts and
unresolved references remain diagnostic omissions or explicit font fallbacks.
The observed major26 SM circle/arc suffix 1 displays filled disks and circular
segments closed by a chord. All 14 in RespiraWorks matched native PDF vertices
within 0.03489 mm. Major28 also admits the observed balloon placement and filled
SM circles: all ten disks in `assembly3exp.idw` matched PDF vertices within
0.04391 mm. Filled major28 arcs and other suffixes remain unsupported.
The observed hidden-line layer pattern is enabled for major29/28 (by weight) and
major26 (fixed base). Nominal source dash lengths are preserved; SVG fits
observed straight-line profiles as described below. Curve phase and overall
visibility remain unverified.

The additional capture covers ten drawings, 25 views and 32,276 curve segments.
The observed major28 DL boolean mask=2/value=0 suppresses 166 items, all matched
to API segments with Visible=false; 14 comparisons cover endpoints only. Other
values and profiles retain unresolved semantics. The 14,958 added major26 ellipses
in the filter-panel assembly have 17 fixed sample points each, at most 0.04461 mm
from native PDF strokes. API endpoint pairs match within 0.0001 mm for 14,940
curves; 18 remain unmatched at that threshold. These measurements do not bound
continuous-curve error. The added 4,270 major26 splines all match API endpoint
pairs within 0.0001 mm. Including ellipses, 339,804 sample points across 19,228
curves are within 0.05278 mm of sampled PDF strokes. Of 117 added balloon/revision
table items, 84 line/circle items have sample distances at most 0.06429 mm.
The additional section and detail drawings display 951 and 755 items; the detail
view's two arrowheads match PDF vertices within 0.03364 mm. Some section/detail
curve comparisons exceed the PDF sample threshold; dash fitting, visibility and
clipping remain unqualified. All ten
captures were dirty and eight had missing external models; source hashes and
before/after document state were preserved. Major24
has template evidence only; its view placements, view caches and extended
records were observed on production drawings (below). Embedded PNG/JPEG assets
are independent of the
view-cache decoder. Native unit/state accuracy and independent holdout acceptance
have not been qualified for these profiles.

Majors 15 to 22 (Inventor 2011 to 2018), 25 (Inventor 2021), 27 and 30 were
observed on production drawings without native captures. They are framed as
*candidate profiles* (`idw-rse31-meta8-majorNN-…-framing-candidate`): major27
keeps the 30-byte document prefix of major26 with the major28 layouts; major30
uses the zstd envelope, monochrome view caches and PART31 App-segment Meta
layout of major31. Its view
placements keep the two reference lists of majors 26–29 (the third list is
major31 only), and it frames the splines, ellipses, filled SM disks and the
local, leader, sketch, table, border and external annotation placements with
the layouts of majors 25–28. Majors 15–22
reuse the major23 layouts and the border placement of major24/26/28, and their
sheet definitions keep a prefix-only observation
(`idw-sheet-links-prefix-fallback`, no sheet name) when the full links layout
does not frame. Their view placements use an older layout: 16-bit view flags,
a 16-bit word between the two view reference lists and one (major15) or two
unresolved trailing bytes (`view_tail_unresolved`). Major25 uses the major26
layouts (document prefix, sheet-link suffix, font table, layer prefix, RGBA view
caches, triangle batches with index flags 0, the major26 extended records and
the border, local display and filled-disk layouts) and frames the
FBAttributeSegment like major24; its view placements have no suffix GUID, and
the local display record kept by major23 also frames. Production major24
drawings store the major23 view placement layout (32-bit view flags, two
reference lists and no suffix GUID) and the RGBA view cache layout: the
placements frame, the saved edges of their views are displayed and their saved
caches are decoded. They also store the major23 layouts of the extended
records: the B-splines and ellipses of a view and the two sketch placements
and the table display of a sheet frame and are displayed. No fixture pins
these layouts on this profile.
The local annotation
displays of majors 25, 26 and 28 and the local display record kept by major23
frame on every generation, as does the major26/28 leader display on majors
11–24, 26 and 28–31; major27 also frames the border placement. Hole notes and
further annotation nodes that production drawings store (notes with leaders,
ordinate and chained sets, frames and tables) frame with the same local and
leader display layouts on the generations where they were observed; majors
11–14 and 15–22 are each admitted as a block. A node of a generation that is
not listed stays an omission (`sheet_node_not_decoded`). Their displays are
`experimental_partial` and nothing about them is qualified.

A display reference may name a historical target context on every profile: a
sheet whose saved display was not rewritten by the document's last save keeps
naming the context it was saved with (native major23 saves; production
drawings of majors 24 to 27 and 29 to 31). It is admitted only inside the
target's own ordered revision ranges, after the object's creation. A display
group with a cross-segment child is omitted
(`cross_segment_display_children_not_supported`) instead of discarding its
sheet, also on every profile (native major23 saves and a production major29
drawing).

Majors 11 to 14 (Inventor 11 and 2008 to 2010) were also observed on production
drawings without native captures and are framed as candidate profiles:
`idw-rse29-meta6-major11-zlib-framing-candidate`,
`idw-rse30-meta7-major12-zlib-framing-candidate` (and likewise for 13) and
`idw-rse31-meta7-major14-zlib-framing-candidate`, with typed fields
`idw-majorNN-typed-fields-candidate`. Their RSeDb schemas 29 and 30 keep the
schema 31 header and registry entries, but the registry ends with two lists of
class names instead of identifiers, and schema 29 node records are 18 bytes.
Schemas 29 and 30 are admitted for drawings only; parts and assemblies still
require schema 31. Meta stream versions 6 and 7 share the version 8 body;
version 6 also stores a fourth state word and a 32-bit time value between its
timestamps. Each profile admits only the Meta version it was observed with
(6 for major11, 7 for majors 12 to 14), before decompression.

These majors store the major15 record layouts, except that every class layer
and nested section of a record ends with a u32 marker holding its byte length.
The Meta block table lists the same values after each record's length word, in
section pre-order, so those words are not record slots: stored references
count records only. Each decoded record must close exactly the listed sections;
the unread part of a prefix observation may hold class-layer markers only, each
checked at its own offset. `Limits.max_records` bounds the records of these
block tables rather than their words, and framing charges the markers once.
Observed per-major differences: major12 places the first layer boundary of the
document's 36-byte span four bytes later than majors 13 and 14, and its text
records have no trailing zero byte; major11 shares both and also omits the
trailing zero byte of point lists and the flags byte of layer bindings, keeps
one layer flag byte instead of three, ends a font entry with one float instead
of two floats and three flag bytes, and ends its view placements without the
unresolved byte that majors 12 to 15 keep. A layer marker splits the point
marker's trailing bytes on these majors, so they are kept as two floats, a
short (a byte on major11) and a word, all unresolved. Sheet definitions keep
the prefix-only observation of majors 15 to 22. Border placements, the local
annotation and leader displays admitted for majors 15 to 22, RGBA view caches
and triangle batches with index flags 0 decode, and color mask 8 is read as on
the other profiles (below). Table placements whose
display reference addresses no display root, image placements and filled
annotation circles remain omissions. Their displays are `experimental_partial`
and nothing about them is qualified. Like every other profile, large drawings
of these majors depend on the input-size allowances described above.

Majors 6 to 10 (Inventor 6 to 10) were observed on production drawings in an
older container and are framed as candidate profiles
(`idw-rse16-meta3-major6-zlib-framing-candidate` and likewise through
`idw-rse26-meta5-major10-zlib-framing-candidate`). There every saved state
lives in a `V<n>` storage of `/RSeStorage`: its RSeDb stream (schemas 12, 16,
21 and 26) holds a longer header, the documents it names and the segment
registry itself, and the Meta, B and revision streams sit beside it. There is
no RSeSegInfo stream. The database stream is read in order to its last byte;
nothing in it is located by its shape, and it must name the storage it is read
from. When a drawing holds several storages the highest-numbered one is read
(`rse.database_storage_selected`; a candidate rule) and the streams of the
others are listed as `storage_not_selected`. Schema 12 and 16 registry entries
store one type word, lead each reference with its own word and have neither a
node list nor a tail; schema 21 entries store one type word; schema 26 entries
are those of schema 29. The old container is admitted for drawings only.

Their Meta streams are versions 3 (majors 5 to 7), 4 (majors 8 and 9) and 5
(major 10), selected by the profile before decompression. They share the
version 6 header and body except for two tables. A row of section 2 is 32
bytes in version 3, where it leads with the revision identifier itself because
such drawings store no revision table, and 20 bytes in version 4 (the later
row and ten unresolved bytes). Entries of section 7 are not fixed-width: each
leads with the 32 bytes of a later entry, followed by the identifier of the
database that holds the segment and counted texts, which are framed and never
opened (`MetaReferenceTable.entry_offsets` lists the entry starts). Revision
tables of versions 1 and 2 store fixed-width entries: the identity and 4 or 20
unresolved bytes. B streams keep envelope byte 3 through major 8 and 4 from
major 9.

Majors 6 to 10 store the layered major11 record layouts with these observed
differences. The document's third span before its sheet list is four bytes
shorter on majors 6 to 9. Placements of majors 6 to 8 have no branch byte
between the display reference and the definition reference. View placements
end after the style word, without the bounds of the saved view cache, so a
cache cannot be placed: the view is kept and its image is an omission
(`view_cache_bounds_absent`). Point markers of majors 6 to 8 end their layer
right after the two floats. Triangle batches end with two words that are not
always zero. Attribute lists of majors 6 to 8 keep empty slots as zero
entries, which are skipped. Major 9 layer definitions store 20 more bytes
before the name and nest the name and the following word as a section. The
transformed display admitted with the extended records stores two more words
on majors 8 to 10.

Majors 6 to 8 store no layer table. An object's own width and line type are in
a stroke override with mask 1, whose section ends with one float (majors 6 and
7) or two (major 8) and is followed by one word. With list type 2 it stores
the width and the dash lengths in source units: on production drawings the
lengths are the nominal pattern of the line type scaled by the width, and
chain lines pass through circle centres far more often than continuous lines.
The other form observed (list type 0, width 1) is not a length; it keeps the
inherited stroke (`stroke_override_form_not_interpreted`). Later majors are
still read from mask 8 only.

A production major 6 drawing also stores ellipses in the plane of the sheet as
a record of its own: ten doubles, the centre, two radii, the axes as the rows
of a 2x2 matrix and an angle range. It is decoded on major 6 when the axes
form a reflection, which is what was observed. The radii belong to the rows in
their order: lines of the same view touch the ellipses at the ends of those
axes, and none do with the radii exchanged. The sense of the angle was not
established. The arcs of one ellipse add up to whole turns in one style there,
so a partial arc is displayed and flagged
(`planar_ellipse_arc_sense_unverified`). Later majors store the same record;
it stays undecoded there.

Not read on these majors: color, stroke and boolean attribute records of the
sheet segment (annotations keep the default color and width), a point record
of the sheet segment, image placements (a shorter record), some triangle
batches and stroke overrides with other masks. Major 5 (RSeDb schema 12) is
framed only: its sheet list, triangle batches and view placements were not
established, so it ends without a stored display. These displays are
`experimental_partial` and nothing about them is qualified.

Other unlisted versions remain unsupported, as do other RSeDb schemas and the
old container for parts and assemblies.
[check_legacy_drawings.py](../scripts/check_legacy_drawings.py) rechecks a
local directory of private drawings of majors 6 to 14 (`--input` or
`INVENTOR_KIT_LEGACY_DRAWINGS`); it reports structural counts only and is not
part of the published regression inputs.

The production drawings above also exercised flagged tolerances that keep a
sheet displayable instead of discarding it: registry entries with a zero node count, empty display
attribute lists on every profile, saved triangle batches of any multiple of
three vertices (at most 3,072), inherited stroke width (-1) outside the native
major31 tuple (`stroke_override_width_inherited_unverified`), zero stroke
override width (`stroke_override_width_zero_unverified`, observed on production
major17/25 drawings; the inherited width is kept), zero layer width
(`layer_width_zero_unverified`), texts in the two counted text fields that
follow the sheet name of a sheet definition from major25
(`sheet_link_text_unresolved` and `sheet_link_second_text_unresolved`; what
they name is not established), bytes after those texts on major29 and later
(`sheet_link_tail_unresolved`, the bytes stay visible), a stroke override
dash of zero length (a dot, as in AutoCAD line type definitions: `style.dash`
keeps the zero and the SVG output draws the dot as long as the line is wide),
view caches that are not decoded (`view_cache_not_decoded`), view caches whose
bounds are the empty box (`view_cache_bounds_empty`: minimum `+DBL_MAX`,
maximum `-DBL_MAX`; the view is kept without its image), invalid image
placements (`unsupported_image_placement`) and color mask 8 outside major24
(`display_color_mask8_unverified`: read like the native-matched major24
override instead of omitting the subtree; observed on production drawings of
most profiles). Other color masks still omit their subtree
(`display_color_mask_not_interpreted`). Unbound sheets list the binding
errors seen while probing SM segments (`space_binding: …`).

The fixture manifest pins source commits, sizes and SHA-256 hashes. CAD inputs
are downloaded separately for validation; they are not bundled in releases and
the manifest does not grant redistribution rights. Regression inventories cover
283,487 records across nine drawings, including the existing major23/31 inputs.

## Display requests and sheet resources

`drawing.render_sheet(sheet_id=sheet.id, allow_partial=False)` requests a millimeter
`SheetDisplay`. An invalid or foreign sheet ID raises `DrawingDisplayError` with
code `drawing.invalid_sheet_id`. Unknown units or placement raise `DrawingDisplayError` even when
`allow_partial=True`; inspect its `sheet_id`, `diagnostics` and `omissions`.
All current drawing profiles still have unverified physical units, so this entrypoint
refuses them. `sheet.items` and the default Viewer expose the supported saved
content in source coordinates without physical-unit conversion. Content coverage stays `unknown`, with
`snapshot_kind=saved` and `reference_freshness=unverified`.

The Viewer loads the selected sheet on demand and discards stale
responses when switching sheets. Sheet and image resources are checked before
being made available.
Sheet wire format v4 shares styles, view member references, placements and source
bases without dropping provenance. Item IDs are reconstructed exactly from the
input/sheet/segment/placement/record identity. The loader also reads v1/v2/v3.
Invalid indices, byte ranges and duplicate IDs are rejected before display. The private Rust-to-Python
transport also shares styles while retaining the 96 MiB output ceiling.
The Python drawing API and downloaded SVG/report retain their existing format.
Each sheet JSON is limited to 32 MiB. Sheets and images together are limited to
128 MiB or the lower Viewer buffer limit. The 16 MiB metadata ceiling is separate;
none of these byte limits promises bounded RSS or elapsed time.

## Reports and offline SVG

```python
from inventor_kit import read_drawing_file

drawing = read_drawing_file("drawing.idw")
report = drawing.report()  # JSON-compatible inventory, raw text and omissions
sheet = drawing.sheets[0]
detailed = drawing.report(sheet_id=sheet.id, details=True)
svg = drawing.to_svg(sheet_id=sheet.id, allow_partial=True)  # str
saved = drawing.export_svg("sheet.svg", sheet_id=sheet.id, allow_partial=True)
```

`export_svg` creates a new SVG and `.svg.json` sidecar without overwriting either.
The JSON follows [drawing report v1](../schemas/drawing-report-v1.schema.json),
including input and output hashes, original text/font data, saved view references,
sources and omissions. Embedded image bytes are in the SVG, not the JSON.
`to_svg` and `export_svg` require explicit partial opt-in, accept `max_bytes` up to
32 MiB and require a sheet ID for documents with more than one sheet. Unavailable
sheets and foreign-input IDs raise `DrawingDisplayError`. API `report()` returns
a dictionary; CLI serialization is bounded and supports batch JSONL.

The Viewer, Python API and CLI share this SVG renderer. **Save partial SVG**
downloads the selected sheet with images embedded; **Save report** downloads its
provenance JSON. Export includes the full saved sheet even after zooming,
searching, selection or hiding text/curves. It can be opened after the Viewer
server stops, without network access. The SVG identifies the source and sheet,
and uses a pixel viewport over unverified source coordinates, with no mm claim.
Fonts are not embedded; installed fonts and browser font-metric support still
affect the result. XML-incompatible characters are replaced only in the SVG;
the JSON preserves the original string. Saving SVG does not enable the separate
millimeter `render_sheet` API or qualify current state or annotation semantics.

## Unit precision and general line-style evidence

[measure_drawing_precision.py](../scripts/measure_drawing_precision.py) checks the
four pinned unit controls against API cm values, SVG line coordinates and native
PDF vectors separately, without fitting scale or position. It records errors at
a 0.001 mm threshold. The existing 400 dpi PDFs differ by up to 0.028 mm in line
coordinates and about 0.139 mm in paper size, so they cannot serve as that precision
reference. Saved/API agreement applies only to these snapshots, not general IDW
units or printer calibration. The private controls, `pdfinfo` and `mutool` are required.

```sh
python scripts/measure_drawing_precision.py --input /path/to/units --output precision.json
```

[create_drawing_linetype_controls.ps1](../scripts/create_drawing_linetype_controls.ps1)
creates 38 new IDW/API/PDF specimens covering 15 built-in patterns through layer
inheritance and entity overrides, plus isolated weight, scale and weight-dependent
scaling controls. Use Windows PowerShell 5.1 with Inventor running and all existing
documents closed. It does not update existing IDW files or global styles.
The 38 controls were captured and checked in Inventor 2027.1 (major31). The
experimental decoder now supports nominal arrays for all 15 built-in layer
patterns when the observed layer and binding scales are 1, including width-based
scaling. Explicit arrays already contain entity scale and are not scaled twice.
Saved pattern IDs are distinct from [API enum values](https://help.autodesk.com/cloudhelp/2024/ENU/Inventor-API/files/LineTypeEnum.htm);
names and enum values alone do not establish dash arrays.

```powershell
.\scripts\create_drawing_linetype_controls.ps1 -OutputDirectory C:\Evidence\linetypes-new
```

```sh
python scripts/validate_drawing_linetype_controls.py --input /path/to/linetypes-new --output acquisition.json
```

Use new output paths. The acquisition gate rejects failed/missing getters, changed
saved state, duplicate cases and mismatched source hashes. A pass still reports
`pattern_mapping_qualified=false`; acquisition alone never admits a decoder.
The separate pinned regression check is:

```sh
python scripts/measure_drawing_linetypes.py --input /path/to/linetypes-new --output linetypes.json
```

Native PDF endpoints adjust dash period and phase to fit each line. The Viewer
and saved SVG now fit observed two-point straight lines to whole periods, with
half a dash at each endpoint. Actual SVG stroke endpoints across the 38 major31
standard-pattern controls match PDF within 0.00265 mm (0.01 mm threshold).
The observed major26/28/29 hidden lines and short major24 projection-symbol lines
also use fitting; lines shorter than one nominal period use equal dash/gap/dash
thirds. Of 197 straight lines in six preserved drawings, 175 match PDF endpoints
within 0.05 mm; 22 tiny or overlapping/ambiguous lines remain unresolved.
Major24 is limited to short lines; major31 is limited to at least one period.

Source coordinates, nominal arrays and provenance are unchanged. Source styles
retain `dash_phase_and_fit_unverified`; SVG `data-dash-rendering` and sidecar
`export.dash_rendering` distinguish fitted lines from nominal rendering.
Curves, polylines with three or more points, unobserved patterns and half-period
rounding ties retain nominal rendering. Curve phase, major23 layer patterns,
custom `.lin`, non-unit layer scales and independent holdouts remain unqualified.
Setting a sketch default
explicitly can create a continuous override; the collector leaves inherited
properties untouched. The observed major31 default-width sentinel now preserves
the layer width instead of making the sheet unavailable.
