# Licensing boundaries and third-party notices

## Earlier inventor-kit material

The original MIT notice, including its `cq-acis contributors` copyright line,
is preserved verbatim in `licenses/inventor-kit-legacy-MIT.txt`. It applies to
material previously offered under MIT, including releases 0.1.0 and 0.2.0 and
public source at `440f149fe96a4c8e7f207ce621919284f6a1f621`. The origin of that
collective attribution has not been established; it is retained rather than
reassigned. The new license notice identifies UnRobotics Inc. as licensor,
not as the asserted owner of all existing contributions.

The cq-acis dependencies and the adapted SAB decoder retain their MIT terms.
No additional rights in third-party code, data, trademarks or patent claims
are created by an inventor-kit commercial agreement.

## Format and implementation references

- Saved IPT history and schema-12 IAM layout handling adapt the Rust readers
  in [solidcraft-inventor-import](https://github.com/patrickiel/solidcraft-inventor-import/tree/bf719b8e0a56e14b1f8ae6624322b7f0ccf75196/crates/inventor-core/src).
  Copyright (c) 2026 Patrick Demichiel. The selected MIT license is reproduced
  in `licenses/solidcraft-inventor-import-MIT.txt`.
- `inventor-core/src/sab_legacy` adapts the SAB and explicit-spline decoder
  from [acis-core at 90a670f](https://github.com/monozukuri-ai/cq-acis/tree/90a670f9ec6ce3726ff77b3c5b221f9fcbdfccfb/crates/acis-core/src)
  for ASM 22100 and 22400. Copyright (c) 2026 cq-acis
  contributors. Its MIT notice is in `licenses/cq-acis-MIT.txt`.

- cadmpeg project, commit `faa73bfdaa29a7b4fb5c6998c1bdedfec8fac9d7`:
  https://github.com/cadmpeg/cadmpeg/tree/faa73bfdaa29a7b4fb5c6998c1bdedfec8fac9d7
  RSe registry/meta tables/record trailers and typed carrier selection were
  implemented using its format notes and Apache-2.0 reference source.
  The UFRx/AmDc/AmGraphics reader also uses its external_reference.rs and
  assembly.rs as layout references. The observed schema-15 profiles have
  additional fields compared with the reference files' synthetic fixtures. Filesystem resolution and graph expansion
  are implemented here. No GPL InventorLoader code is incorporated.
  The ASM format notes are CC-BY-4.0 (https://creativecommons.org/licenses/by/4.0/).
  The license text is preserved in `licenses/CC-BY-4.0.txt`.
  Attribution: the cadmpeg project. These are adapted notes and a smaller independently written reader, not a complete port.
  The Apache license copy is `licenses/cadmpeg-Apache-2.0.txt`. This project implements a smaller reader
  and adds zstd envelopes checked by adversarial tests and public files and bounded profile gates.
- Additional native part inventory references: cadmpeg format notes and layout
  table at commit `9d36a963e9ebfe45c6547d4f9b7147fd29eae532`:
  https://github.com/cadmpeg/cadmpeg/tree/9d36a963e9ebfe45c6547d4f9b7147fd29eae532/docs
  Attribution: the cadmpeg project; the format notes are CC-BY-4.0 and the layout
  table is Apache-2.0. The major-31 part record observations are independently
  derived from hash-bound native controls. The reference's older feature layouts
  are not treated as a major-31 specification or a qualified native writer.
- cq-acis (monozukuri-ai), MIT: the shared Rust model and SAB reader use
  crates.io `acis-core`; the Python conversion uses `acis-py-bridge`.
  https://github.com/monozukuri-ai/cq-acis
  License: `licenses/cq-acis-MIT.txt`.
- ezdxf, Manfred Moitzi, MIT: SAB tags and independent fixture/token oracle.
  https://github.com/mozman/ezdxf
  License: `licenses/ezdxf-MIT.txt`.
- encoding_rs 0.8.35, Henri Sivonen and contributors: explicit code-page decoding.
  Used under MIT plus the BSD-3-Clause WHATWG data license. Notices:
  `licenses/encoding_rs-MIT.txt`, `licenses/encoding_rs-WHATWG.txt`,
  `licenses/encoding_rs-COPYRIGHT.txt`.
- crc32fast, MIT: PNG chunk CRC checking. License: `licenses/crc32fast-MIT.txt`.
- sha2 0.10.9 and its supporting Rust dependencies: content-bound candidate IDs
  and source fingerprints. Used under MIT; notices are preserved in
  `licenses/sha2-dependencies-MIT.txt`.
- sha1_smol 1.0.1, BSD-3-Clause with an MIT-licensed SIMD implementation:
  UUID v5 names for assembly state roles. This is identifier allocation, not
  a security hash. License texts and contributor attribution are included in
  `licenses/rust-dependencies.txt`.
- MS-OLEPS and the W3C PNG specification informed the independent document reader.
  Exact sections and limitations are linked from `docs/format-reference.md`.
  olefile and Pillow are validation dependencies only; their source is not copied.

- The optional viewer uses ocp-tessellate 3.5.1 (Apache-2.0), distributed as a
  separate Python dependency: https://github.com/bernhard-42/ocp-tessellate.
  Its tessellator and B-rep edge discretization are called through an adapter.
- The bundled viewer includes three-cad-viewer 5.0.6, Three.js, n8ao and
  postprocessing (MIT). Exact bundled versions and complete license texts are
  in `python/inventor_kit/viewer/static/THIRD_PARTY_LICENSES.txt`, also installed
  under `inventor_kit/viewer/static/`. Build inputs and asset hashes are in the
  adjacent `manifest.json`. https://github.com/bernhard-42/three-cad-viewer

Source provenance and sample hashes are recorded in `fixtures/manifest.json` and
`fixtures/assembly-manifest.json`. GPL InventorLoader code is not incorporated.

## Native dependency notices

`licenses/rust-dependencies.txt` preserves the license and copyright materials
from the locked Cargo dependencies, including target-specific and build tools.
`licenses/rust-dependencies.json` records their versions, selected license paths
and source checksums. The catalog includes build tools for attribution; it does
not claim that every listed tool is linked into every wheel. MIT is selected
where the upstream offers it as an alternative; mandatory data licenses and
the BSD-3-Clause zstd C library license are retained as well.

The distribution SPDX expression accounts for new PolyForm material, earlier
MIT material and bundled MIT JavaScript, Apache-2.0 and CC-BY-4.0 reference
material, BSD-3-Clause data/zstd, and the Zlib implementation. These conditions
apply to the corresponding portions, not as a choice of license for the whole
project. The expression does not automatically incorporate separately installed
Python dependencies.

CadQuery, cadquery-ocp/OCCT and other Python dependencies retain their licenses.
An OEM redistribution that bundles them must also supply the notices and any
source or relinking materials required by those components; a package's top-level
metadata alone does not describe all native libraries inside its wheel.
