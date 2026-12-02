"""Read saved IPT design records and schema-12 IAM targets from pinned public files."""
from collections import Counter
import json
from pathlib import Path
import subprocess
import sys
import unittest

import inventor_kit as ik


PUBLIC = Path(__file__).resolve().parents[1] / "fixtures/public"
VISE = PUBLIC / "drawings/vise/Final Project Assembly.iam"


class SavedDesign(unittest.TestCase):
    def test_history_links_preserve_ids_order_and_parameter_units(self):
        history = ik.inspect_part_history_file(PUBLIC / "SamplePart.ipt")
        self.assertEqual(history["status"], "decoded_subset")
        self.assertEqual(len(history["parameters"]), 16)
        parameters = {p["node"]: p for p in history["parameters"]}
        self.assertEqual((parameters[61]["name"], parameters[61]["evaluated_value"]), ("d0", 1.5))
        units = {u["node"]: u["storage_unit"] for u in history["units"]}
        self.assertEqual(units[parameters[61]["unit_ref"] & 0x7fffffff], "cm")
        tree = history["history_tree"]
        entries = {entry["owner_node"]: entry for entry in tree["entries"]}
        root, = tree["roots"]
        end, = tree["end_of_part"]
        self.assertEqual(entries[root]["child_nodes"][-1], end)
        self.assertEqual(entries[15]["name"], "Extrusion1")
        extrusion = next(f["extrusion"] for f in history["features"] if f["node"] == 15)
        self.assertEqual(extrusion["operation"], "new")
        self.assertEqual(extrusion["sketch_nodes"], entries[15]["child_nodes"])
        self.assertEqual(parameters[extrusion["distance_parameter_node"]]["name"], "d2")
        self.assertEqual(len(history["sketches"]), 2)
        self.assertTrue(any(e["kind"] == "point" for e in history["sketch_entities"]))
        self.assertTrue(any(c["kind"] == "distance" for c in history["sketch_constraints"]))
        self.assertEqual(parameters[61]["source"]["byte_domain"], "inflated_stream")
        self.assertFalse(history["diagnostics"])

    def test_history_is_bounded_and_rejects_an_assembly(self):
        history = ik.inspect_part_history_file(PUBLIC / "SamplePart.ipt", limits=ik.Limits(max_total_inflated_bytes=100))
        self.assertEqual(history["status"], "unavailable")
        self.assertTrue(history["diagnostics"])
        with self.assertRaisesRegex(ValueError, "identified IPT"):
            ik.inspect_part_history_file(VISE)

    def test_2016_2019_geometry_and_sab_header(self):
        from OCP.BRepGProp import BRepGProp
        from OCP.GProp import GProp_GProps
        for name, version, faces, volume in [
            ("Climb HOok pt 1.ipt", 22100, 11, 27273.2492959),
            ("Stop Button Base.ipt", 22400, 22, 13171.578539),
        ]:
            with self.subTest(name=name):
                doc = ik.read_file(PUBLIC / name)
                self.assertEqual(int.from_bytes(doc.kernel_bytes[15:19], "little"), version)
                self.assertEqual(int(doc.model.metadata.save_version), version)
                self.assertEqual(doc.geometry.candidates[0].profile_status, "supported_stored_table")
                shape, = doc.to_cadquery().vals()
                self.assertTrue(shape.isValid())
                self.assertEqual((len(shape.Solids()), len(shape.Faces())), (1, faces))
                props = GProp_GProps()
                BRepGProp.VolumeProperties_s(shape.wrapped, props, 1e-10, True, False)
                self.assertAlmostEqual(props.Mass(), volume, places=4)

    def test_vise_occurrences_and_constraint_targets(self):
        assembly = ik.inspect_assembly_file(VISE)
        self.assertEqual(assembly.status, "decoded_subset")
        self.assertEqual(assembly.summary["constraint_status"], "decoded_subset")
        self.assertEqual((len(assembly.references), len(assembly.occurrences)), (12, 20))
        base = assembly.occurrences[0]
        self.assertEqual(base.name, "VS-001 (BASE):1")
        self.assertEqual(base.identity["occurrence_flags"], 0x02000200)
        self.assertIs(base.suppressed, False)
        self.assertTrue(all(o.local_transform_mm is not None for o in assembly.occurrences))
        plate = next(o for o in assembly.occurrences if o.occurrence_id == 3)
        expected = ((0, 0, 1, -147.6375), (0, 1, 0, 39.6875), (-1, 0, 0, 0), (0, 0, 0, 1))
        for row, reference in zip(plate.local_transform_mm, expected):
            for value, original in zip(row, reference):
                self.assertAlmostEqual(value, original, places=8)
        self.assertEqual(Counter(c["kind"] for c in assembly.constraints), {"mate":33, "flush":2, "insert":8})
        mate = next(c for c in assembly.constraints if c["node"] == 40)
        self.assertEqual([s["occurrence_path"] for s in mate["sides"]], [[2], [1]])
        self.assertEqual([s["geometry"]["kind"] for s in mate["sides"]], ["plane", "plane"])
        self.assertEqual(mate["parameters"][0]["parameter"]["name"], "d0")
        graph = ik.read_assembly_file(VISE)
        self.assertEqual(Counter(i.resolution for i in graph.instances), {"resolved":20})

    def test_cli_history(self):
        proc = subprocess.run([sys.executable, "-m", "inventor_kit", "--history", str(PUBLIC / "SamplePart.ipt")],
                              capture_output=True, text=True, check=True)
        self.assertEqual(len(json.loads(proc.stdout)["parameters"]), 16)
