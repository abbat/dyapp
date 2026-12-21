"""Read bounded glibc allocation traces from the loopback daemon fixtures."""

from collections.abc import Mapping
from pathlib import Path
from struct import Struct


PROFILE = "DYAPP_PLATEAU_GLIBC_PROFILE"
TRACE = "glibc-heap.bin"
RECORD = Struct("<QQQ")
RECORDS = 128
LIMIT_BYTES = 512 * 1024 * 1024


def daemon_command(binary: str, environment: Mapping[str, str]) -> list[str]:
    library = environment.get(PROFILE)
    if library is None:
        return [binary]
    output = Path(environment["DYAPPD_STORAGE_DIR"]) / TRACE
    return [
        "/usr/bin/prlimit",
        f"--fsize={LIMIT_BYTES}:{LIMIT_BYTES}",
        "--",
        "/usr/bin/env",
        f"LD_PRELOAD={library}",
        f"MEMUSAGE_OUTPUT={output}",
        f"MEMUSAGE_BUFFER_SIZE={RECORDS}",
        "MEMUSAGE_NO_TIMER=1",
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
