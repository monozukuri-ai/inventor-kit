"""Version/complete artifact gate for an explicit GitHub Release publication."""
import argparse
import json
from pathlib import Path
import urllib.error
import urllib.request

from check_distribution import check
from versioning import check_versions

ROOT = Path(__file__).resolve().parents[1]


def check_tag(tag):
    return check_versions(ROOT, tag)


def artifact_platform(name):
    if name.endswith('.tar.gz'):
        platform = 'sdist'
    elif name.endswith('-win_amd64.whl'):
        platform = 'windows-x86_64'
    elif '-macosx_' in name and name.endswith('_arm64.whl'):
        platform = 'macos-arm64'
    elif '-macosx_' in name and name.endswith('_x86_64.whl'):
        platform = 'macos-x86_64'
    elif '-manylinux' in name and name.endswith('_x86_64.whl'):
        platform = 'linux-x86_64'
    elif '-manylinux' in name and name.endswith('_aarch64.whl'):
        platform = 'linux-arm64'
    else:
        raise ValueError('Unexpected release artifact: ' + name)
    return platform


def artifact_set(paths):
    expected = {'linux-x86_64', 'linux-arm64', 'windows-x86_64', 'macos-arm64', 'macos-x86_64', 'sdist'}
    found = set()
    reports = []
    for path in paths:
        name = path.name
        platform = artifact_platform(name)
        if platform in found:
            raise ValueError('Duplicate release platform: ' + platform)
        found.add(platform)
        reports.append(check(path))  # Registry-only source lock; no bypass flags.
    if found != expected:
        raise ValueError('Incomplete release artifact set: ' + ', '.join(sorted(expected - found)))
    return reports


