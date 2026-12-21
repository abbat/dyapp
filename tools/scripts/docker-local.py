"""Serialize local Docker work; share one build budget of at most 4 CPUs."""

from collections.abc import Callable, Iterator, Mapping, Sequence
from contextlib import contextmanager
import fcntl
from functools import partial
from hashlib import sha256
import json
import os
import re
import shutil
import signal
from pathlib import Path
import subprocess
import sys
from tempfile import mkdtemp
import traceback
from threading import Thread
from typing import NotRequired, TypedDict
import uuid

from capture import Capture
from check_dispatch import CheckPolicy, load_runner
from docker_build_cache import cache_recovery_command, read_build_log


class ComposeBuild(TypedDict):
    context: str
    dockerfile: NotRequired[str]
    target: NotRequired[str]
    args: NotRequired[dict[str, str | int | float | bool | None]]


class ComposeService(TypedDict):
    image: str
    build: NotRequired[ComposeBuild]


def stage_result(
    status: int,
    label: str,
    verbose: bool,
    captured: Capture | None,
    message: str,
    log_file: str | os.PathLike[str] | None,
    quiet_failure: bool = False,
) -> int:
    if status and quiet_failure and captured is not None:
        return 128 - status if status < 0 else status
    if not status:
        print(f"OK {label}", flush=True)
        return 0
    if verbose:
        print(f"ERROR {label} (exit {status})", file=sys.stderr, flush=True)
        return 128 - status if status < 0 else status
    text = (
        captured.getvalue().decode(errors="replace")
        if captured is not None
        else message
    )
    return report_failure(
        label, status, text, log_file if captured is not None else None
    )


def close_capture(
    output: int | None, drain: Thread | None, captured: Capture | None
) -> None:
    if output is not None:
        os.close(output)
        # A helper that outlives the stage can keep the pipe open.
        assert drain is not None
        drain.join(timeout=10)
    if captured is not None:
        captured.close()


def startup_error(
    captured: Capture | None, verbose: bool, message: str
) -> None:
    if captured is None and verbose:
        print(message, file=sys.stderr, end="")
    elif captured is not None:
        captured.write(message.encode())


def stop_container(
    command: Sequence[str],
    environment: Mapping[str, str],
    output: int | None,
    error_stream: int | None,
    after_stop: Callable[[], None] | None,
) -> int:
    result = subprocess.run(
        command,
        env=environment,
        stdout=output,
        stderr=error_stream,
        check=False,
    )
    if result.returncode == 0 and after_stop is not None:
        after_stop()
    return result.returncode


def run_logged(
    command: Sequence[str],
    environment: Mapping[str, str],
    label: str,
    cleanup: Sequence[str] | None = None,
    log_file: str | os.PathLike[str] | None = None,
    quiet_failure: bool = False,
    after_stop: Callable[[], None] | None = None,
) -> int:
    """Capture quiet stages with retained logs and concise diagnostics."""
    verbose = environment.get("DYAPP_VERBOSE") == "1"
    captured: Capture | None = None
    output: int | None = None
    drain: Thread | None = None
    error_stream: int | None = None
    status = 0
    message = ""
    try:
        if not verbose:
            if log_file is None:
                directory = Path(
                    environment.get(
                        "DYAPP_CHECK_LOG_DIR", "build/check-output"
                    )
                )
                directory.mkdir(parents=True, exist_ok=True)
                log_file = directory / f"docker-{uuid.uuid4().hex}.log"
            captured = Capture(log_file=log_file)
            output, drain = captured.pipe()
            error_stream = subprocess.STDOUT
        try:
            status = subprocess.run(
                command,
                env=environment,
                stdout=output,
                stderr=error_stream,
                check=False,
            ).returncode
        except KeyboardInterrupt:
            status = 130
        if cleanup is not None:
            stop_status = stop_container(
                cleanup, environment, output, error_stream, after_stop
            )
            status = status or stop_status
    except KeyboardInterrupt:
        status = status or 130
    except OSError as error:
        message = f"{type(error).__name__}: {error}\n"
        startup_error(captured, verbose, message)
        status = status or 1
    finally:
        close_capture(output, drain, captured)
    return stage_result(
        status, label, verbose, captured, message, log_file, quiet_failure
    )


