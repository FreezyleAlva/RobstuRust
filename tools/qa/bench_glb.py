"""Linux-only export microbenchmark. No Roblox Studio process is measured."""
import base64
import json
import os
import random
from pathlib import Path
from statistics import median
import struct
import sys
import tempfile
import zlib


def chunk(name, data):
    return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))


def fixture(root):
    # A synthetic inline buffer and repeated references to one image.
    rng = random.Random(101)
    prefix = b"\x89PNG\r\n\x1a\n"
    header = struct.pack(">IIBBBBB", 512, 512, 8, 6, 0, 0, 0)
    pixels = b"".join(b"\0" + rng.randbytes(2048) for _ in range(512))
    (root / "tex.png").write_bytes(prefix + chunk(b"IHDR", header) +
                                  chunk(b"IDAT", zlib.compress(pixels, 1)) + chunk(b"IEND", b""))
    refs = [{"uri": "tex.png", "name": str(n)} for n in range(48)]
    block = base64.b64encode(bytes(49152))
    with (root / "scene.gltf").open("wb") as out:
        out.write(b'{"asset":{"version":"2.0"},"images":')
        out.write(json.dumps(refs).encode())
        out.write(b',"buffers":[{"byteLength":25165824,"uri":"data:application/octet-stream;base64,')
        for _ in range(512):
            out.write(block)
        out.write(b'"}]}')


def trial(binary, root):
    output = root / "scene.glb"
    pid = os.posix_spawn(binary, [binary, "glb", str(root / "scene.gltf")], os.environ,
                         file_actions=[(os.POSIX_SPAWN_OPEN, 1, os.devnull, os.O_WRONLY, 0)])
    _, status, stats = os.wait4(pid, 0)
    if status:
        raise RuntimeError("Export failed")
    result = (stats.ru_maxrss / 1024, (stats.ru_utime + stats.ru_stime) * 1000,
              output.stat().st_size / 1048576)
    output.unlink()
    return result


if __name__ == "__main__":
    if len(sys.argv) != 3 or sys.platform != "linux":
        raise SystemExit("Linux only. Pass paths to the old and new release binaries.")
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        fixture(root)
        samples = [[], []]
        for i in range(8):  # First pair warms disk cache.
            for k in ([0, 1] if i % 2 == 0 else [1, 0]):
                point = trial(sys.argv[k + 1], root)
                if i:
                    samples[k].append(point)
        for idx, series in enumerate(samples):
            print(sys.argv[idx + 1], "median of 7 | peak RSS MiB, CPU ms, output MiB",
                  [round(median(c), 2) for c in zip(*series)])
