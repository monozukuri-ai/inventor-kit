"""Read Inventor parts through the Rust CFB/RSe/SAB pipeline."""
from __future__ import annotations

from dataclasses import dataclass
import json
from pathlib import Path
from typing import TYPE_CHECKING

from . import _inventor
from .writer import PartBuilder, PartWriteReport, PartWriteError, new_part
from .assembly_writer import AssemblyBuilder, AssemblyWriteReport, AssemblyWriteError, new_assembly
from .limits import Limits, effective as _effective_limits, encoded as _encoded_limits
from .document import (DocumentInfo, Property, PropertySet, Diagnostic, SourceSpan,
                       Thumbnail, FileTime, OleDate, ClipboardData, PropertyArray, _document)
from .geometry import GeometryInventory, GeometrySelection, KernelCandidate, SegmentInventory, _geometry
from .conversion import BodyConversion, PartConversion, BodyConversionError, ConversionDiagnostic
from .assembly import (AssemblyDocument, SavedOccurrence, AssemblyDefinition, AssemblyInstance,
                       InventorAssembly, FileSystemResolver, AssemblyConversion, AssemblyConversionError,
                       AssemblyOmission, inspect_assembly, inspect_assembly_file, read_assembly_file)
from .drawing import (DrawingDocument, DrawingSheet, DrawingView, DrawingItem, DrawingImage,
                      DrawingDisplayError, SheetDisplay, DrawingLimits,
                      read_drawing, read_drawing_file)

if TYPE_CHECKING:
    from cq_acis import AcisModel


def capabilities() -> dict:
    """Return declared bounded support; does not claim host/CI or vendor validation."""
    from importlib.resources import files
    result = json.loads(files(__package__).joinpath('capabilities.json').read_text(encoding='utf-8'))
    result['part_writer']['available'] = hasattr(_inventor, 'encode_analytic_part')
    result['assembly_writer']['available'] = hasattr(_inventor, 'encode_fixed_assembly')
    return result


@dataclass(frozen=True)
class InventorDocument:
    """Inventory and the sole typed part carrier, when structurally resolved.

    ``decoded_subset`` describes the shared model, not successful exact geometry
    conversion. Inspect model diagnostics and call to_cadquery for that check.
    """
    summary: dict
    model: AcisModel | None
    kernel_bytes: bytes | None
    metadata: DocumentInfo | None = None
    geometry: GeometryInventory | None = None

    def convert_bodies(self, *, backend: str = "auto") -> PartConversion:
        """Convert saved bodies independently, retaining every failure and source.

        ``backend`` selects the shape library: ``"cadquery"`` (CadQuery shapes,
        needs ``inventor-kit[cadquery]``), ``"occt"`` (OCCT ``TopoDS_Shape``
        objects, needs only ``inventor-kit[occt]``) or ``"auto"``, which uses
        CadQuery when it is installed and OCCT otherwise.
        """
        from .conversion import convert_bodies
        return convert_bodies(self, backend)

    def to_occt(self) -> tuple:
        """Convert every stored body to an OCCT ``TopoDS_Shape`` without CadQuery.

        Like ``to_cadquery``, any body that cannot be converted raises; use
        ``convert_bodies(backend="occt")`` to keep per-body results.
        """
        if self.model is None:
            if self.metadata is not None and self.metadata.stages.geometry == "not_attempted":
                raise ValueError("Geometry was not requested; use read or read_file")
            raise ValueError("Inventor geometry unavailable: " + "; ".join(self.summary["diagnostics"]))
        if not self.model.bodies():
            raise ValueError("The stored B-rep table contains no decoded bodies")
        from cq_acis import convert_model_occt
        return convert_model_occt(self.model)

    def to_cadquery(self):
        if self.model is None:
            if self.metadata is not None and self.metadata.stages.geometry == "not_attempted":
                raise ValueError("Geometry was not requested; use read or read_file")
            raise ValueError("Inventor geometry unavailable: " + "; ".join(self.summary["diagnostics"]))
        if not self.model.bodies():
            raise ValueError("The stored B-rep table contains no decoded bodies")
        from cq_acis import to_cadquery
        return to_cadquery(self.model)


