"""Answer dyapp.test A queries with 10.0.2.2 for Android tests."""

import argparse
import json
from pathlib import Path
import socket
import struct

HOSTNAME = "dyapp.test"
ADDRESS = "10.0.2.2"
PORT = 53535


def question(packet: bytes) -> tuple[str, int, int, int]:
    """Return a DNS question's name, type, class and end offset."""
    if len(packet) < 17 or struct.unpack("!H", packet[4:6])[0] != 1:
        raise ValueError("Expected one DNS question")
    labels = []
    offset = 12
    while True:
        if offset >= len(packet):
            raise ValueError("Truncated DNS name")
        length = packet[offset]
        offset += 1
        if length == 0:
            break
        if length > 63 or offset + length > len(packet):
            raise ValueError("Invalid DNS label")
        labels.append(packet[offset : offset + length].decode("ascii"))
        offset += length
    if offset + 4 > len(packet):
        raise ValueError("Truncated DNS question")
    query_type, query_class = struct.unpack("!HH", packet[offset : offset + 4])
    return ".".join(labels), query_type, query_class, offset + 4


def answer(packet: bytes) -> bytes:
    """Build a deterministic A/AAAA response for the controlled hostname."""
    hostname, query_type, query_class, end = question(packet)
    response = bytearray(packet[:end])
    response[2] = 0x81
    response[3] = 0x80
    response[6:8] = b"\0\0"
    if hostname != HOSTNAME or query_class != 1:
        response[3] = 0x82
        return bytes(response)
    if query_type == 1:
        response[6:8] = b"\0\1"
        response.extend(b"\xc0\x0c\0\x01\0\x01\0\0\0\x01\0\x04")
        response.extend(socket.inet_aton(ADDRESS))
    return bytes(response)


def serve(ready: Path) -> None:
    """Bind UDP before readiness, then serve until the container stops."""
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as server:
        server.bind(("127.0.0.1", PORT))
        with ready.open("w", encoding="utf-8") as signal:
            json.dump(
                {"address": f"{ADDRESS}:{PORT}", "hostname": f"{HOSTNAME}."},
                signal,
            )
            signal.write("\n")
            signal.flush()
        while True:
            packet, peer = server.recvfrom(512)
            try:
                response = answer(packet)
            except (UnicodeError, ValueError):
                continue
            server.sendto(response, peer)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ready", type=Path, required=True)
    args = parser.parse_args()
    serve(args.ready)


if __name__ == "__main__":
    main()
