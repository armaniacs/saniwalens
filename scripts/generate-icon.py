#!/usr/bin/env python3
"""Generate the saniwalens app icons with the Python standard library only.

Design: a "lens" — saniwalens is a lens onto coding-agent usage. A dark
rounded square carries an accent ring (the lens barrel), a round-capped
handle to the lower right, and a faint glass disc inside the ring with a
small glint. Every pixel is decided by plain center-distance tests, and the
script takes no input, reads no clock, and draws no random numbers, so the
same script always produces the same bytes.

Outputs (all committed under gui/src-tauri/icons/ because
`tauri::generate_context!()` and Windows `tauri-build` read them at compile
time on every OS):

    icon.png   1024x1024 RGBA master
    icon.icns  ic07=128 / ic08=256 / ic09=512 / ic10=1024 (PNG entries)
    icon.ico   16/32/64/128/256 PNG-in-ICO (256 encodes as size byte 0)

No Pillow, no iconutil (iconutil rejects programmatically generated
iconsets); PNG encoding, ICNS boxing, and ICO boxing below use only
`zlib` + `struct`.
"""

import math
import struct
import zlib
from pathlib import Path


def encode_png(width, height, rgba):
    def chunk(tag, data):
        crc = zlib.crc32(tag + data) & 0xFFFFFFFF
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", crc)

    raw = bytearray()
    stride = width * 4
    for y in range(height):
        raw.append(0)
        start = y * stride
        raw.extend(rgba[start : start + stride])
    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    compressed = zlib.compress(bytes(raw), level=9)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", compressed) + chunk(b"IEND", b"")


def write_icns(path, entries):
    body = bytearray()
    for tag, png_bytes in entries:
        body.extend(tag)
        body.extend(struct.pack(">I", len(png_bytes) + 8))
        body.extend(png_bytes)
    with open(path, "wb") as f:
        f.write(b"icns" + struct.pack(">I", len(body) + 8))
        f.write(body)


def write_ico(path, entries):
    header = struct.pack("<HHH", 0, 1, len(entries))
    offset = 6 + 16 * len(entries)
    directory = bytearray()
    payload = bytearray()
    for size, png_bytes in entries:
        w_byte = 0 if size >= 256 else size
        directory.extend(struct.pack("<BBBBHHII", w_byte, w_byte, 0, 0, 1, 32, len(png_bytes), offset))
        payload.extend(png_bytes)
        offset += len(png_bytes)
    with open(path, "wb") as f:
        f.write(header)
        f.write(directory)
        f.write(payload)


# --- palette and geometry (1024 master coordinates) -------------------------

BG = (0x1D, 0x1F, 0x24)  # near-black slate, opaque
ACCENT = (0x4D, 0xA3, 0xFF)  # lens barrel + handle
GLASS = (0x28, 0x30, 0x3E)  # faint glass disc inside the ring
GLINT = (0xD8, 0xE9, 0xFF)  # small highlight, blended weakly

CENTER = (452.0, 452.0)  # lens sits up-left so the handle breathes
GLASS_RADIUS = 262.0  # tucks under the ring's inner edge
RING_MID_RADIUS = 292.0
RING_HALF_WIDTH = 34.0  # barrel thickness 68
HANDLE_HALF_WIDTH = 40.0
_DIAG = 1.0 / math.sqrt(2.0)
HANDLE_START = (CENTER[0] + 250.0 * _DIAG, CENTER[1] + 250.0 * _DIAG)
HANDLE_END = (CENTER[0] + 560.0 * _DIAG, CENTER[1] + 560.0 * _DIAG)
GLINT_CENTER = (368.0, 358.0)
GLINT_RADIUS = 74.0
GLINT_ALPHA = 0.32
CORNER_RADIUS = 180.0


def sd_rounded_box(px, py, cx, cy, half, r):
    """Signed distance to a centered rounded square (negative inside)."""
    qx = abs(px - cx) - (half - r)
    qy = abs(py - cy) - (half - r)
    ox = qx if qx > 0.0 else 0.0
    oy = qy if qy > 0.0 else 0.0
    outside = math.sqrt(ox * ox + oy * oy)
    inside = min(max(qx, qy), 0.0)
    return outside + inside - r


def sd_segment(px, py, a, b):
    """Signed distance to a capsule's spine (round caps come from -width)."""
    pax, pay = px - a[0], py - a[1]
    bax, bay = b[0] - a[0], b[1] - a[1]
    h = pax * bax + pay * bay
    bb = bax * bax + bay * bay
    if h <= 0.0:
        t = 0.0
    elif h >= bb:
        t = 1.0
    else:
        t = h / bb
    dx = pax - t * bax
    dy = pay - t * bay
    return math.sqrt(dx * dx + dy * dy)