def viewer_reports(paths, artifacts):
    """Require installed viewer evidence for every released artifact/interpreter."""
    expected = {}
    for artifact in artifacts:
        name = Path(artifact['file']).name
        target = artifact_platform(name)
        for python in (('3.11',) if target == 'sdist' else ('3.11', '3.12')):
            expected[name, python] = (artifact['sha256'], 'linux-x86_64' if target == 'sdist' else target)
    found = set()
    for path in paths:
        report = json.loads(path.read_text(encoding='utf-8'))
        key = (report['artifact']['file'], '.'.join(report['python'].split('.')[:2]))
        if key not in expected or key in found:
            raise ValueError('Unexpected or duplicate viewer qualification')
        sha256, platform = expected[key]
        if report['artifact']['sha256'] != sha256 or report['platform'] != platform:
            raise ValueError('Viewer qualification artifact/platform mismatch')
        if (report['schema_version'] != 1 or report['status'] != 'passed'
                or report['dependency_mode'] != 'published' or report['pip_check'] != 'passed'
                or report['interpreter_shutdown'] != 'passed' or report['current_state_verified'] is not False):
            raise ValueError('Viewer qualification did not pass with published dependencies')
        if report['dependencies']['ocp-tessellate'] != '3.5.1':
            raise ValueError('Viewer qualification used an unexpected tessellator')
        if (artifact_platform(key[0]) == 'linux-x86_64' and key[1] == '3.11'
                and report.get('browser') != 'linux-chromium-passed'):
            raise ValueError('Missing installed Linux wheel browser qualification')
        writer = report.get('writer', {})
        if (writer.get('status') != 'passed' or writer.get('target_years') != [2026, 2027] or writer.get('single_parts') != 1
                or writer.get('batch_occurrences') != 2 or writer.get('cli_occurrences') != 2
                or writer.get('iam_api_occurrences') != 2 or writer.get('iam_cli_occurrences') != 1
                or writer.get('iam_local_relocation') is not True
                or writer.get('native_validation') != 'not_run'
                or not all(writer.get(key) is True for key in ('nested_placement', 'repeated_definition',
                    'metadata', 'existing_output_preserved', 'unsupported_batch_rejected', 'semantic_json_roundtrip'))):
            raise ValueError('Missing installed writer qualification for this artifact/interpreter')
        if key[1] == '3.12':
            browser = report.get('drawing_browser', {})
            os_name = {'windows': 'win32', 'macos': 'darwin', 'linux': 'linux'}[platform.split('-')[0]]
            architecture = 'arm64' if platform.endswith('arm64') else 'x64'
            if (browser.get('status') != 'passed' or browser.get('engine') != 'chromium'
                    or browser.get('platform') != os_name or browser.get('architecture') != architecture
                    or browser.get('installed_wheel') is not True or browser.get('real_sheets') != 5
                    or browser.get('synthetic_controls') != 1
                    or browser.get('physical_scale_verified') is not False
                    or browser.get('native_font_fidelity_verified') is not False):
                raise ValueError('Missing installed drawing browser qualification for this OS')
        cases = report['cases']
        if set(cases) != {'part', 'assembly', 'partial_assembly', 'partial_part', 'drawing', 'partial_drawing', 'drawing_major23'}:
            raise ValueError('Missing viewer qualification scenario')
        # The partial assembly has one part whose geometry cq-acis builds from
        # 0.4.6 on: an install that resolved an earlier patch omits it.
        for case, counts in [('part', {(1, 1, 0)}), ('assembly', {(1, 1, 0)}),
                             ('partial_assembly', {(5, 7, 2), (6, 7, 1)}), ('partial_part', {(1, 3, 2)})]:
            result = cases[case]
            if (tuple(result[k] for k in ('displayed_instances', 'occurrences', 'omissions')) not in counts
                    or result['mesh_buffers_fetched'] <= 0 or result['shutdown'] != 'passed'):
                raise ValueError('Viewer qualification scenario failed')
        for case, status, resources in [('drawing', 'experimental_partial', 3), ('partial_drawing', 'experimental_partial', 3), ('drawing_major23', 'experimental_partial', 27)]:
            result = cases[case]
            sheets = 4 if case == 'drawing_major23' else 1
            source_sha256 = ('e50760e2969eae8bb47565026fa52697d8698ec744b902bdc59fff508b1d8cdc' if case == 'drawing_major23'
                             else 'c3c67d06f5193688305376cc4e45565cfda250750806af6edeedba7c9559f88e')
            if (result['status'] != status or result['sheet_count'] != sheets or result['resources_fetched'] != resources
                    or result.get('svg_exports_checked') != sheets
                    or result['qualified'] is not False or result['shutdown'] != 'passed'
                    or result['source_sha256'] != source_sha256):
                raise ValueError('Drawing viewer qualification scenario failed')
        found.add(key)
    if found != set(expected):
        raise ValueError('Incomplete viewer qualification: expected all five wheels on Python 3.11/3.12 and rebuilt sdist')
    return len(found)


def pypi_conflicts(version, reports):
    try:
        with urllib.request.urlopen(f'https://pypi.org/pypi/inventor-kit/{version}/json', timeout=30) as response:
            files = json.load(response)['urls']
    except urllib.error.HTTPError as error:
        if error.code != 404:
            raise
        return
    expected = {Path(r['file']).name: r['sha256'] for r in reports}
    for file in files:
        if expected.get(file['filename']) != file['digests']['sha256']:
            raise ValueError('Existing PyPI artifact differs: ' + file['filename'])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--tag', default='')
    parser.add_argument('--dist', type=Path)
    parser.add_argument('--viewer-reports', type=Path, help='Require viewer qualification reports for the complete artifact set')
    parser.add_argument('--check-pypi', action='store_true')
    args = parser.parse_args()
    from check_dependencies import check_python_lock
    check_python_lock()
    version = check_tag(args.tag)
    reports = artifact_set(sorted(args.dist.iterdir())) if args.dist else None
    if args.viewer_reports:
        if reports is None:
            parser.error('--viewer-reports requires --dist')
        viewer_reports(sorted(args.viewer_reports.glob('*.json')), reports)
    if args.check_pypi:
        if reports is None:
            parser.error('--check-pypi requires --dist')
        pypi_conflicts(version, reports)
    print(json.dumps(dict(version=version, artifacts=reports)))


if __name__ == '__main__':
    main()