def report_failure(
    label: str,
    status: int,
    text: str,
    log_file: str | os.PathLike[str] | None = None,
) -> int:
    runner = load_runner()
    policy: CheckPolicy = json.loads(
        (Path(__file__).with_name("check-output.json")).read_text()
    )["docker"]
    selected = runner.diagnostics(text, policy)
    if not selected:
        selected = runner.diagnostics(text, {"format": "python"})
    return runner.failure(label, policy["fix"], status, selected, log_file)


def config_failure(
    text: str,
    status: int,
    environment: Mapping[str, str],
    log_file: str | os.PathLike[str] | None = None,
) -> int:
    """Retain preflight failures whose stdout may be a consumed JSON value."""
    log = None
    try:
        if log_file is None:
            directory = Path(
                environment.get("DYAPP_CHECK_LOG_DIR", "build/check-output")
            )
            directory.mkdir(parents=True, exist_ok=True)
            log_file = directory / f"docker-config-{uuid.uuid4().hex}.log"
        with Path(log_file).open("a") as output:
            output.write(text)
        log = log_file
    except OSError as error:
        text += f"\n{type(error).__name__}: {error}"
    return report_failure("Docker configuration", status, text, log)


# Docker rejects a CPU limit above the host's CPU count (2 on GitHub
# runners); DYAPP_CPUS lowers it.
CPUS = min(int(os.environ.get("DYAPP_CPUS") or 4), 4, os.cpu_count() or 1)


def image_build_command(
    build: ComposeBuild,
    service: ComposeService,
    environment: Mapping[str, str],
) -> tuple[list[str], str]:
    filename = build.get("dockerfile", "Dockerfile")
    dockerfile = Path(build["context"]) / filename
    # CI layer cache (DYAPP_BUILD_CACHE=gha) needs BuildKit, which has no
    # CPU quota and cannot see local base images such as dyapp:dev-*.
    cache = environment.get("DYAPP_BUILD_CACHE")
    if cache and "FROM dyapp:" not in dockerfile.read_text():
        scope = service["image"].replace(":", "-")
        command = [
            "docker",
            "buildx",
            "build",
            "--load",
            "--cache-from",
            f"type={cache},scope={scope}",
        ]
        # Only main writes the cache: other branches and pull requests
        # read it, so they neither poison it nor fill its 10 GB limit.
        if environment.get("GITHUB_REF") == "refs/heads/main":
            command += ["--cache-to", f"type={cache},scope={scope}"]
        buildkit = "1"
    else:
        command = [
            "docker",
            "build",
            "--cpu-period",
            "100000",
            "--cpu-quota",
            str(CPUS * 100000),
            "--build-arg",
            f"DYAPP_CPUS={CPUS}",
        ]
        buildkit = "0"
    command.extend(
        [
            "--label",
            "dyapp.local",
            "-t",
            service["image"],
            "-f",
            str(dockerfile),
        ]
    )
    if build.get("target"):
        command.extend(["--target", build["target"]])
    if environment.get("DYAPP_BUILD_NETWORK") == "host":
        command.extend(["--network", "host"])
    for key, value in build.get("args", {}).items():
        command.extend(
            ["--build-arg", key if value is None else f"{key}={value}"]
        )
    command.append(build["context"])
    return command, buildkit


def build_image(
    command: Sequence[str],
    environment: Mapping[str, str],
    label: str,
    log_file: str | os.PathLike[str] | None = None,
) -> int:
    if (
        "--cache-from" not in command
        or environment.get("DYAPP_VERBOSE") == "1"
    ):
        return run_logged(command, environment, label, log_file=log_file)
    directory = Path(
        environment.get("DYAPP_CHECK_LOG_DIR", "build/check-output")
    )
    directory.mkdir(parents=True, exist_ok=True)
    first = (
        Path(log_file)
        if log_file
        else directory / f"docker-{uuid.uuid4().hex}.log"
    )
    status = run_logged(
        command, environment, label, log_file=first, quiet_failure=True
    )
    if not status or not first.is_file():
        return status
    text = read_build_log(first)
    fresh = cache_recovery_command(command, status, text)
    if fresh is None:
        return report_failure(label, status, text, first)
    if log_file is not None:
        retained = directory / f"docker-cache-failure-{uuid.uuid4().hex}.log"
        shutil.copyfile(first, retained)
        first = retained
    recovery = directory / f"docker-cache-recovery-{uuid.uuid4().hex}.log"
    print(
        f"INFO {label}: rebuilding without remote cache; first log: {first}",
        flush=True,
    )
    return run_logged(fresh, environment, label, log_file=recovery)


