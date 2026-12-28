#!/usr/bin/env python3
"""Regenerate the platform icons from icon.svg. Needs PyGObject and librsvg's pixbuf loader."""
import struct
from pathlib import Path

import gi
gi.require_version("GdkPixbuf", "2.0")
from gi.repository import GdkPixbuf

here = Path(__file__).resolve().parent
repo = here.parent.parent


def png(size):
    source = here / "icon.svg"
    render_size = max(size, 128)
    image = GdkPixbuf.Pixbuf.new_from_file_at_size(str(source), render_size, render_size)
    if size < render_size:
        image = image.scale_simple(size, size, GdkPixbuf.InterpType.BILINEAR)
    return bytes(image.save_to_bufferv("png", [], [])[1])


(here / "icon.png").write_bytes(png(1024))

for size in (16, 22, 24, 32, 48, 64, 128, 256, 512):
    name = "copyglow" if size == 512 else f"icons/{size}/copyglow"
    path = repo / f"linux/{name}.png"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(png(size))

(repo / "macos/tray.png").write_bytes(png(32))

sizes = [16, 20, 24, 28, 32, 40, 48, 64, 128, 256]
images = [png(size) for size in sizes]
offset = 6 + 16 * len(sizes)
header = struct.pack("<3H", 0, 1, len(sizes))
for size, data in zip(sizes, images):
    header += struct.pack("<4B2H2I", size % 256, size % 256, 0, 0, 1, 32, len(data), offset)
    offset += len(data)
(repo / "windows/icon.ico").write_bytes(header + b"".join(images))

types = {"icp4": 16, "icp5": 32, "icp6": 64, "ic07": 128, "ic08": 256, "ic09": 512, "ic10": 1024}
body = b""
for tag, size in types.items():
    data = png(size)
    body += tag.encode() + struct.pack(">I", len(data) + 8) + data
(repo / "macos/icon.icns").write_bytes(b"icns" + struct.pack(">I", len(body) + 8) + body)
