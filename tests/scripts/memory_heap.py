"""Configure bounded allocation traces for the loopback daemon fixtures."""

from collections.abc import Mapping
from pathlib import Path
from struct import Struct


PROFILE = "DYAPP_PLATEAU_GLIBC_PROFILE"
HEAPTRACK = "DYAPP_PLATEAU_HEAPTRACK"
TRACE = "glibc-heap.bin"
RECORD = Struct("<QQQ")
RECORDS = 128
LIMIT_BYTES = 512 * 1024 * 1024


def heaptrack_trace(environment: Mapping[str, str]) -> Path:
    directory = Path(environment["DYAPP_MEMORY_REPORT_DIR"])
    port = Path(environment["DYAPPD_STORAGE_DIR"]).name
    return directory / f"heap-{port}.raw"


def daemon_command(binary: str, environment: Mapping[str, str]) -> list[str]:
    if HEAPTRACK in environment:
        preload = [
            f"LD_PRELOAD={environment[HEAPTRACK]}",
            f"DUMP_HEAPTRACK_OUTPUT={heaptrack_trace(environment)}",
        ]
    elif PROFILE in environment:
        output = Path(environment["DYAPPD_STORAGE_DIR"]) / TRACE
        preload = [
            f"LD_PRELOAD={environment[PROFILE]}",
            f"MEMUSAGE_OUTPUT={output}",
            f"MEMUSAGE_BUFFER_SIZE={RECORDS}",
            "MEMUSAGE_NO_TIMER=1",
        ]
    else:
        return [binary]
    return [
        "/usr/bin/prlimit",
        f"--fsize={LIMIT_BYTES}:{LIMIT_BYTES}",
        "--",
        "/usr/bin/env",
        *preload,
        binary,
    ]


def live_bytes(path: Path) -> int:
    """Read the latest allocation sample after a workload round."""
    with path.open("rb") as traces:
        size = traces.seek(0, 2)
        complete = size // RECORD.size
        if size >= LIMIT_BYTES or complete <= 2:
            raise ValueError(f"Missing or oversized heap trace: {path}")
        first = max(2, complete - RECORDS)
        traces.seek(first * RECORD.size)
        recent = traces.read((complete - first) * RECORD.size)
    timestamp, heap = max(
        (timestamp, heap) for heap, _, timestamp in RECORD.iter_unpack(recent)
    )
    if heap == 0 or timestamp == 0:
        raise ValueError(f"Empty allocator sample: {path}")
    return int(heap)