def build_images(
    arguments: Sequence[str],
    environment: Mapping[str, str],
    log_file: str | os.PathLike[str] | None = None,
) -> int:
    if environment.get("DYAPP_BUILD_NETWORK") not in (None, "", "host"):
        return config_failure(
            "ValueError: DYAPP_BUILD_NETWORK supports only 'host'",
            2,
            environment,
            log_file,
        )
    value_options = {"-f", "--file", "--profile", "-p", "--project-name"}
    candidates = [i for i, value in enumerate(arguments) if value == "build"]
    index = next(
        i
        for i in candidates
        if i == 0 or arguments[i - 1] not in value_options
    )
    selected = arguments[index + 1 :]
    if any(name.startswith("-") for name in selected):
        return config_failure(
            "ValueError: Unsupported build options; "
            "CPU limits must be preserved",
            2,
            environment,
            log_file,
        )
    result = subprocess.run(
        [
            "docker",
            "compose",
            *arguments[:index],
            "config",
            "--format",
            "json",
        ],
        env=environment,
        capture_output=True,
        text=True,
        check=False,
    )
    if result.returncode:
        return config_failure(
            result.stdout + result.stderr,
            result.returncode,
            environment,
            log_file,
        )
    services: dict[str, ComposeService] = json.loads(result.stdout)["services"]
    for name in selected or list(services):
        if name not in services:
            return config_failure(
                f"ValueError: Unknown build service: {name}",
                2,
                environment,
                log_file,
            )
        service = services[name]
        build = service.get("build")
        if not build:
            continue
        if set(build) - {"context", "dockerfile", "args", "target"}:
            return config_failure(
                f"ValueError: Unsupported build configuration: {name}",
                2,
                environment,
                log_file,
            )
        command, buildkit = image_build_command(build, service, environment)
        status = build_image(
            command,
            {**environment, "DOCKER_BUILDKIT": buildkit},
            service["image"],
            log_file=log_file,
        )
        if status:
            return status
    # A rebuilt image leaves its old version untagged; base images pulled
    # by digest lack the label.
    subprocess.run(
        ["docker", "image", "prune", "-f", "--filter", "label=dyapp.local"],
        env=environment,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        check=False,
    )
    return 0


def make_bind_directories(
    arguments: Sequence[str], root: Path | None = None
) -> None:
    """Create the build/ bind mounts of the given compose files.

    So build/ can be deleted. Made here, they are the host user's; Docker
    would create a missing one as root.
    """
    root = root or Path(__file__).resolve().parents[2]
    files = [
        arguments[i + 1]
        for i, value in enumerate(arguments[:-1])
        if value in ("-f", "--file")
    ]
    for file in files:
        text = (root / file).read_text()
        for name in re.findall(r"\.\./\.\./(build/[^}:\s]+)\}?:", text):
            directory = root / name
            directory.mkdir(parents=True, exist_ok=True)
        if "    - ../../build/linux-tauri-gen:/app/clients/linux/gen" in text:
            # The read-only app bind must already contain the nested target.
            (root / "clients/linux/gen").mkdir(parents=True, exist_ok=True)


def compose_files(root: Path, arguments: Sequence[str]) -> list[Path]:
    return [
        root / arguments[i + 1]
        for i, value in enumerate(arguments[:-1])
        if value in ("-f", "--file")
    ]


def compose_services(root: Path, arguments: Sequence[str]) -> set[str]:
    services = set()
    for file in compose_files(root, arguments):
        for line in file.read_text().splitlines():
            match = re.match(r"^  ([a-zA-Z0-9_-]+):$", line)
            if match:
                services.add(match.group(1))
    return services


def worktree_git_directory(root: Path) -> Path | None:
    """Find the main-checkout git metadata referenced by a worktree."""
    marker = root / ".git"
    if not marker.is_file():
        return None
    text = marker.read_text().strip()
    if not text.startswith("gitdir:"):
        return None
    gitdir = Path(text.removeprefix("gitdir:").strip())
    if not gitdir.is_absolute():
        gitdir = (root / gitdir).resolve()
    if (
        gitdir.parent.name != "worktrees"
        or gitdir.parent.parent.name != ".git"
    ):
        return None
    return gitdir.parent.parent


