# SPDX-License-Identifier: Apache-2.0
"""Record actual build inputs; this receipt does not attest runtime loading."""
from __future__ import annotations

import argparse
import glob
import hashlib
import json
import os
import re
import shlex
import shutil
import stat
import subprocess
import uuid
from pathlib import Path

MAX_BYTES = 16 * 1024 * 1024
MAX_INPUT_BYTES = 256 * 1024 * 1024
MAX_INPUTS = 8192
MAX_COMMANDS = 512


class ProvenanceError(ValueError):
    pass


def binding(value: str | Path) -> dict:
    selected = Path(value).absolute()
    resolved = selected.resolve(strict=True)
    with resolved.open("rb") as stream:
        before = os.fstat(stream.fileno())
        if not stat.S_ISREG(before.st_mode) or before.st_size > MAX_INPUT_BYTES:
            raise ProvenanceError("build input is not a bounded regular file")
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
        after = os.fstat(stream.fileno())
    def identity(item):
        return item.st_dev, item.st_ino, item.st_size, item.st_mtime_ns
    if identity(before) != identity(after) or selected.resolve(strict=True) != resolved:
        raise ProvenanceError("build input changed while hashing")
    return {"path": str(selected), "resolved_path": str(resolved),
            "sha256": digest, "size": after.st_size}


def same_inputs(values: list[dict]) -> None:
    for value in values:
        if binding(value["path"]) != value:
            raise ProvenanceError("build input changed after observation")


def path_component(value: str) -> str:
    """Accept one bounded POSIX name, never a path or traversal component."""
    match = re.fullmatch(r"[^/\x00]{1,255}", value)
    if match is None or value in (".", ".."):
        raise ProvenanceError("build path component is invalid")
    return match.group(0)


def canonical_absolute_path(path: Path) -> Path:
    if path.anchor != "/" or ".." in path.parts:
        raise ProvenanceError("build path must be canonical and absolute")
    for component in path.parts[1:]:
        path_component(component)
    return path


def open_directory_components(path: Path) -> int:
    """Walk from the root using only validated names and original directory FDs."""
    canonical_absolute_path(path)
    descriptor = os.open("/", os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
        for component in path.parts[1:]:
            child = os.open(path_component(component),
                            os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW,
                            dir_fd=descriptor)
            os.close(descriptor)
            descriptor = child
        return descriptor
    except BaseException:
        os.close(descriptor)
        raise


def private_directory(path: Path) -> int:
    """Return a descriptor for the original owned private output directory."""
    descriptor = open_directory_components(path)
    details = os.fstat(descriptor)
    if details.st_uid != os.geteuid() or stat.S_IMODE(details.st_mode) != 0o700:
        os.close(descriptor)
        raise ProvenanceError("receipt parent must be owned and private")
    return descriptor


def private_parent(path: Path) -> None:
    canonical_absolute_path(path)
    path_component(path.name)
    descriptor = private_directory(path.parent)
    os.close(descriptor)


def receipt_location(path: Path) -> tuple[int, str]:
    canonical_absolute_path(path)
    name = path_component(path.name)
    return private_directory(path.parent), name


def receipt_details(directory: int, name: str) -> os.stat_result:
    details = os.stat(name, dir_fd=directory, follow_symlinks=False)
    if not stat.S_ISREG(details.st_mode) or details.st_nlink != 1 or details.st_size > MAX_BYTES:
        raise ProvenanceError("receipt must be one bounded regular file")
    return details


def read_json(path: Path) -> dict:
    directory, name = receipt_location(path)
    try:
        details = receipt_details(directory, name)
        descriptor = os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=directory)
        with os.fdopen(descriptor, "rb") as stream:
            opened = os.fstat(stream.fileno())
            if (opened.st_dev, opened.st_ino) != (details.st_dev, details.st_ino):
                raise ProvenanceError("receipt changed during open")
            raw = stream.read(MAX_BYTES + 1)
    finally:
        os.close(directory)
    if len(raw) > MAX_BYTES:
        raise ProvenanceError("receipt exceeds its size bound")
    value = json.loads(raw.decode("utf-8"))
    if not isinstance(value, dict):
        raise ProvenanceError("receipt root must be an object")
    return value