def cover(dist):
    """1px anti-alias band around a signed distance."""
    if dist >= 0.5:
        return 0.0
    if dist <= -0.5:
        return 1.0
    return 0.5 - dist


def mix(base, over, alpha):
    return base + (over - base) * alpha


def render_master():
    """Paint the 1024x1024 RGBA master, one pixel at a time."""
    side = 1024
    cx, cy = CENTER
    rgba = bytearray(side * side * 4)
    write = 0
    for y in range(side):
        py = y + 0.5
        for x in range(side):
            px = x + 0.5
            d_bg = sd_rounded_box(px, py, 512.0, 512.0, 512.0, CORNER_RADIUS)
            a_bg = cover(d_bg)
            if a_bg <= 0.0:
                write += 4
                continue
            r, g, b = BG
            dist = math.sqrt((px - cx) ** 2 + (py - cy) ** 2)
            # Glass disc, then the glint over it.
            a_glass = cover(dist - GLASS_RADIUS)
            if a_glass > 0.0:
                r = mix(r, GLASS[0], a_glass)
                g = mix(g, GLASS[1], a_glass)
                b = mix(b, GLASS[2], a_glass)
            a_glint = cover(math.sqrt((px - GLINT_CENTER[0]) ** 2 + (py - GLINT_CENTER[1]) ** 2) - GLINT_RADIUS)
            if a_glint > 0.0:
                r = mix(r, GLINT[0], a_glint * GLINT_ALPHA)
                g = mix(g, GLINT[1], a_glint * GLINT_ALPHA)
                b = mix(b, GLINT[2], a_glint * GLINT_ALPHA)
            # Lens barrel + handle, on top.
            d_ring = abs(dist - RING_MID_RADIUS) - RING_HALF_WIDTH
            d_handle = sd_segment(px, py, HANDLE_START, HANDLE_END) - HANDLE_HALF_WIDTH
            a_metal = cover(d_ring)
            d_handle_cov = cover(d_handle)
            if d_handle_cov > a_metal:
                a_metal = d_handle_cov
            if a_metal > 0.0:
                r = mix(r, ACCENT[0], a_metal)
                g = mix(g, ACCENT[1], a_metal)
                b = mix(b, ACCENT[2], a_metal)
            rgba[write] = int(r + 0.5)
            rgba[write + 1] = int(g + 0.5)
            rgba[write + 2] = int(b + 0.5)
            rgba[write + 3] = int(a_bg * 255.0 + 0.5)
            write += 4
    return side, rgba


def downscale(width, height, rgba, target):
    """Simple area-average reduction (target must divide width evenly)."""
    factor = width // target
    assert width == height and factor * target == width, "square power-of-two only"
    out = bytearray(target * target * 4)
    src_stride = width * 4
    area = factor * factor
    for ty in range(target):
        for tx in range(target):
            rs = gs = bs = aas = 0
            base_y = ty * factor * src_stride
            base_x = tx * factor * 4
            for sy in range(factor):
                row = base_y + sy * src_stride + base_x
                for sx in range(factor):
                    i = row + sx * 4
                    rs += rgba[i]
                    gs += rgba[i + 1]
                    bs += rgba[i + 2]
                    aas += rgba[i + 3]
            o = (ty * target + tx) * 4
            out[o] = rs // area
            out[o + 1] = gs // area
            out[o + 2] = bs // area
            out[o + 3] = aas // area
    return out


def main():
    side, master = render_master()
    assert side == 1024

    sizes = {}
    for size in (16, 32, 64, 128, 256, 512):
        sizes[size] = downscale(1024, 1024, master, size)
    sizes[1024] = master

    icons = Path(__file__).resolve().parent.parent / "gui" / "src-tauri" / "icons"
    icons.mkdir(parents=True, exist_ok=True)

    (icons / "icon.png").write_bytes(encode_png(1024, 1024, sizes[1024]))
    write_icns(
        icons / "icon.icns",
        [
            (b"ic07", encode_png(128, 128, sizes[128])),
            (b"ic08", encode_png(256, 256, sizes[256])),
            (b"ic09", encode_png(512, 512, sizes[512])),
            (b"ic10", encode_png(1024, 1024, sizes[1024])),
        ],
    )
    write_ico(
        icons / "icon.ico",
        [(size, encode_png(size, size, sizes[size])) for size in (16, 32, 64, 128, 256)],
    )
    print(f"wrote {icons}/icon.png, icon.icns, icon.ico")


if __name__ == "__main__":
    main()