def runtime_mount_override(
    root: Path, services: set[str], cargo_git_cache: str = ""
) -> str | None:
    """Mount worktree metadata and an explicitly selected Cargo Git cache."""
    dev_services = services & {"dev", "quality", "coverage", "security"}
    mounts: dict[str, list[dict[str, object]]] = {}
    common = worktree_git_directory(root)
    if common is not None:
        git_mount: dict[str, object] = {
            "type": "bind",
            "source": str(common).replace("$", "$$"),
            "target": str(common).replace("$", "$$"),
            "read_only": True,
            "bind": {"create_host_path": False},
        }
        for service in sorted(dev_services | (services & {"linux-test"})):
            mounts[service] = [git_mount]
    if cargo_git_cache:
        cache = (root / cargo_git_cache).resolve()
        cargo_mount: dict[str, object] = {
            "type": "bind",
            "source": str(cache).replace("$", "$$"),
            "target": "/usr/local/cargo/git",
            "bind": {"create_host_path": False},
        }
        for service in sorted(dev_services):
            mounts.setdefault(service, []).append(cargo_mount)
    if not mounts:
        return None
    return json.dumps(
        {
            "services": {
                service: {"volumes": volumes}
                for service, volumes in mounts.items()
            }
        }
    )


@contextmanager
def worktree_arguments(
    root: Path,
    arguments: list[str],
    temporary: Path,
    cargo_git_cache: str = "",
) -> Iterator[list[str]]:
    text = runtime_mount_override(
        root, compose_services(root, arguments), cargo_git_cache
    )
    if text is None:
        yield arguments
        return
    override = temporary / f"dyapp-worktree-{uuid.uuid4().hex}.yml"
    override.write_text(text)
    try:
        index = next(
            (
                i
                for i, argument in enumerate(arguments)
                if argument in ("build", "run")
            ),
            len(arguments),
        )
        yield [*arguments[:index], "-f", str(override), *arguments[index:]]
    finally:
        override.unlink(missing_ok=True)


def rust_cache_arguments(
    root: Path, arguments: list[str], environment: Mapping[str, str]
) -> list[str]:
    test_compose = root / "tests/docker/compose.dev.yml"
    if (
        "run" not in arguments
        or test_compose not in compose_files(root, arguments)
        or environment.get("DYAPP_RUST_CACHE") == "0"
    ):
        return arguments
    index = arguments.index("run")
    prefix = arguments[:index]
    if "--profile" not in prefix:
        return arguments
    profile = prefix[prefix.index("--profile") + 1]
    if profile not in {"test", "quality"}:
        return arguments

    directory = start_rust_cache(root, environment)
    options = [
        "--volume",
        f"{directory}:/rust-cache:ro",
        "--env",
        "RUSTC_WRAPPER=sccache",
        "--env",
        "SCCACHE_REDIS_ENDPOINT=redis+unix://localhost/rust-cache/valkey.sock",
    ]
    return [*arguments[: index + 1], *options, *arguments[index + 1 :]]


def start_rust_cache(root: Path, environment: Mapping[str, str]) -> Path:
    common_git = subprocess.check_output(
        ["git", "rev-parse", "--path-format=absolute", "--git-common-dir"],
        cwd=root,
        text=True,
    ).strip()
    directory = Path(common_git).parent / "build/rust-cache"
    directory.mkdir(mode=0o700, parents=True, exist_ok=True)
    fingerprint = sha256(os.fsencode(directory)).hexdigest()[:16]
    cache_env = {
        **environment,
        "DYAPP_RUST_CACHE_DIR": str(directory),
        "DYAPP_CACHE_UID": environment["DYAPP_UID"],
        "DYAPP_CACHE_GID": environment["DYAPP_GID"],
    }
    command = [
        "docker",
        "compose",
        "-p",
        f"dyapp-rust-cache-{fingerprint}",
        "-f",
        str(root / "tools/docker/compose.rust-cache.yml"),
        "up",
        "-d",
        "--wait",
        "--wait-timeout",
        "20",
    ]
    with (directory / "startup.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        result = subprocess.run(
            command, env=cache_env, capture_output=True, text=True, check=False
        )
    if result.returncode:
        error = result.stderr.strip()
        raise RuntimeError(f"Local Rust cache could not start: {error}")
    return directory


CHECK_ARTIFACTS = {
    "batches.json",
    "check-output",
    "complexity",
    "fuzz-artifacts",
    "fuzz-corpus",
    "fuzz-output",
    "mutants.diff",
    "mutants.out",
    "mutants.out.old",
    "nextest",
    "panics.json",
    "unused-public.json",
    "unused-public.stderr",
}


