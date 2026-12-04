#!/usr/bin/env python3
"""Generate Poetry's icon with no external image libraries."""
import math
import os
import struct
import zlib

OUT = os.path.dirname(os.path.abspath(__file__))
SIZES = [16, 24, 32, 48, 64, 128, 256, 512]


def png_bytes(width, height, rgba):
    raw = bytearray()
    for y in range(height):
        raw.append(0)
        raw.extend(rgba[y * width * 4:(y + 1) * width * 4])

    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    return (b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
            + chunk(b"IEND", b""))


def clamp(v, lo=0.0, hi=1.0):
    return max(lo, min(hi, v))


def mix(a, b, t):
    return tuple(a[i] + (b[i] - a[i]) * t for i in range(3))


def sd_round_box(x, y, cx, cy, hx, hy, r):
    qx = abs(x - cx) - hx + r
    qy = abs(y - cy) - hy + r
    return math.hypot(max(qx, 0.0), max(qy, 0.0)) + min(max(qx, qy), 0.0) - r


def render(size):
    ss = 4
    n = size * ss
    buf = bytearray(n * n * 4)
    for y in range(n):
        v = y / max(1, n - 1)
        for x in range(n):
            u = x / max(1, n - 1)
            # Deep royal purple background with a lit upper-left corner.
            base = mix((42, 6, 53), (84, 5, 105), clamp(0.65 - 0.45 * u + 0.35 * v))
            glow = clamp(1.0 - math.hypot(u - 0.22, v - 0.12) / 0.72)
            base = mix(base, (181, 107, 255), glow * 0.34)
            # Rounded icon tile.
            d = sd_round_box(x / n, y / n, 0.5, 0.5, 0.47, 0.47, 0.20)
            if d > 0:
                continue
            edge = clamp(-d / 0.006)
            # A soft inner rim.
            rim = 1.0 - clamp(abs(d + 0.035) / 0.018)
            col = mix(base, (214, 170, 255), rim * 0.22)
            # Monogram P: stem + bowl ring.
            stem = sd_round_box(x / n, y / n, 0.385, 0.51, 0.052, 0.285, 0.045)
            cx, cy = 0.505, 0.405
            rr = math.hypot(x / n - cx, y / n - cy)
            ring = max(rr - 0.195, 0.108 - rr)
            bowl = max(ring, 0.365 - x / n, y / n - 0.56)
            p = min(stem, bowl)
            if p < 0.006:
                a = clamp((0.006 - p) / 0.006)
                # White face, faint lavender shadow at the bottom.
                face = mix((255, 255, 255), (226, 202, 255), clamp((y / n - 0.25) * 0.9))
                col = mix(col, face, a)
            # Quill flourish: a slim diagonal accent across the bowl's lower right.
            # Distance to a segment from (0.44,0.61) to (0.70,0.36).
            ax, ay, bx, by = 0.44, 0.61, 0.70, 0.36
            pax, pay = x / n - ax, y / n - ay
            bax, bay = bx - ax, by - ay
            t = clamp((pax * bax + pay * bay) / (bax * bax + bay * bay))
            qx, qy = pax - bax * t, pay - bay * t
            seg = math.hypot(qx, qy)
            if seg < 0.011 and t > 0.04:
                a = clamp((0.011 - seg) / 0.007)
                col = mix(col, (245, 222, 255), a * 0.9)
            o = (y * n + x) * 4
            buf[o:o + 4] = bytes((int(clamp(col[0] / 255.0) * 255),
                                  int(clamp(col[1] / 255.0) * 255),
                                  int(clamp(col[2] / 255.0) * 255), int(edge * 255)))
    # Box-filter downsample from supersampled RGBA.
    out = bytearray(size * size * 4)
    for y in range(size):
        for x in range(size):
            r = g = b = a = 0
            for yy in range(ss):
                for xx in range(ss):
                    o = ((y * ss + yy) * n + (x * ss + xx)) * 4
                    r += buf[o]
                    g += buf[o + 1]
                    b += buf[o + 2]
                    a += buf[o + 3]
            o = (y * size + x) * 4
            out[o:o + 4] = bytes((r // (ss * ss), g // (ss * ss), b // (ss * ss), a // (ss * ss)))
    return bytes(out)


def main():
    pngs = {}
    for s in SIZES:
        pngs[s] = png_bytes(s, s, render(s))
        with open(os.path.join(OUT, f"icon-{s}.png"), "wb") as f:
            f.write(pngs[s])
    with open(os.path.join(OUT, "icon.png"), "wb") as f:
        f.write(pngs[512])
    # PNG-compressed ICO entries (supported by Windows Vista+ and Tauri).
    entries = [16, 24, 32, 48, 64, 128, 256]
    header = struct.pack("<HHH", 0, 1, len(entries))
    directory = b""
    payload = b""
    offset = 6 + 16 * len(entries)
    for s in entries:
        data = pngs[s]
        directory += struct.pack("<BBBBHHII", s if s < 256 else 0, s if s < 256 else 0,
                                 0, 0, 1, 32, len(data), offset + len(payload))
        payload += data
    with open(os.path.join(OUT, "icon.ico"), "wb") as f:
        f.write(header + directory + payload)
    print("wrote", ", ".join(f"icon-{s}.png" for s in SIZES), "and icon.ico")


if __name__ == "__main__":
    main()
