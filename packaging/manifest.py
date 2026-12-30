#!/usr/bin/env python3
"""Lets Windows start paint-helper.exe without a console window.

The user interface library puts its own manifest into the program, and there can be only one. This
adds the setting to it, in the finished program and without changing its length.

    manifest.py paint-helper.exe          adds the setting
    manifest.py --check paint-helper.exe  fails if the setting, the icon or the version is missing
"""
import re
import struct
import sys
import xml.etree.ElementTree as ET

ICON_GROUP, VERSION, MANIFEST = 14, 16, 24
SPACE = "http://schemas.microsoft.com/SMI/2024/WindowsSettings"
SETTING = f'<consoleAllocationPolicy xmlns="{SPACE}">detached</consoleAllocationPolicy>'.encode()


def resources(exe):
    """Kind, place and length of each resource."""
    pe = struct.unpack_from("<I", exe, 0x3C)[0]
    if exe[:2] != b"MZ" or exe[pe : pe + 4] != b"PE\0\0":
        sys.exit("this is not a Windows program")
    count, size = struct.unpack_from("<H12xH", exe, pe + 6)
    header = pe + 24
    if struct.unpack_from("<H", exe, header)[0] != 0x20B:
        sys.exit("this is not a 64-bit program")
    root = struct.unpack_from("<I", exe, header + 112 + 2 * 8)[0]
    sections = [struct.unpack_from("<8x4I", exe, header + size + 40 * n) for n in range(count)]

    def place(address):
        for length, start, raw_length, raw in sections:
            if start <= address < start + max(length, raw_length):
                return address - start + raw
        sys.exit("the resources are damaged")

    def walk(offset, path):
        named, numbered = struct.unpack_from("<12xHH", exe, base + offset)
        for n in range(named + numbered):
            name, at = struct.unpack_from("<II", exe, base + offset + 16 + 8 * n)
            if at >> 31:
                yield from walk(at & 0x7FFF_FFFF, [*path, name])
            else:
                address, length = struct.unpack_from("<II", exe, base + at)
                yield path[0], place(address), length

    if not root:
        return []
    base = place(root)
    return list(walk(0, []))


def manifest(exe):
    found = [(at, length) for kind, at, length in resources(exe) if kind == MANIFEST]
    if len(found) != 1:
        sys.exit(f"expected one manifest, found {len(found)}")
    return found[0]


def policy(text):
    return [e.text for e in ET.fromstring(text).iter(f"{{{SPACE}}}consoleAllocationPolicy")]


def add(path):
    with open(path, "rb") as file:
        exe = file.read()
    at, length = manifest(exe)
    old = exe[at : at + length]
    if policy(old.decode()):
        return
    new = re.sub(rb"<!--.*?-->", b"", old, flags=re.S)
    new = re.sub(rb">\s+<", b"><", new).strip()
    end = b"</windowsSettings>"
    if new.count(end) != 1:
        sys.exit("the manifest has no single place for Windows settings")
    new = new.replace(end, SETTING + end)
    if len(new) > length:
        sys.exit(f"the manifest needs {len(new)} bytes, but has room for {length}")
    with open(path, "wb") as file:
        file.write(exe[:at] + new.ljust(length) + exe[at + length :])


def check(path):
    with open(path, "rb") as file:
        exe = file.read()
    kinds = {kind for kind, _, _ in resources(exe)}
    if ICON_GROUP not in kinds:
        sys.exit("the icon is missing")
    if VERSION not in kinds:
        sys.exit("the version is missing")
    at, length = manifest(exe)
    if policy(exe[at : at + length].decode()) != ["detached"]:
        sys.exit("the console setting is missing")


if __name__ == "__main__":
    match sys.argv[1:]:
        case ["--check", path]:
            check(path)
        case [path] if not path.startswith("-"):
            add(path)
        case _:
            sys.exit(__doc__)
