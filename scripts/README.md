# Public development tools

English | [日本語](README.ja.md)

Requires Python 3.11 or later. See the [development guide](../docs/development.md)
for standard reproduction steps. Detailed results default to
`internal/reports/latest/`. The tools can run in a clone without internal material.

| Tool | Purpose |
| --- | --- |
| `bump_version.py`, `versioning.py` | Update the single Cargo version and locks, or check them with `--check --tag vX.Y.Z` |
| `bump_acis.py` | Move the shared ACIS dependency (`acis-core`, `acis-py-bridge`, `cq-acis`) to a published patch release: pins, Python floor, documents, locks and Rust notices together |
| `fetch_public_samples.py`, `fetch_assembly_samples.py`, `fetch_drawing_samples.py` | Fetch fixtures from pinned sources |
| `check_corpus.py`, `corpus_manifest.py`, `run_tests.py` | Verify hashes and dataset splits; run tests with no skips allowed |
| `validate_public_samples.py` | Validate container, shared model, geometry, and optional oracle stages separately |
| `validate_document_samples.py`, `validate_candidate_samples.py` | Validate metadata, saved candidates, and provenance |
| `validate_geometry.py`, `validate_components.py`, `validate_topology.py` | Check frozen geometry metrics, curves, surfaces, and topology |
| `validate_tolerant_trims.py` | Check [tolerant boundaries and finite UV](../docs/tolerant-trims.md) against pinned source components |
| `validate_analytic_closure.py` | Check [cylinder seams, shell closure, STEP and meshes](../docs/validation.md#reproduction-and-optional-oracles), retaining open auxiliary bodies as failures |
| `validate_revolution_trims.py` | Qualify FTC10/CTC02 repaired faces, retained source boundaries, STEP and meshes; requires published cq-acis 0.4.3 or later |
| `validate_assembly.py` | Regression and holdout checks for IAM references, placements, omissions, and STEP |
| `benchmark_parser.py`, `seed_fuzz_corpus.py`, `run_fuzz.py` | Measure fixed inputs and run bounded ASan fuzzing |
| `capture_vendor_oracle.py`, `capture_model_states.py` | Optional Windows / Autodesk oracle capture |
| `drawing_corpus.py`, `capture_drawing_oracle.py`, `drawing_oracle_contract.py`, `validate_drawing_oracle.py` | IDW corpus and [offline capture schema](../schemas/drawing-oracle-v1.schema.json); use each command's `--help` for options |
| `validate_drawing_inventory.py` | Regression-only IDW framing, provisional fields and source ranges; does not qualify [drawing display](../docs/drawing.md) |
| `check_legacy_drawings.py` | Recheck a local directory of private segment major 11-14 IDWs (`--input` or `INVENTOR_KIT_LEGACY_DRAWINGS`); structural counts only, not run by CI |
| `oracle_contract.py`, `compare_state_candidates.py`, `ezdxf_oracle.py` | Oracle contracts and comparisons |
| `check_assembly_writer.py` | Validate typed IAM defaults without private source dependencies |
| `smoke_writer.py` | Installed API/CLI writer qualification using synthetic parts, STEP assemblies and portable IAM bundles |
| `check_dependencies.py`, `check_distribution.py`, `smoke_distribution.py`, `check_release.py` | Dependency, distribution, isolated installation, and release gates |
| `check_public_tree.py`, `summarize_validation.py` | Check public links and generate public aggregates |

Store temporary dependency patches, early byte-level exploration, and code used
to investigate development history in `internal/scripts/`. Public CI does not
invoke that code.
