"""Public parts saved with segment majors that are read as candidates.

The vise and rim drawing sets carry the parts their drawings reference. Those
parts were saved by other Inventor releases than the regression corpus, so they
show what a candidate major reads as. They are fetched with the drawing samples.
"""
from pathlib import Path
import unittest

import inventor_kit as ik

ROOT = Path(__file__).resolve().parents[1]
DRAWINGS = ROOT / 'fixtures/public/drawings'
# The parts of the vise whose saved body converts to a solid.
VISE_SOLIDS = {
    'VS-001 (BASE).ipt', 'VS-002 (SLIDING JAW).ipt', 'VS-003 (JAW PLATE).ipt',
    'VS-004 (VISE SCREW).ipt', 'VS-005(COLLAR).ipt', 'VS-006 (SPECIAL KEY).ipt',
    'VS-007 (HANDLE ROD).ipt', 'VS-008 (HANDLE BALL).ipt', 'VS-009 (SLIDE KEY).ipt',
    'VS-010 (SET SCREW).ipt',
}


class CandidateMajors(unittest.TestCase):
    def assert_candidate(self, path, major, save_version):
        document = ik.read_file(path)
        (candidate,) = document.geometry.candidates
        self.assertEqual(candidate.profile_status, 'candidate_stored_table')
        self.assertEqual((candidate.carrier.segment_major, candidate.carrier.save_version),
                         (major, save_version))
        self.assertIn('candidate.profile_candidate', [d.code for d in candidate.diagnostics])
        self.assertEqual(document.geometry.selection.status, 'selected')
        self.assertIsNotNone(document.model)
        self.assertEqual(int(document.model.metadata.save_version), save_version)
        return document

    def test_capabilities_list_the_candidate_pairs(self):
        geometry = ik.capabilities()['part_geometry']
        self.assertEqual(geometry['segment_majors'], [19, 20, 23, 25, 26, 28, 30, 31])
        self.assertEqual(geometry['candidate_segment_majors'], [21, 22, 24, 27, 29])
        self.assertEqual(geometry['observed_sab_save_versions'],
                         [22000, 22100, 22200, 22300, 22400, 22500, 22600, 22700, 22800, 22900, 23000, 23100,
                          23200])

    def test_vise_parts_are_major_21_with_save_version_22200(self):
        parts = sorted((DRAWINGS / 'vise').glob('*.ipt'))
        self.assertEqual(len(parts), 12)
        converted = set()
        for path in parts:
            with self.subTest(part=path.name):
                document = self.assert_candidate(path, 21, 22200)
                (body,) = document.convert_bodies().bodies
                if body.status == 'converted_solid':
                    converted.add(path.name)
                    self.assertGreater(body.metrics['volume_mm3'], 0)
                else:
                    # A body that does not convert is reported, never dropped.
                    self.assertIn(body.status, ('failed', 'unsupported'))
                    self.assertTrue(body.diagnostics)
                    self.assertIsNone(body.shape)
        self.assertEqual(converted, VISE_SOLIDS)

    def test_sliding_jaw_has_a_slot_between_two_rims_of_a_bore(self):
        # The wall of the bore carries a loop between its two rims; the face is
        # built from the rims and the slot.
        from cq_acis import BodyEntity, CadQueryConverter
        document = ik.read_file(DRAWINGS / 'vise' / 'VS-002 (SLIDING JAW).ipt')
        (body,) = [e for e in document.model.entities if isinstance(e, BodyEntity)]
        converter = CadQueryConverter(document.model)
        converter.convert_body(body)
        self.assertTrue(converter.revolution_hole_faces)
        for record in converter.revolution_hole_faces:
            self.assertEqual(len(record['rim_loops']), 2)
            self.assertTrue(record['hole_loops'])

    def test_rim_part_is_major_24_with_save_version_22500(self):
        document = self.assert_candidate(DRAWINGS / 'rim' / 'RIM.ipt', 24, 22500)
        (body,) = document.convert_bodies().bodies
        # Its torus closes on the axis. cq-acis 0.4.6 builds it; an earlier
        # 0.4 release reports it as outside the converted subset.
        if body.status == 'converted_solid':
            self.assertEqual([d.code for d in body.diagnostics], [])
            self.assertGreater(body.metrics['volume_mm3'], 0)
        else:
            self.assertEqual(body.status, 'unsupported')
            self.assertEqual([d.code for d in body.diagnostics], ['geometry.singular_torus_unsupported'])


if __name__ == '__main__':
    unittest.main()
