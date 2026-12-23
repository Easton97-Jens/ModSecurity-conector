#!/usr/bin/env python3
"""Build the real Rust plugin against a reviewed external patched lighttpd SDK.

The selected SDK is built by the existing build_patched_core.sh, without an
owned C plugin. This producer verifies its release/patch/source/configuration
and exact artifacts. A build review does not qualify HTTP or a complete profile.
"""
from __future__ import annotations

import argparse
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tarfile


# These are the bootstrap outputs produced by the selected SDK's checked-in
# autogen/Make contract. They are separate, explicitly hashed SDK inputs, not
# claimed to be release-archive members or independently reproduced outputs.
BOOTSTRAP_FILES = frozenset({
    'Makefile.in', 'aclocal.m4', 'ar-lib', 'autom4te.cache/output.0',
    'autom4te.cache/output.1', 'autom4te.cache/output.2', 'autom4te.cache/output.3',
    'autom4te.cache/requests', 'autom4te.cache/traces.0', 'autom4te.cache/traces.1',
    'autom4te.cache/traces.2', 'autom4te.cache/traces.3', 'compile', 'config.guess',
    'config.h.in', 'config.sub', 'configure', 'depcomp', 'doc/Makefile.in',
    'doc/config/Makefile.in', 'doc/config/conf.d/Makefile.in',
    'doc/config/vhosts.d/Makefile.in', 'doc/outdated/Makefile.in',
    'doc/scripts/Makefile.in', 'doc/systemd/Makefile.in', 'install-sh', 'ltmain.sh',
    'm4/libtool.m4', 'm4/ltoptions.m4', 'm4/ltsugar.m4', 'm4/ltversion.m4',
    'm4/lt~obsolete.m4', 'missing', 'src/Makefile.in', 'src/configparser.c',
    'src/configparser.h', 'tests/Makefile.in', 'tests/docroot/Makefile.in',
})


def digest(path: Path) -> str:
    value = hashlib.sha256()
    with path.open('rb') as source:
        while chunk := source.read(1024 * 1024):
            value.update(chunk)
    return value.hexdigest()


def command(arguments, root, environment=None):
    return subprocess.check_output(['rtk', 'bypass', *map(str, arguments)],
        cwd=root, env=environment, text=True)


def pairs(path: Path) -> dict[str, str]:
    if path.is_symlink() or path.stat().st_size > 64 * 1024:
        raise ValueError('selected metadata is not a bounded regular file')
    result = {}
    for line in path.read_text().splitlines():
        if not line or line.startswith('#'):
            continue
        key, separator, value = line.partition('=')
        if not separator or not re.fullmatch(r'[A-Za-z0-9_]+', key) or key in result \
                or not value or any(ord(char) < 32 for char in value):
            raise ValueError('selected metadata has an invalid or repeated entry')
        result[key] = value
    return result


def rust_sources(root: Path) -> str:
    names = subprocess.check_output(['rtk', 'bypass', 'git', 'ls-files',
        '--cached', '--others', '--exclude-standard', '-z', '--', '*.rs',
        'Cargo.toml', 'Cargo.lock', 'rust-toolchain*', '.cargo/*'], cwd=root)
    value = hashlib.sha256()
    for raw in sorted(set(names.split(b'\0')) - {b''}):
        relative = Path(os.fsdecode(raw))
        if relative.is_absolute() or '..' in relative.parts:
            raise ValueError('Rust source path escapes the checkout')
        path = root/relative
        if path.is_symlink() or not path.is_file():
            raise ValueError('Rust source is not a regular file')
        value.update(raw + b'\0' + digest(path).encode() + b'\0')
    return value.hexdigest()


def tree_digest(root: Path) -> str:
    value = hashlib.sha256()
    for path in sorted(root.rglob('*')):
        if path.is_symlink():
            raise ValueError('selected SDK source contains a symlink')
        if path.is_file():
            value.update(os.fsencode(path.relative_to(root)) + b'\0' + digest(path).encode() + b'\0')
        elif not path.is_dir():
            raise ValueError('selected SDK source contains a special file')
    return value.hexdigest()


def artifact(path: Path):
    if path.is_symlink() or not path.is_file() or path.stat().st_mode & 0o022:
        raise ValueError('selected artifact is not a protected regular file')
    return {'path': str(path), 'sha256': digest(path)}