def write_json(path: Path, value: dict) -> None:
    data = (json.dumps(value, sort_keys=True, indent=2) + "\n").encode()
    if len(data) > MAX_BYTES:
        raise ProvenanceError("receipt exceeds its size bound")
    directory, name = receipt_location(path)
    temporary = ".provenance-" + uuid.uuid4().hex
    created = False
    try:
        try:
            receipt_details(directory, name)
        except FileNotFoundError:
            pass
        descriptor = os.open(temporary, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW,
                             0o600, dir_fd=directory)
        created = True
        with os.fdopen(descriptor, "wb") as stream:
            stream.write(data)
        os.replace(temporary, name, src_dir_fd=directory, dst_dir_fd=directory)
        created = False
    finally:
        if created:
            os.unlink(temporary, dir_fd=directory)
        os.close(directory)


def remove_receipt(path: Path) -> None:
    directory, name = receipt_location(path)
    try:
        receipt_details(directory, name)
        os.unlink(name, dir_fd=directory)
    finally:
        os.close(directory)


def checkout(root: Path) -> dict:
    def git(*args: str) -> str:
        result = subprocess.run(["git", "-C", str(root), *args], check=True,
                                capture_output=True, timeout=30)
        if len(result.stdout) > MAX_BYTES:
            raise ProvenanceError("checkout metadata exceeds its size bound")
        return result.stdout.decode("utf-8", errors="strict").strip()
    revision = git("rev-parse", "HEAD")
    if re.fullmatch(r"[a-f0-9]{40}", revision) is None:
        raise ProvenanceError("checkout revision is invalid")
    return {"revision": revision, "worktree_dirty": bool(git("status", "--porcelain=v1"))}


def pending(path: Path) -> Path:
    return path.with_name(path.name + ".pending")


def begin(path: Path, root: Path, binary: Path, library: Path, target: str) -> None:
    private_parent(path)
    if root == path.parent or root in path.parents or root == binary or root in binary.parents:
        raise ProvenanceError("build artifacts must be external to source")
    # Invalidate a previous success before collecting new inputs or metadata.
    if path.exists() or path.is_symlink():
        read_json(path)
        remove_receipt(path)
    run_id = os.environ.get("NO_CRS_RUN_ID") or "build-" + uuid.uuid4().hex
    if re.fullmatch(r"[A-Za-z0-9_.-]{1,128}", run_id) is None:
        raise ProvenanceError("build run identity is invalid")
    state = {"schema_version": 1, "kind": "traefik-build-provenance",
             "target": target, "run_id": run_id, "connector_root": str(root),
             "checkout_start": checkout(root), "binary_path": str(binary),
             "library": binding(library), "commands": [],
             "producer": binding(root / "connectors/traefik/build/build-provenance.py"),
             "driver": binding(root / "connectors/traefik/build" /
                 ("build-engine-service.sh" if target == "traefik-native-engine" else "build-connector.sh")),
             "runtime_loaded_attested": False,
             "implicit_linker_inputs_attested": False}
    write_json(pending(path), state)


def dependency_argv(command: list[str], name: str) -> list[str]:
    if command.count("-c") != 1 or command.count("-o") != 1:
        raise ProvenanceError("compile argv must identify one source and output")
    output = command.index("-o")
    if output + 1 >= len(command):
        raise ProvenanceError("compile output is missing")
    flags = command[:output] + command[output + 2:]
    flags.remove("-c")
    return [*flags, "-M", "-MT", "input", "-MF", name]


def dependencies(command: list[str], parent: Path, *, cwd: Path | None = None) -> list[dict]:
    directory = private_directory(parent)
    name = ".dependencies-" + uuid.uuid4().hex
    descriptor = os.open(name, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW,
                         0o600, dir_fd=directory)
    os.close(descriptor)
    try:
        subprocess.run(dependency_argv(command, str(parent / name)), check=True, timeout=120, cwd=cwd)
        descriptor = os.open(name, os.O_RDONLY | os.O_NOFOLLOW, dir_fd=directory)
        with os.fdopen(descriptor, "rb") as stream:
            raw = stream.read(MAX_BYTES + 1)
        if len(raw) > MAX_BYTES or not raw.startswith(b"input:"):
            raise ProvenanceError("compiler dependency output is invalid")
        names = shlex.split(raw.decode().replace("\\\n", " ").split(":", 1)[1])
        if not names or len(names) > MAX_INPUTS:
            raise ProvenanceError("compiler dependency count is invalid")
        return [binding(Path(cwd or Path.cwd()) / value) for value in sorted(set(names))]
    finally:
        os.unlink(name, dir_fd=directory)
        os.close(directory)


