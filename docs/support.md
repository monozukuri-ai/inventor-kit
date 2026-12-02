# Supported scope

IDW also has a separately labelled [experimental saved 2D path](drawing.md). This does not qualify drawing semantics, physical units or native accuracy.

English | [日本語](support.ja.md)

`inventor_kit.capabilities()` returns the
[machine-readable capability table](../python/inventor_kit/capabilities.json).
It declares format support; it does not prove successful execution on a
particular host or successful CI on each operating system.

| Area | Validated scope | Unsupported or unverified |
| --- | --- | --- |
| IPT / IAM / IDW / IPN | CFB, OLE properties with resource limits, and selected thumbnails | Drawing, feature, and PMI semantics |
| Saved IPT geometry | Validated structures for RSeDb schema 31, Meta 8, and PmBRep major 19 / 20 / 23 / 25 / 26 / 28 / 30 / 31. Candidates: major 21 / 22 / 24 / 27 / 29 (see below) | Extrapolation to adjacent versions or unknown layouts |
| Kernel | Observed SAB save versions 22000 / 22100 / 22400 / 22600 / 22700 / 22900 / 23100 / 23200, and 22200 / 22300 / 22500 / 22800 / 23000 for the candidate majors; zlib / zstd | All entities in each version; history reevaluation |
| Geometry output | Analytic surfaces and limited NURBS, trims, and tolerance data; B-spline fits stored in the file for procedural curves and surfaces, as derived geometry with a warning | Approximations computed by this library; procedural geometry without a stored fit (helical threads) |
| IAM | UFRx schema 12 (major 21 / 25) and 15 (30 / 31), saved references and placements. Schema 12 also exposes mate, flush and insert records | `.ipj` resolution, constraint solving, native colors |
| State | Saved candidates, provenance, diagnostics, and explicit unverified status | Determining the current Model State, visibility, or substitution state |
| STEP | XDE roundtrip checks for hierarchy, names, rigid placements, part RGB, and geometry metrics | Independent comparison against native Inventor state or colors |

A **candidate** segment major is one that was observed and is framed like its
validated neighbours, but has no pinned regression fixture. Its table is read
with `profile_status == "candidate_stored_table"` and the warning
`candidate.profile_candidate`; validated majors report
`supported_stored_table`. A candidate pairs one major with one SAB save version:
21 with 22200, 22 with 22300, 24 with 22500, 27 with 22800 and 29 with 23000.
Majors 21 and 24 are read from the public parts of the vise and rim drawing
sets; those parts are not yet entries of the regression manifest. Majors 20 and 23 have SHA-256-pinned download-only fixtures in the regression manifest.

Use `inspect_part_history_file(path)` or `python -m inventor_kit --history part.ipt` to read
saved numeric parameters, sketch coordinates (cm), transforms, dimensions and
feature records. `history_tree.roots` and each entry's `owner_node` and
`child_nodes` give the ordered tree, including the end-of-part marker.
Extrusions expose the sketch, operation, distance parameter and extent fields
when their stored types match. A raw reference retains its flag bit. Node IDs
are one-based within the segment. Parameter values use the saved units.
`inspect_assembly_file(path).constraints` and `--assembly-records` expose
saved constraint parameters, target geometry and occurrence paths. The reader
does not solve constraints or rebuild editable features.

The complete IAM section-version sequence is recorded in the capabilities JSON.
Acceptance requires header, index, and record structure validation in addition
to version checks. The library uses `MODEL_API_VERSION=2` and version 1 of the
document, candidate, and assembly APIs.

Geometry conversion handles planes, lines, circles and ellipses, cylinders and
cones, elliptical cylinders, selected sphere and torus forms, explicit NURBS,
limited subtype references, degenerate edges at cone apices, circular holes on
spheres, and coaxial sections of elliptical cones. On circular cylinders and
cones it also handles holes inside a boundary that crosses the chart seam, and
holes between two complete rims such as a cross hole or a keyway. ASM 22700
tolerance data is
read through partial views; only vertices that match stored endpoints within
the source tolerance are used. Unsupported subtypes, trims, and tolerant
edges/coedges retain their original data and diagnostics, and stop conversion.
Partial geometry is not returned as a complete solid.

Retaining history as original bytes does not establish semantic interpretation
or agreement with the current state. Returning multiple stored databases or
candidates is distinct from selecting the current state. Feature editing,
history reconstruction, constraint solving, PMI/GD&T, sheet metal unfolding,
and reading native display meshes are outside the supported scope.

The optional [local viewer](viewer.md) generates display meshes from successfully
converted IPT B-rep shapes and explicitly permitted IAM saved placements. IAM
retains the occurrence hierarchy and omission reasons; partial display requires
an additional opt-in. It also shows document information and saved previews.
It does not extend native geometry, assembly-state, or drawing support.

## Experimental part writing

The [writer](part-writer.md) supports a bounded single-solid metric IPT profile.
Planar/cylindrical faces and line/circle/ellipse edges can be authored from CadQuery
or STEP occurrences. IDW writing, general surfaces, multiple-body IPTs and
feature-history reconstruction are outside scope. Native acceptance was checked
on a fixed development corpus and Inventor build; every new output retains
`native_validation="not_run"`.

The [assembly writer](assembly-writer.md) adds a bounded flat IAM profile for newly
authored IPTs. Its bounded profile passed native open/save/reopen and moved-bundle qualification.