def verify_source(source: Path, archive: Path, patch: Path, contract: dict, output: Path):
    if archive.stat().st_size > 16 * 1024 * 1024 or digest(archive) != contract['LIGHTTPD_SHA256']:
        raise ValueError('lighttpd archive differs from the selected version contract')
    expected_root = output/'source-verification'
    expected_root.mkdir(mode=0o700)
    prefix = 'lighttpd-' + contract['LIGHTTPD_VERSION']
    total = 0
    with tarfile.open(archive, 'r:xz') as packed:
        members = packed.getmembers()
        if len(members) > 5000:
            raise ValueError('lighttpd archive exceeds the member bound')
        seen = set()
        for member in members:
            path = Path(member.name)
            if path.is_absolute() or '..' in path.parts or not path.parts or path.parts[0] != prefix \
                    or path in seen or not (member.isdir() or member.isfile()):
                raise ValueError('lighttpd archive member is invalid or repeated')
            seen.add(path)
            total += member.size
            if member.size > 16 * 1024 * 1024 or total > 128 * 1024 * 1024:
                raise ValueError('lighttpd archive exceeds extraction bounds')
        packed.extractall(expected_root, members=members, filter='data')
    # Reproduce the repository's existing approved SDK patch application,
    # including its exact output/backup files. Fixed release and patch hashes
    # plus a complete result-tree comparison remain mandatory. A second patch
    # mode must not guess different semantics from the SDK producer.
    root = Path(__file__).resolve().parents[3]
    expected = output/'patched-source-verification'
    environment = dict(os.environ, LIGHTTPD_SOURCE_DIR=str(expected_root/prefix),
        LIGHTTPD_PATCHED_SOURCE_DIR=str(expected), BUILD_ROOT=str(output))
    command(['sh', root/'connectors/lighttpd/build/apply_core_patch.sh', '--apply'], root, environment)
    expected_files = {p.relative_to(expected) for p in expected.rglob('*') if p.is_file()}
    actual_files = {p.relative_to(source) for p in source.rglob('*') if p.is_file()}
    if not expected_files <= actual_files:
        raise ValueError('selected SDK is missing a release/patch source')
    for relative in expected_files:
        if digest(expected/relative) != digest(source/relative):
            raise ValueError('selected SDK release/patch source bytes differ')
    generated = actual_files - expected_files
    if generated != {Path(name) for name in BOOTSTRAP_FILES}:
        raise ValueError('selected SDK contains unknown or missing bootstrap outputs')
    generated_artifacts = {str(relative): artifact(source/relative) for relative in sorted(generated)}
    return tree_digest(source), generated_artifacts