def admitted_command(state: dict, role: str, supplied: list[str]) -> list[str]:
    """Reconstruct the next builder command before starting any executable."""
    root = Path(state["connector_root"])
    if root != source_checkout_root():
        raise ProvenanceError("pending build source differs from the executing producer checkout")
    binary = Path(state["binary_path"])
    private_parent(binary)
    if root == binary or root in binary.parents:
        raise ProvenanceError("pending binary must be external to source")
    commands, _library = expected_commands(root, binary, state["target"], Path.cwd())
    index = len(state["commands"])
    if index >= len(commands):
        raise ProvenanceError("build has no remaining command")
    expected = commands[index]
    if role != expected["role"] or supplied != expected["argv"]:
        raise ProvenanceError("build command differs from independently reconstructed builder")
    return expected["argv"]


def command_inputs(state: dict, role: str, command: list[str], parent: Path) -> list[dict]:
    if role == "compile":
        return dependencies(command, parent)
    compiled = [item["output"] for item in state["commands"] if item["role"] == "compile"]
    if not compiled:
        raise ProvenanceError("link requires prior compilations")
    return [state["library"], *compiled]


def owned_output_details(directory: int, name: str) -> os.stat_result:
    details = os.stat(name, dir_fd=directory, follow_symlinks=False)
    if (not stat.S_ISREG(details.st_mode) or details.st_nlink != 1
            or details.st_uid != os.geteuid() or details.st_size > MAX_INPUT_BYTES):
        raise ProvenanceError("command output must be an owned bounded single-link regular file")
    return details


def discard_previous_output(directory: int, name: str) -> None:
    try:
        owned_output_details(directory, name)
    except FileNotFoundError:
        return
    os.unlink(name, dir_fd=directory)


def completed_output(directory: int, output: Path) -> dict:
    anchored = os.fstat(directory)
    current = output.parent.lstat()
    if (anchored.st_dev, anchored.st_ino) != (current.st_dev, current.st_ino):
        raise ProvenanceError("command output directory changed during execution")
    try:
        details = owned_output_details(directory, output.name)
    except FileNotFoundError as error:
        raise ProvenanceError("successful command did not produce its declared output") from error
    artifact = binding(output)
    after = owned_output_details(directory, output.name)
    if (details.st_dev, details.st_ino, details.st_size, details.st_mtime_ns) != (
            after.st_dev, after.st_ino, after.st_size, after.st_mtime_ns):
        raise ProvenanceError("new command output changed while binding")
    return artifact


def run_build_command(command: list[str]) -> tuple[int, dict | None]:
    output = Path(command[command.index("-o") + 1])
    directory = private_directory(output.parent)
    try:
        # A zero exit code cannot adopt a binary/object left by an earlier build.
        discard_previous_output(directory, output.name)
        result = subprocess.run(command, check=False, timeout=300)
        if result.returncode:
            return result.returncode, None
        return 0, completed_output(directory, output)
    finally:
        os.close(directory)


def execute(path: Path, role: str, command: list[str]) -> int:
    state = read_json(pending(path))
    if not command or len(state["commands"]) >= MAX_COMMANDS:
        raise ProvenanceError("build command count is invalid")
    selected = admitted_command(state, role, command)
    executable = shutil.which(selected[0])
    if not executable:
        raise ProvenanceError("build executable is missing")
    tool = binding(executable)
    inputs = command_inputs(state, role, selected, path.parent)
    same_inputs(inputs)
    returncode, artifact = run_build_command(selected)
    if returncode:
        return returncode
    same_inputs([tool, *inputs])
    state["commands"].append({"role": role, "argv": selected, "tool": tool,
                              "inputs": inputs, "output": artifact, "exit_code": 0,
                              "cwd": str(Path.cwd().resolve())})
    write_json(pending(path), state)
    return 0


def target_contract(target: str) -> tuple[str, str, list[str]]:
    if target == "traefik-native-engine":
        return "TRAEFIK_ENGINE_SERVICE", "build-engine-service.sh", [
            "connectors/profile_registry.c", "connectors/traefik/src/traefik_engine_service.c"]
    if target == "traefik-mrc1-forwardauth":
        return "TRAEFIK_CONNECTOR", "build-connector.sh", [
            "connectors/profile_registry.c", "connectors/traefik/metadata.c",
            "connectors/traefik/src/traefik_modsecurity_mapper.c",
            "connectors/traefik/src/traefik_forwardauth_response_companion.c",
            "connectors/traefik/src/traefik_provenance.c",
            "connectors/traefik/src/traefik_forwardauth_service_main.c"]
    raise ProvenanceError("unknown independently selected build target")


def shell_words(value: str, cwd: Path) -> list[str]:
    # Match the existing builders' unquoted flag expansion, including pathname
    # expansion. Quotation characters embedded in a variable remain literal.
    stripped = value.strip(" \t\n")
    words = re.split(r"[ \t\n]+", stripped) if stripped else []
    result = []
    for word in words:
        matches = glob.glob(word, root_dir=cwd) if glob.has_magic(word) else []
        result.extend(sorted(matches) if matches else [word])
    return result