def read(data: bytes, *, source_id: str = "inventor-input", candidate_id: str | None = None,
         require_current_state: bool = False, limits: Limits | None = None) -> InventorDocument:
    """Decode bytes offline. Invalid containers raise; unsupported profiles report."""
    summary, model, kernel = _inventor.read(data, source_id, candidate_id, require_current_state, _encoded_limits(limits))
    summary = json.loads(summary)
    return InventorDocument(summary, model, kernel, _document(summary["document"]), _geometry(summary["geometry"]))


def inspect(data: bytes, *, source_id: str = "inventor-input", include_candidates: bool = False,
            limits: Limits | None = None) -> InventorDocument:
    """Read metadata; optionally inventory SAB candidates without Python geometry imports."""
    summary = json.loads(_inventor.inspect(data, source_id, include_candidates, _encoded_limits(limits)))
    return InventorDocument(summary, None, None, _document(summary["document"]), _geometry(summary["geometry"]))


def _file_bytes(path: Path, limits: Limits | None = None) -> bytes:
    limit = _effective_limits(limits).max_file_bytes
    if path.stat().st_size > limit:
        raise ValueError("file byte limit exceeded")
    with path.open("rb") as source:
        data = source.read(limit + 1)
    if len(data) > limit:
        raise ValueError("file byte limit exceeded")
    return data


def read_file(path: str | Path, *, candidate_id: str | None = None, require_current_state: bool = False,
              limits: Limits | None = None) -> InventorDocument:
    path = Path(path)
    return read(_file_bytes(path, limits), source_id=str(path), candidate_id=candidate_id,
                require_current_state=require_current_state, limits=limits)


def inspect_part_history(data: bytes, *, source_id: str = "inventor-input", limits: Limits | None = None) -> dict:
    """Read saved parameter values, sketch records and ordered browser labels."""
    return json.loads(_inventor.inspect_part_history(data, source_id, _encoded_limits(limits)))


def inspect_part_history_file(path: str | Path, *, limits: Limits | None = None) -> dict:
    path = Path(path)
    return inspect_part_history(_file_bytes(path, limits), source_id=str(path), limits=limits)


def inspect_file(path: str | Path, *, include_candidates: bool = False, limits: Limits | None = None) -> InventorDocument:
    path = Path(path)
    return inspect(_file_bytes(path, limits), source_id=str(path), include_candidates=include_candidates, limits=limits)


from .step_parts import StepPartLimits, StepPartWriteError, StepPartWriteReport, write_step_parts


__all__ = ["PartBuilder", "PartWriteReport", "PartWriteError", "new_part",
           "AssemblyBuilder", "AssemblyWriteReport", "AssemblyWriteError", "new_assembly",
           "StepPartLimits", "StepPartWriteError", "StepPartWriteReport", "write_step_parts",
           "Limits", "capabilities", "InventorDocument", "DocumentInfo", "Property", "PropertySet", "Diagnostic", "SourceSpan",
           "BodyConversion", "PartConversion", "BodyConversionError", "ConversionDiagnostic",
           "Thumbnail", "FileTime", "OleDate", "ClipboardData", "PropertyArray", "GeometryInventory", "GeometrySelection",
           "KernelCandidate", "SegmentInventory", "read", "read_file", "inspect", "inspect_file",
           "AssemblyDocument", "SavedOccurrence", "AssemblyDefinition", "AssemblyInstance", "InventorAssembly",
           "FileSystemResolver", "AssemblyConversion", "AssemblyConversionError", "AssemblyOmission",
           "inspect_part_history", "inspect_part_history_file", "inspect_assembly", "inspect_assembly_file", "read_assembly_file",
           "DrawingDocument", "DrawingSheet", "DrawingView", "DrawingItem", "DrawingImage", "DrawingDisplayError", "DrawingLimits", "SheetDisplay", "read_drawing", "read_drawing_file"]
