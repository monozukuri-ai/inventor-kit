"""Move the shared ACIS dependency to a published patch release, everywhere at once.

Run `python scripts/bump_acis.py X.Y.Z` once acis-core and acis-py-bridge X.Y.Z
are on crates.io and cq-acis X.Y.Z is on PyPI. The exact Rust pins, the Python
floor, the documents and scripts that name them, the three lock files and the
Rust license notices change together. A failure puts every file back, so the
command can simply be run again (the registries may need a few minutes to list
a new release). Requires Python 3.11+, Cargo and uv. No commit, tag, push or
publication.

Only a patch move inside the current minor line is automated: the upper bound
of the Python requirement and the model API stay as they are.
"""
import argparse
from pathlib import Path
import re
import subprocess
import sys
import tomllib

from versioning import ROOT, validate_version

# Files that name the dependency version in prose or configuration.
TEXT_FILES = (
    'Cargo.toml', 'pyproject.toml', 'scripts/check_dependencies.py',
    'README.md', 'README.ja.md',
    'docs/development.md', 'docs/development.ja.md',
    'docs/part-writer.md', 'docs/part-writer.ja.md',
    'docs/releasing.md', 'docs/releasing.ja.md',
    'docs/tolerant-trims.md', 'docs/tolerant-trims.ja.md',
    'docs/validation.md', 'docs/validation.ja.md',
    'scripts/README.md', 'scripts/README.ja.md',
    'scripts/validate_tolerant_trims.py',
)
# Files rewritten by the lock and notice tools.
GENERATED_FILES = (
    'Cargo.lock', 'fuzz/Cargo.lock', 'uv.lock',
    'licenses/rust-dependencies.txt', 'licenses/rust-dependencies.json',
    'crates/inventor-core/LICENSE', 'crates/inventor-py/LICENSE', 'viewer/LICENSE.txt',
)
# Past releases keep the versions they shipped with; fixtures carry file names.
HISTORICAL = re.compile(r'docs/release-notes-.*\.md|fixtures/.*')
CRATES = ('acis-core', 'acis-py-bridge')


def token(version):
    """The version as a whole token: not a part of 10.4.2 or 0.4.20."""
    return re.compile(r'(?<![\d.])' + re.escape(version) + r'(?![\d.])')


def current_versions(root=ROOT):
    """The exact Rust pin and the Python floor, which this script keeps equal."""
    shared = tomllib.loads((root/'Cargo.toml').read_text(encoding='utf-8'))['workspace']['dependencies']
    pins = {shared[name] for name in CRATES}
    if len(pins) != 1 or not next(iter(pins)).startswith('='):
        raise ValueError('acis-core and acis-py-bridge must share one exact workspace pin')
    pin = validate_version(next(iter(pins))[1:])
    floor = re.search(r"^CQ_ACIS_VERSION = '([^']+)'$",
                      (root/'scripts/check_dependencies.py').read_text(encoding='utf-8'), re.M)
    if floor is None or floor[1] != pin:
        raise ValueError('The cq-acis floor differs from the Rust pin; move them by hand')
    return pin


def replace_versions(root, old, new):
    """Rewrite every listed file; each must name the old version at least once."""
    pattern = token(old)
    for name in TEXT_FILES:
        path = root/name
        text, count = pattern.subn(new, path.read_text(encoding='utf-8'))
        if not count:
            raise ValueError(f'{name} does not name ACIS {old}; update TEXT_FILES in bump_acis.py')
        path.write_text(text, encoding='utf-8')


def stray_mentions(root, old):
    """Tracked sources and documents that still name the old version.

    Lock files and generated notices are left out: another package may carry
    the same number, and the tools above have just rewritten them.
    """
    pattern = r'(^|[^0-9.])' + re.escape(old) + r'($|[^0-9.])'
    listed = subprocess.run(['git', 'grep', '-l', '-I', '-E', pattern], cwd=root,
                            capture_output=True, text=True)
    if listed.returncode not in (0, 1):
        raise ValueError('git grep failed: ' + listed.stderr.strip())
    return sorted(name for name in listed.stdout.splitlines()
                  if name not in GENERATED_FILES and not HISTORICAL.fullmatch(name)
                  and not name.endswith(('.lock', 'package-lock.json'))
                  and not name.startswith('python/inventor_kit/viewer/static/'))


def commands(new, offline=False):
    flag = ['--offline'] if offline else []
    # A release published minutes ago is missing from uv's cached index.
    refresh = [] if offline else ['--refresh-package', 'cq-acis']
    packages = [argument for name in CRATES for argument in ('-p', name)]
    return [
        ['cargo', 'update', *packages, *flag],
        # The fuzz workspace links the core only.
        ['cargo', 'update', '-p', 'acis-core', '--manifest-path', 'fuzz/Cargo.toml', *flag],
        ['uv', 'lock', *refresh, '--upgrade-package', 'cq-acis', '--python', sys.executable, *flag],
        ['cargo', 'fetch', '--locked', *flag],
        [sys.executable, 'scripts/sync_license_notices.py', '--refresh-rust'],
        [sys.executable, 'scripts/check_license.py'],
        [sys.executable, 'scripts/check_dependencies.py', *flag],
    ]


def bump_acis(root, new, *, offline=False, run=subprocess.run):
    new = validate_version(new)
    old = current_versions(root)
    if new.split('.')[:2] != old.split('.')[:2]:
        raise ValueError(f'Only a patch move inside {old.rsplit(".", 1)[0]}.x is automated')
    originals = {name: (root/name).read_bytes() for name in TEXT_FILES + GENERATED_FILES}
    try:
        if new != old:
            replace_versions(root, old, new)
        for command in commands(new, offline):
            run(command, cwd=root, check=True)
        if new != old:
            left = stray_mentions(root, old)
            if left:
                raise ValueError(f'ACIS {old} is still named in: ' + ', '.join(left))
    except BaseException:
        # Preserve the exact starting bytes, including unrelated edits and CRLF.
        for name, data in originals.items():
            (root/name).write_bytes(data)
        raise
    return old, new


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('version', help='published stable X.Y.Z of acis-core, acis-py-bridge and cq-acis')
    parser.add_argument('--offline', action='store_true', help='resolve from cached registry data only')
    args = parser.parse_args()
    try:
        old, new = bump_acis(ROOT, args.version, offline=args.offline)
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        parser.exit(1, f'ACIS dependency update failed; every file was put back: {error}\n')
    print(f'ACIS dependency {old} -> {new}: pins, floor, documents, locks and notices agree')


if __name__ == '__main__':
    main()