def retain_check_output(scratch: Path, reports: Path) -> None:
    if scratch.is_symlink() or reports.parent.is_symlink():
        raise ValueError("Check scratch or report directory was replaced")
    for output in scratch.iterdir():
        if not output.is_symlink() and (
            output.name in CHECK_ARTIFACTS
            or output.name.startswith("coverage.")
        ):
            reports.mkdir(parents=True, exist_ok=True)
            output.rename(reports / output.name)
    shutil.rmtree(scratch)


def check_directories(root: Path) -> tuple[Path, Path]:
    build = root / "build"
    parent = build / "docker-checks"
    reports = build / "docker-check-reports"
    for path in (build, parent, reports):
        if path.is_symlink():
            raise ValueError(f"Check output directory is a symlink: {path}")
        path.mkdir(exist_ok=True)
    scratch = Path(mkdtemp(prefix="run-", dir=parent))
    return scratch, reports / scratch.name


def interrupt_check(_signum: int, _frame: object) -> None:
    raise KeyboardInterrupt


def main() -> int:
    temporary = Path("build/tmp")
    temporary.mkdir(parents=True, exist_ok=True)
    arguments = sys.argv[1:]
    disposable = arguments[:1] == ["--disposable-check-output"]
    if disposable:
        arguments = arguments[1:]
        if (
            "run" not in arguments
            or "--no-deps" not in arguments
            or any(flag in arguments for flag in ("--rm", "--detach", "-d"))
        ):
            raise ValueError(
                "Disposable output requires an attached Compose run "
                "--no-deps without --rm"
            )
    log_file: str | None = None
    if arguments[:1] == ["--log-file"]:
        log_file, arguments = arguments[1], arguments[2:]
    make_bind_directories(arguments)
    uid, gid = str(os.getuid()), str(os.getgid())
    environment = {
        **os.environ,
        "COMPOSE_PARALLEL_LIMIT": "1",
        "COVERAGE_RUN_ID": uuid.uuid4().hex,
        "DYAPP_CPUS": str(CPUS),
        "DYAPP_UID": os.environ.get("DYAPP_UID", "") or uid,
        "DYAPP_GID": os.environ.get("DYAPP_GID", "") or gid,
        "DYAPP_EMULATOR_CPUS": str(max(1, CPUS - 1)),
    }
    root = Path(__file__).resolve().parents[2]
    arguments = rust_cache_arguments(root, arguments, environment)
    with (
        worktree_arguments(
            root,
            arguments,
            temporary,
            environment.get("DYAPP_CARGO_GIT_CACHE", ""),
        ) as arguments,
        (temporary / "dyapp-docker.lock").open("a") as lock,
    ):
        fcntl.flock(lock, fcntl.LOCK_EX)
        if "build" in arguments and "run" not in arguments:
            return build_images(arguments, environment, log_file)
        cleanup = None
        after_stop: Callable[[], None] | None = None
        if "run" in arguments:
            prefix = arguments[: arguments.index("run")]
            cleanup = ["docker", "compose", *prefix, "stop"]
            if disposable:
                signal.signal(signal.SIGTERM, interrupt_check)
                scratch, reports = check_directories(root)
                name = f"dyapp-check-{uuid.uuid4().hex}"
                cleanup = ["docker", "container", "rm", "--force", name]
                index = arguments.index("run") + 1
                arguments[index:index] = [
                    "--name",
                    name,
                    "--volume",
                    f"{scratch}:/workspace/build",
                ]
                after_stop = partial(retain_check_output, scratch, reports)
            # Captured checks must not allocate a pseudo-terminal.
            if environment.get("DYAPP_VERBOSE") != "1":
                index = arguments.index("run") + 1
                arguments.insert(index, "--no-TTY")
        label = "Docker Compose"
        if "--profile" in arguments:
            label += f" {arguments[arguments.index('--profile') + 1]}"
        return run_logged(
            ["docker", "compose", *arguments],
            environment,
            label,
            cleanup,
            log_file,
            after_stop=after_stop,
        )


if __name__ == "__main__":
    try:
        status = main()
    except KeyboardInterrupt:
        status = config_failure(
            "KeyboardInterrupt: interrupted", 130, os.environ
        )
    except Exception:
        status = config_failure(traceback.format_exc(), 1, os.environ)
    sys.exit(status)