def build(args):
    root = Path(__file__).resolve().parents[3]
    for key in ['CC', 'LD', 'CFLAGS', 'CPPFLAGS', 'RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS', 'CARGO_BUILD_TARGET']:
        if os.environ.get(key):
            raise ValueError(f'custom {key} is outside the selected native ABI contract')
    contract_path = root/'connectors/lighttpd/lighttpd-version.contract'
    contract = pairs(contract_path)
    patch_name = contract['LIGHTTPD_PATCH_FILENAME']
    if Path(patch_name).name != patch_name or patch_name in ['.', '..']:
        raise ValueError('selected patch filename is invalid')
    patch = root/'connectors/lighttpd/patches'/patch_name
    manifest_path = args.sdk_build_info.resolve(strict=True)
    if not re.fullmatch(r'[0-9a-f]{64}', args.sdk_build_info_sha256) \
            or digest(manifest_path) != args.sdk_build_info_sha256:
        raise ValueError('SDK build-info checksum differs from explicit selection')
    metadata = pairs(manifest_path)
    required = {'lighttpd_version': contract['LIGHTTPD_VERSION'], 'patch_sha256': digest(patch),
        'plugin_hook_abi': '2', 'response_hook_contract': 'http1_entity_body_before_transfer_encoding',
        'strict_post_commit_action': 'abort_connection',
        'response_content_encoding_scope': 'identity_only_until_evidenced'}
    if any(metadata.get(key) != value for key, value in required.items()):
        raise ValueError('SDK identity/capability metadata differs from the selected contract')
    sdk_root = manifest_path.parent
    source = Path(metadata['patched_source_dir']).resolve(strict=True)
    configuration_root = Path(metadata['core_build_dir']).resolve(strict=True)
    stage = Path(metadata['stage_root']).resolve(strict=True)
    host = Path(metadata['binary']).resolve(strict=True)
    if not all(path.is_relative_to(sdk_root) for path in [source, configuration_root, stage, host]) \
            or host != stage/'bin/lighttpd':
        raise ValueError('selected SDK paths escape its reviewed root')
    host_artifact = artifact(host)
    if host_artifact['sha256'] != metadata['binary_sha256']:
        raise ValueError('selected host differs from its build-info')
    configuration = artifact(configuration_root/'config.h')
    native_sdk = artifact((Path(os.environ['MODSECURITY_LIB_DIR'])/'libmodsecurity.so').resolve(strict=True))
    build_inputs = {name: artifact(path) for name, path in {
        'builder': Path(__file__).resolve(), 'version_contract': contract_path,
        'patch': patch, 'patch_application': root/'connectors/lighttpd/build/apply_core_patch.sh',
        'version_reader': root/'connectors/lighttpd/build/read_version.sh',
        'archive': args.archive.resolve(strict=True),
    }.items()}
    output = args.build_root
    allowed = Path(os.environ['BUILD_ROOT']).resolve(strict=True)
    if not output.is_absolute() or output.is_symlink():
        raise ValueError('select an absolute task-owned build root')
    output = output.resolve()
    if output == allowed or not output.is_relative_to(allowed) or output.is_relative_to(root) \
            or output.is_relative_to(sdk_root) or output.exists():
        raise ValueError('select a fresh external build directory below BUILD_ROOT')
    output.mkdir(mode=0o700)
    sdk_source, generated = verify_source(source, args.archive.resolve(strict=True), patch, contract, output)
    exports = command(['nm', '-D', '--defined-only', host], root)
    names = {line.split()[-1] for line in exports.splitlines() if line.split()}
    if not {'plugins_call_handle_request_body', 'plugins_call_handle_response_body',
            'plugins_call_handle_response_abort', 'http_chunk_msconnector_abort_response'} <= names:
        raise ValueError('selected host lacks the reviewed ABI-2 hooks')
    host_version = command([host, '-v'], root).strip()
    if not host_version.startswith('lighttpd/' + contract['LIGHTTPD_VERSION']):
        raise ValueError('selected actual host reports another version')
    source_binding = rust_sources(root)
    lock_binding = digest(root/'Cargo.lock')
    target = args.cargo_target or output/'rust-target'
    if not target.is_absolute() or target.is_symlink():
        raise ValueError('select an absolute task-owned Cargo target directory')
    target = target.resolve()
    if not target.is_relative_to(allowed) or target.is_relative_to(root) or target.is_relative_to(sdk_root):
        raise ValueError('Cargo target escapes the task-owned external build root')
    target.mkdir(mode=0o700,parents=True,exist_ok=True)
    if target.stat().st_uid != os.geteuid() or target.stat().st_mode & 0o022:
        raise ValueError('Cargo target is not protected for its current owner')
    environment = dict(os.environ, LIGHTTPD_NATIVE_SOURCE_DIR=str(source),
        LIGHTTPD_NATIVE_BUILD_DIR=str(configuration_root), CARGO_TARGET_DIR=str(target),
        CARGO_BUILD_JOBS=str(args.jobs))
    compiler = command(['rustc', '--version', '--verbose'], root, environment).strip()
    # Hold the task cache lease through copying the finished artifact. Reviews
    # always retain their own immutable module, even when Cargo reuses a cache.
    lock_path = target/'.lighttpd-native-build.lock'
    if lock_path.is_symlink():
        raise ValueError('Cargo cache lease is a symlink')
    with lock_path.open('a+b') as lease:
        fcntl.flock(lease,fcntl.LOCK_EX)
        with (output/'rust-build.log').open('w') as log:
            result = subprocess.run(['rtk', 'bypass', 'cargo', 'build', '--locked',
                '-p', 'modsecurity-connector-lighttpd', '--lib', '--no-default-features',
                '--features', 'native-patched'], cwd=root, env=environment,
                stdout=log, stderr=subprocess.STDOUT, check=False)
        if result.returncode:
            raise ValueError('Rust module build failed; inspect the task-local build log')
        library = output/'compiled-module.so'
        shutil.copy2(target/'debug/libmodsecurity_connector_lighttpd.so',library)
    symbols = command(['nm', '-D', '--defined-only', library], root)
    names = {line.split()[-1] for line in symbols.splitlines() if line.split()}
    if 'mod_msconnector_plugin_init' not in names or 'lighttpd_modsecurity_plugin' in names:
        raise ValueError('actual native loader entry is missing or a placeholder was retained')
    modules = output/'modules'
    modules.mkdir(mode=0o700)
    module_artifacts = {}
    for path in sorted((stage/'lib').glob('mod_*.so')):
        if path.name == 'mod_msconnector.so':
            raise ValueError('an owned C plugin must not be copied from the external SDK')
        artifact(path)
        destination = modules/path.name
        shutil.copy2(path, destination)
        module_artifacts[path.name] = artifact(destination)
    if 'mod_proxy.so' not in module_artifacts:
        raise ValueError('selected external SDK lacks its native proxy module')
    shutil.copy2(library, modules/'mod_msconnector.so')
    if rust_sources(root) != source_binding or digest(root/'Cargo.lock') != lock_binding \
            or tree_digest(source) != sdk_source or artifact(host) != host_artifact \
            or artifact(configuration_root/'config.h') != configuration \
            or artifact(Path(native_sdk['path'])) != native_sdk \
            or digest(manifest_path) != args.sdk_build_info_sha256 \
            or any(artifact(Path(item['path'])) != item for item in build_inputs.values()):
        raise ValueError('selected source, SDK or configuration changed during build')
    receipt = {'schema_version': 1, 'profile': 'lighttpd-patched', 'version': contract['LIGHTTPD_VERSION'],
        'plugin_hook_abi': 2, 'native_engine_feature': True,
        'source_url': contract['LIGHTTPD_DOWNLOAD_URL'], 'archive_sha256': contract['LIGHTTPD_SHA256'],
        'version_contract_sha256': digest(contract_path), 'patch_sha256': digest(patch),
        'patch_application_sha256': digest(root/'connectors/lighttpd/build/apply_core_patch.sh'),
        'sdk_build_info': artifact(manifest_path), 'sdk_source': str(source),
        'sdk_source_sha256': sdk_source, 'sdk_configuration': configuration,
        'release_patch_source_verified': True, 'sdk_generated_sources': generated,
        'sdk_generated_sources_reproduced': False, 'build_inputs': build_inputs,
        'rust_source_sha256': source_binding, 'cargo_lock_sha256': lock_binding,
        'builder_sha256': digest(Path(__file__)), 'rust_compiler': compiler, 'native_sdk': native_sdk,
        'cargo_target_directory': str(target),
        'host_version': host_version, 'modules_directory': str(modules),
        'external_modules': module_artifacts, 'project_c_module_copied': False,
        'external_host_patch_applied': True, 'http_executed': False,
        'artifacts': {'lighttpd': host_artifact, 'rust_module': artifact(modules/'mod_msconnector.so')}}
    review = output/'build-review.json'
    review.write_text(json.dumps(receipt, indent=2)+'\n')
    review.chmod(0o600)
    print(json.dumps({'build_review': str(review), 'sha256': digest(review),
        'version': receipt['version'], 'http_executed': False}))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--sdk-build-info', type=Path, required=True)
    parser.add_argument('--sdk-build-info-sha256', required=True)
    parser.add_argument('--archive', type=Path, required=True)
    parser.add_argument('--build-root', type=Path, required=True)
    parser.add_argument('--cargo-target', type=Path,
        help='optional protected task cache; the reviewed module is copied under build-root')
    parser.add_argument('--jobs', type=int, default=os.cpu_count())
    args = parser.parse_args()
    if not 1 <= args.jobs <= (os.cpu_count() or 1):
        parser.error('jobs must fit available logical CPUs')
    try:
        build(args)
    except (ValueError, KeyError, OSError, subprocess.SubprocessError, tarfile.TarError) as error:
        parser.exit(1, f'native lighttpd build failed: {error}\n')


if __name__ == '__main__':
    main()