def selected_output_root(prefix: str, target: str) -> Path:
    output_text = os.environ.get(prefix + "_BUILD_DIR")
    if not output_text:
        build_root_text = os.environ.get("BUILD_ROOT")
        if not build_root_text:
            raise ProvenanceError("independent build requires an explicit external output root")
        suffix = "traefik-engine-service" if target == "traefik-native-engine" else "traefik-connector"
        output_text = str(Path(build_root_text) / suffix)
    return canonical_absolute_path(Path(output_text))


def expected_commands(root: Path, binary: Path, target: str, cwd: Path) -> tuple[list[dict], dict]:
    prefix, _driver, tails = target_contract(target)
    include = Path(os.environ["MODSECURITY_INCLUDE_DIR"])
    library_root = Path(os.environ["MODSECURITY_LIB_DIR"])
    if not include.is_absolute() or not library_root.is_absolute():
        raise ProvenanceError("independent build inputs require absolute library paths")
    candidates = [library_root / name for name in
                  ("libmodsecurity.so", "libmodsecurity.dylib", "libmodsecurity.a")]
    library = next((path for path in candidates if path.is_file()), None)
    if library is None:
        raise ProvenanceError("independently selected library is unavailable")
    cc, cxx = os.environ.get("CC") or "cc", os.environ.get("CXX") or "c++"
    output = selected_output_root(prefix, target)
    objects = output / "objects"
    sources = [*sorted((root / "common/src").glob("*.c")),
               *sorted((root / "common/runtime").glob("*.c")), *(root / tail for tail in tails)]
    if not sources or any(not path.is_file() for path in sources):
        raise ProvenanceError("trusted build source closure is incomplete")
    flags = ["-std=c17", "-Wall", "-Wextra", "-Werror", "-pthread",
             *shell_words(os.environ.get(prefix + "_CFLAGS", ""), cwd)]
    for path in (root, root / "common/include", root / "common/runtime",
                 root / "connectors/traefik", root / "connectors/traefik/src", include):
        flags += ["-I", str(path)]
    commands, compiled = [], []
    for source in sources:
        relative = str(source.relative_to(root))
        artifact = objects / relative.replace("/", "_").replace(".", "_")
        artifact = artifact.with_name(artifact.name + ".o")
        commands.append({"role": "compile", "argv": [cc, *flags, "-c", str(source), "-o", str(artifact)]})
        compiled.append(str(artifact))
    commands.append({"role": "link", "argv": [cxx, *compiled, "-L", str(library_root),
        "-Wl,-rpath," + str(library_root), "-lmodsecurity", "-pthread",
        *shell_words(os.environ.get(prefix + "_LDFLAGS", ""), cwd), "-o", str(binary)]})
    return commands, binding(library)


def checked_command(record: dict, expected: dict, inputs: list[dict]) -> None:
    if (record.get("role") != expected["role"] or record.get("argv") != expected["argv"] or
            type(record.get("exit_code")) is not int or record["exit_code"] != 0):
        raise ProvenanceError("recorded build command differs from trusted builder")
    selected_tool = shutil.which(expected["argv"][0])
    if not selected_tool or record.get("tool") != binding(selected_tool):
        raise ProvenanceError("recorded tool differs from independently selected compiler")
    if not inputs or record.get("inputs") != inputs:
        raise ProvenanceError("recorded build inputs differ from recomputed closure")
    output = expected["argv"][expected["argv"].index("-o") + 1]
    if record.get("output") != binding(output):
        raise ProvenanceError("recorded command output differs from trusted graph")


def verify_identity(value: dict, root: Path, binary: Path, target: str, run_id: str) -> list[dict]:
    if value.get("schema_version") != 1 or value.get("kind") != "traefik-build-provenance":
        raise ProvenanceError("unknown build receipt")
    if (value.get("connector_root") != str(root) or value.get("binary_path") != str(binary) or
            value.get("target") != target or value.get("run_id") != run_id):
        raise ProvenanceError("build source, binary, target or run identity differs")
    _prefix, driver, _tails = target_contract(target)
    expected_producer = root / "connectors/traefik/build/build-provenance.py"
    expected_driver = root / "connectors/traefik/build" / driver
    if value.get("producer") != binding(expected_producer) or value.get("driver") != binding(expected_driver):
        raise ProvenanceError("build producer differs from trusted source checkout")
    records = value.get("commands")
    if not isinstance(records, list) or not 2 <= len(records) <= MAX_COMMANDS:
        raise ProvenanceError("build command graph is incomplete")
    return records


