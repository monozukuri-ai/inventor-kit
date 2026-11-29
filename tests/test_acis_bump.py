"""The shared ACIS dependency moves in every file at once, or in none."""
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]/'scripts'))
import bump_acis
from bump_acis import GENERATED_FILES, TEXT_FILES, bump_acis as bump, current_versions, stray_mentions

ROOT = Path(__file__).resolve().parents[1]


class AcisBump(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.files = {name: f'{name}: requires ACIS 1.2.3, not 1.2.30 or 11.2.3\n'
                      for name in TEXT_FILES + GENERATED_FILES}
        self.files['Cargo.toml'] = ('[workspace.dependencies]\nacis-core = "=1.2.3"\n'
                                    'acis-py-bridge = "=1.2.3"\nother = "1.2.30"\n')
        self.files['scripts/check_dependencies.py'] = "CQ_ACIS_VERSION = '1.2.3'\n"
        # Notes of a past release and a fixture name keep the number they had.
        self.files['docs/release-notes-v0.1.0.md'] = 'shipped with ACIS 1.2.3\n'
        self.files['fixtures/manifest.json'] = '{"file": "Demo-1.2.3.ipt"}\n'
        for name, text in self.files.items():
            path = self.root/name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text, encoding='utf-8')
        subprocess.run(['git', 'init', '-q'], cwd=self.root, check=True)
        subprocess.run(['git', 'add', '-A'], cwd=self.root, check=True)
        self.calls = []

    def run_tools(self, command, cwd, check):
        self.calls.append(command)

    def read(self, name):
        return (self.root/name).read_text(encoding='utf-8')

    def test_every_named_place_moves_and_the_tools_run_in_order(self):
        self.assertEqual(bump(self.root, '1.2.4', run=self.run_tools), ('1.2.3', '1.2.4'))
        self.assertEqual(current_versions(self.root), '1.2.4')
        for name in TEXT_FILES:
            text = self.read(name)
            self.assertNotRegex(text, r'(?<![\d.])1\.2\.3(?![\d.])', name)
        # Only the whole version is a match, and only in the listed files.
        self.assertIn('other = "1.2.30"', self.read('Cargo.toml'))
        self.assertIn('not 1.2.30 or 11.2.3', self.read('README.md'))
        self.assertEqual(self.read('docs/release-notes-v0.1.0.md'), 'shipped with ACIS 1.2.3\n')
        self.assertEqual(self.read('fixtures/manifest.json'), '{"file": "Demo-1.2.3.ipt"}\n')
        self.assertEqual([command[:3] for command in self.calls], [
            ['cargo', 'update', '-p'], ['cargo', 'update', '-p'], ['uv', 'lock', '--refresh-package'],
            ['cargo', 'fetch', '--locked'], [sys.executable, 'scripts/sync_license_notices.py', '--refresh-rust'],
            [sys.executable, 'scripts/check_license.py'], [sys.executable, 'scripts/check_dependencies.py']])
        self.assertEqual(self.calls[0], ['cargo', 'update', '-p', 'acis-core', '-p', 'acis-py-bridge'])
        self.assertIn('fuzz/Cargo.toml', self.calls[1])
        self.assertEqual(self.calls[2][2:6], ['--refresh-package', 'cq-acis', '--upgrade-package', 'cq-acis'])

    def test_offline_run_passes_the_flag_and_skips_the_index_refresh(self):
        bump(self.root, '1.2.4', offline=True, run=self.run_tools)
        self.assertNotIn('--refresh-package', self.calls[2])
        for index in (0, 1, 2, 3, 6):
            self.assertEqual(self.calls[index][-1], '--offline')

    def test_a_failing_tool_puts_every_file_back(self):
        def fail_late(command, cwd, check):
            self.calls.append(command)
            (self.root/'Cargo.lock').write_text('half written\n', encoding='utf-8')
            if command[0] == 'uv':
                raise subprocess.CalledProcessError(1, command)

        with self.assertRaises(subprocess.CalledProcessError):
            bump(self.root, '1.2.4', run=fail_late)
        for name, text in self.files.items():
            self.assertEqual(self.read(name), text, name)

    def test_a_mention_outside_the_list_fails_and_restores(self):
        (self.root/'docs/new-page.md').write_text('needs ACIS 1.2.3\n', encoding='utf-8')
        subprocess.run(['git', 'add', '-A'], cwd=self.root, check=True)
        with self.assertRaisesRegex(ValueError, 'docs/new-page.md'):
            bump(self.root, '1.2.4', run=self.run_tools)
        self.assertEqual(self.read('Cargo.toml'), self.files['Cargo.toml'])
        self.assertEqual(stray_mentions(self.root, '9.9.9'), [])

    def test_only_patch_moves_of_one_shared_pin_are_automated(self):
        for version in ('1.3.0', '2.0.0'):
            with self.assertRaisesRegex(ValueError, 'patch move'):
                bump(self.root, version, run=self.run_tools)
        with self.assertRaisesRegex(ValueError, 'stable X.Y.Z'):
            bump(self.root, '1.2', run=self.run_tools)
        self.assertEqual(self.calls, [])
        (self.root/'scripts/check_dependencies.py').write_text("CQ_ACIS_VERSION = '1.2.5'\n")
        with self.assertRaisesRegex(ValueError, 'by hand'):
            bump(self.root, '1.2.6', run=self.run_tools)
        (self.root/'Cargo.toml').write_text('[workspace.dependencies]\nacis-core = "=1.2.3"\n'
                                            'acis-py-bridge = "=1.2.4"\n')
        with self.assertRaisesRegex(ValueError, 'one exact workspace pin'):
            bump(self.root, '1.2.6', run=self.run_tools)

    def test_same_version_only_refreshes_locks_and_notices(self):
        self.assertEqual(bump(self.root, '1.2.3', run=self.run_tools), ('1.2.3', '1.2.3'))
        self.assertEqual(len(self.calls), 7)
        for name, text in self.files.items():
            self.assertEqual(self.read(name), text, name)

    def test_the_list_covers_every_mention_in_this_repository(self):
        # The files this checkout tracks that name the current version are
        # exactly the listed ones; a new mention must be added to the list.
        if not (ROOT/'.git').exists():
            return  # An unpacked source distribution has no index to search.
        version = current_versions(ROOT)
        self.assertEqual(stray_mentions(ROOT, version), sorted(TEXT_FILES))
        self.assertTrue(bump_acis.HISTORICAL.fullmatch('docs/release-notes-v0.10.0.md'))


if __name__ == '__main__':
    unittest.main()
