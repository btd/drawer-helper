"""Draws the icon of the app: icon.icns for Mac and icon.ico for Windows. Needs a Mac."""

import math
import pathlib
import struct
import subprocess
import tempfile
import zlib

HERE = pathlib.Path(__file__).parent
GROUND, EDGE = (32, 36, 43), (74, 82, 96)
SHADOW, BASE, LIGHT = (122, 33, 48), (214, 72, 62), (255, 163, 112)
CENTRE, RADIUS, TIP = (0.5, 0.605), 0.225, 0.17


def square(x, y, margin):
    """Distance to a rounded square, negative inside."""
    half = 0.5 - margin
    corner = half * 0.45
    dx, dy = abs(x - 0.5) - half + corner, abs(y - 0.5) - half + corner
    return math.hypot(max(dx, 0), max(dy, 0)) + min(max(dx, dy), 0) - corner


def drop(x, y):
    """Distance to a drop: a circle and the two lines that touch it from the tip."""
    dx, dy = abs(x - CENTRE[0]), y - CENTRE[1]
    length = CENTRE[1] - TIP
    sine = RADIUS / length
    cosine = math.sqrt(1 - sine * sine)
    if dy > -RADIUS * sine:
        return math.hypot(dx, dy) - RADIUS
    along = dx * sine + (y - TIP) * cosine
    if along < 0:
        return math.hypot(dx, y - TIP)
    return dx * cosine - (y - TIP) * sine


def circle(x, y, cx, cy, r):
    return math.hypot(x - cx, y - cy) - r


def png(size, margin):
    def cover(distance):
        return min(max(0.5 - distance * size, 0), 1)

    def mix(under, over, share):
        return tuple(u + (o - u) * share for u, o in zip(under, over))

    rows = bytearray()
    line = max(0.006, 1 / size)
    for row in range(size):
        rows.append(0)
        for column in range(size):
            x, y = (column + 0.5) / size, (row + 0.5) / size
            outside = square(x, y, margin)
            colour = mix(EDGE, GROUND, cover(outside + line))
            tones = mix(SHADOW, BASE, cover(circle(x, y, 0.445, 0.53, 0.225)))
            tones = mix(tones, LIGHT, cover(circle(x, y, 0.415, 0.545, 0.095)))
            colour = mix(colour, tones, cover(drop(x, y)))
            rows += bytes(round(c) for c in colour) + bytes([round(255 * cover(outside))])

    def chunk(kind, data):
        check = zlib.crc32(kind + data)
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", check)

    head = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    body = chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(bytes(rows), 9))
    return b"\x89PNG\r\n\x1a\n" + body + chunk(b"IEND", b"")


def mac():
    with tempfile.TemporaryDirectory() as folder:
        icons = pathlib.Path(folder, "icon.iconset")
        icons.mkdir()
        for points in (16, 32, 128, 256, 512):
            icons.joinpath(f"icon_{points}x{points}.png").write_bytes(png(points, 0.098))
            icons.joinpath(f"icon_{points}x{points}@2x.png").write_bytes(png(points * 2, 0.098))
        out = HERE / "icon.icns"
        subprocess.run(["iconutil", "-c", "icns", icons, "-o", out], check=True)


def windows():
    images = [(size, png(size, 0.02)) for size in (16, 20, 24, 32, 40, 48, 64, 256)]
    place = 6 + 16 * len(images)
    head, body = struct.pack("<HHH", 0, 1, len(images)), b""
    for size, image in images:
        head += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(image), place)
        place += len(image)
        body += image
    (HERE / "icon.ico").write_bytes(head + body)


if __name__ == "__main__":
    mac()
    windows()