def verify_graph(value: dict, records: list[dict], root: Path, binary: Path, target: str) -> None:
    cwd = Path(records[0].get("cwd", ""))
    if cwd not in (root, root / "connectors/traefik") or any(item.get("cwd") != str(cwd) for item in records):
        raise ProvenanceError("build working directory is not a trusted driver context")
    commands, library = expected_commands(root, binary, target, cwd)
    if len(records) != len(commands) or value.get("library") != library:
        raise ProvenanceError("build command graph or library differs from trusted builder")
    compiled = []
    for record, expected in zip(records, commands, strict=True):
        # Never execute receipt-declared argv; dependency commands are rebuilt.
        if record.get("argv") != expected["argv"] or record.get("role") != expected["role"]:
            raise ProvenanceError("build argv graph differs from trusted builder")
        inputs = (dependencies(expected["argv"], binary.parent, cwd=cwd)
                  if expected["role"] == "compile" else [library, *compiled])
        checked_command(record, expected, inputs)
        compiled.append(record["output"])


def verify(value: dict, root: Path, binary: Path, *, require_clean: bool,
           target: str, run_id: str) -> None:
    records = verify_identity(value, root, binary, target, run_id)
    verify_graph(value, records, root, binary, target)
    if value.get("binary") != binding(binary) or records[-1]["output"] != value["binary"]:
        raise ProvenanceError("final link output differs from binary receipt")
    if value.get("runtime_loaded_attested") is not False or value.get("implicit_linker_inputs_attested") is not False:
        raise ProvenanceError("build receipt cannot attest runtime or implicit linker inputs")
    current = checkout(root)
    if value["checkout_start"] != current or value["checkout_end"] != current:
        raise ProvenanceError("build checkout changed")
    if require_clean and current["worktree_dirty"]:
        raise ProvenanceError("build requires a clean checkout")


def finish(path: Path, root: Path, binary: Path, target: str) -> None:
    value = read_json(pending(path))
    value["checkout_end"] = checkout(root)
    value["binary"] = binding(binary)
    verify(value, root, binary, require_clean=False, target=target,
           run_id=os.environ.get("NO_CRS_RUN_ID") or value["run_id"])
    write_json(path, value)
    remove_receipt(pending(path))


def source_checkout_root() -> Path:
    return Path(__file__).resolve(strict=True).parents[3]


def selected_build_paths(args: argparse.Namespace) -> tuple[Path, Path]:
    if not args.root or not args.binary or not args.target:
        raise ProvenanceError("action requires independent build identities")
    root = args.root.resolve(strict=True)
    if root != source_checkout_root():
        raise ProvenanceError("selected source differs from the executing producer checkout")
    binary = args.binary.absolute()
    private_parent(binary)
    if root == binary or root in binary.parents:
        raise ProvenanceError("build binary must be external to source")
    if args.receipt != binary.with_name(binary.name + ".build-provenance.json"):
        raise ProvenanceError("receipt differs from the independently selected binary")
    return root, binary


def run_action(args: argparse.Namespace, remainder: list[str]) -> int:
    if args.action == "command":
        if not args.role:
            raise ProvenanceError("command requires its build role")
        command = remainder[1:] if remainder[:1] == ["--"] else remainder
        return execute(args.receipt, args.role, command)
    root, binary = selected_build_paths(args)
    if args.action == "begin":
        if not args.library:
            raise ProvenanceError("begin requires its independently selected library")
        begin(args.receipt, root, binary, args.library, args.target)
    elif args.action == "finish":
        finish(args.receipt, root, binary, args.target)
    else:
        if not args.expected_run_id:
            raise ProvenanceError("verify requires an expected run identity")
        verify(read_json(args.receipt), root, binary, require_clean=True,
               target=args.target, run_id=args.expected_run_id)
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("begin", "command", "finish", "verify"))
    parser.add_argument("--receipt", required=True, type=Path)
    parser.add_argument("--root", type=Path)
    parser.add_argument("--binary", type=Path)
    parser.add_argument("--library", type=Path)
    parser.add_argument("--target", choices=("traefik-native-engine", "traefik-mrc1-forwardauth"))
    parser.add_argument("--role", choices=("compile", "link"))
    parser.add_argument("--expected-run-id")
    args, remainder = parser.parse_known_args()
    if args.action != "command" and remainder:
        parser.error("unexpected build arguments")
    try:
        return run_action(args, remainder)
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError):
        print("build_provenance=failed", file=__import__("sys").stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
