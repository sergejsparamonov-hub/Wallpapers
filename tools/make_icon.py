#!/usr/bin/env python3
"""Draws the app icon (a small landscape: sky, sun, mountains, sea) and writes res/app.ico.
Pure stdlib: ICO with 32-bit BMP entries 16/24/32/48/64 and a PNG entry 256."""
import math, struct, sys, zlib

def pixel(x, y, n):
    """RGBA of the icon at pixel (x, y) for size n (anti-aliased by 4x4 supersampling)."""
    acc = [0, 0, 0, 0]
    for sy in range(4):
        for sx in range(4):
            u = (x + (sx + 0.5) / 4) / n
            v = (y + (sy + 0.5) / 4) / n
            c = sample(u, v)
            for i in range(4):
                acc[i] += c[i]
    return tuple(int(a / 16) for a in acc)

def sample(u, v):
    # rounded square
    r = 0.18
    dx = max(abs(u - 0.5) - (0.5 - r), 0)
    dy = max(abs(v - 0.5) - (0.5 - r), 0)
    if dx * dx + dy * dy > r * r:
        return (0, 0, 0, 0)
    # sky gradient
    t = v / 0.62
    col = (int(255 * (0.20 + 0.6 * t)), int(255 * (0.45 + 0.3 * t)), int(255 * (0.85 - 0.1 * t)))
    # sun
    if (u - 0.68) ** 2 + (v - 0.30) ** 2 < 0.13 ** 2:
        col = (255, 205, 70)
    # mountains
    m1 = 0.62 - 0.38 * max(0, 1 - abs(u - 0.33) / 0.33)
    m2 = 0.62 - 0.26 * max(0, 1 - abs(u - 0.72) / 0.30)
    if v > m2:
        col = (70, 110, 95)
    if v > m1:
        col = (45, 85, 80)
        if v < m1 + 0.06 and abs(u - 0.33) < 0.07:
            col = (240, 245, 250)
    # sea
    if v > 0.62:
        k = (v - 0.62) / 0.38
        col = (int(30 + 20 * k), int(110 - 40 * k), int(170 - 50 * k))
        if abs(math.sin(u * 40 + v * 12)) > 0.97 and v < 0.85:
            col = (170, 215, 240)
    return (*col, 255)

def bmp_entry(n):
    rows = []
    for y in range(n - 1, -1, -1):  # bottom-up
        row = bytearray()
        for x in range(n):
            r, g, b, a = pixel(x, y, n)
            row += bytes((b, g, r, a))
        rows.append(bytes(row))
    xor = b"".join(rows)
    mask_row = ((n + 31) // 32) * 4
    andmask = bytes(mask_row * n)
    hdr = struct.pack("<IiiHHIIiiII", 40, n, n * 2, 1, 32, 0, len(xor) + len(andmask), 0, 0, 0, 0)
    return hdr + xor + andmask

def png_entry(n):
    raw = b""
    for y in range(n):
        raw += b"\x00" + b"".join(bytes(pixel(x, y, n)) for x in range(n))
    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", n, n, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))

def main(out):
    sizes = [16, 24, 32, 48, 64, 256]
    blobs = [png_entry(s) if s == 256 else bmp_entry(s) for s in sizes]
    head = struct.pack("<HHH", 0, 1, len(sizes))
    off = 6 + 16 * len(sizes)
    dirs = b""
    for s, b in zip(sizes, blobs):
        dirs += struct.pack("<BBBBHHII", s % 256, s % 256, 0, 0, 1, 32, len(b), off)
        off += len(b)
    with open(out, "wb") as f:
        f.write(head + dirs + b"".join(blobs))

if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "res/app.ico")
