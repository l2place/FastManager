"""Generates the FastManager brand icon set (twin chevron mark).

Run: python scripts/gen_icons.py
Outputs: src-tauri/icons/* and public/icons/*.
"""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
TAURI_ICONS = ROOT / "src-tauri" / "icons"
PUBLIC_ICONS = ROOT / "public" / "icons"
TAURI_ICONS.mkdir(parents=True, exist_ok=True)
PUBLIC_ICONS.mkdir(parents=True, exist_ok=True)

S = 1024
RED = (239, 35, 60)
RED_BRIGHT = (255, 71, 87)
RED_DEEP = (179, 18, 35)


def lerp(a, b, t):
    return tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(3))


def build_master() -> Image.Image:
    # Base: rounded square with vertical dark gradient + top red atmospheric glow.
    bg = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    grad = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    gd = ImageDraw.Draw(grad)
    for y in range(S):
        t = y / (S - 1)
        col = lerp((18, 6, 8), (5, 5, 5), min(1.0, t * 1.15))
        gd.line([(0, y), (S, y)], fill=col + (255,))
    # Radial red glow near the top centre.
    glow = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    gd2 = ImageDraw.Draw(glow)
    gd2.ellipse([(S // 2 - 430, -300), (S // 2 + 430, 380)], fill=(239, 35, 60, 120))
    glow = glow.filter(ImageFilter.GaussianBlur(120))
    grad.alpha_composite(glow)

    mask = Image.new("L", (S, S), 0)
    ImageDraw.Draw(mask).rounded_rectangle([(0, 0), (S - 1, S - 1)], radius=225, fill=255)
    bg.paste(grad, (0, 0), mask)

    # Twin chevrons (speed + download).
    chevrons = [
        [(240, 262), (512, 540), (784, 262), (784, 386), (512, 664), (240, 386)],
        [(240, 506), (512, 784), (784, 506), (784, 630), (512, 908), (240, 630)],
    ]

    # Glow layer behind the mark.
    glow_mark = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    gm = ImageDraw.Draw(glow_mark)
    for poly in chevrons:
        gm.polygon(poly, fill=(239, 35, 60, 190))
    glow_mark = glow_mark.filter(ImageFilter.GaussianBlur(48))
    bg.alpha_composite(glow_mark)

    # Gradient fill for the mark.
    mark_mask = Image.new("L", (S, S), 0)
    mm = ImageDraw.Draw(mark_mask)
    for poly in chevrons:
        mm.polygon(poly, fill=255)
    mark_grad = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    mg = ImageDraw.Draw(mark_grad)
    for y in range(S):
        t = y / (S - 1)
        if t < 0.5:
            col = lerp(RED_BRIGHT, RED, t * 2)
        else:
            col = lerp(RED, RED_DEEP, (t - 0.5) * 2)
        mg.line([(0, y), (S, y)], fill=col + (255,))
    bg.paste(mark_grad, (0, 0), mark_mask)

    # Subtle top highlight on the chevrons.
    highlight = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    hd = ImageDraw.Draw(highlight)
    for poly in chevrons:
        hd.line(poly[:3], fill=(255, 190, 190, 110), width=8)
    highlight = highlight.filter(ImageFilter.GaussianBlur(4))
    highlight.putalpha(Image.composite(highlight.getchannel("A"), Image.new("L", (S, S), 0), mark_mask))
    bg.alpha_composite(highlight)
    return bg


def save_png(img: Image.Image, path: Path, size: int):
    img.resize((size, size), Image.LANCZOS).save(path, "PNG")


def save_ico(master: Image.Image, path: Path):
    import io
    import struct
    sizes = [16, 24, 32, 48, 64, 128, 256]
    blobs = []
    for s in sizes:
        buf = io.BytesIO()
        master.resize((s, s), Image.LANCZOS).save(buf, "PNG")
        blobs.append((s, buf.getvalue()))
    header = struct.pack("<HHH", 0, 1, len(blobs))
    offset = 6 + 16 * len(blobs)
    directory = b""
    data = b""
    for s, blob in blobs:
        dim = 0 if s >= 256 else s
        directory += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(blob), offset)
        data += blob
        offset += len(blob)
    path.write_bytes(header + directory + data)


def save_icns(master: Image.Image, path: Path):
    import struct
    entries = [
        (b"icp4", 16), (b"icp5", 32), (b"ic11", 32), (b"ic12", 64),
        (b"ic07", 128), (b"ic08", 256), (b"ic09", 512),
    ]
    chunks = []
    for code, size in entries:
        import io
        buf = io.BytesIO()
        master.resize((size, size), Image.LANCZOS).save(buf, "PNG")
        data = buf.getvalue()
        chunks.append(code + struct.pack(">I", len(data) + 8) + data)
    body = b"".join(chunks)
    path.write_bytes(b"icns" + struct.pack(">I", len(body) + 8) + body)


def main():
    master = build_master()
    master.save(TAURI_ICONS / "icon.png", "PNG")
    save_png(master, TAURI_ICONS / "32x32.png", 32)
    save_png(master, TAURI_ICONS / "128x128.png", 128)
    save_png(master, TAURI_ICONS / "128x128@2x.png", 256)
    save_png(master, TAURI_ICONS / "Square30x30Logo.png", 30)
    save_png(master, TAURI_ICONS / "Square44x44Logo.png", 44)
    save_png(master, TAURI_ICONS / "Square71x71Logo.png", 71)
    save_png(master, TAURI_ICONS / "Square89x89Logo.png", 89)
    save_png(master, TAURI_ICONS / "Square107x107Logo.png", 107)
    save_png(master, TAURI_ICONS / "Square142x142Logo.png", 142)
    save_png(master, TAURI_ICONS / "Square150x150Logo.png", 150)
    save_png(master, TAURI_ICONS / "Square284x284Logo.png", 284)
    save_png(master, TAURI_ICONS / "Square310x310Logo.png", 310)
    save_png(master, TAURI_ICONS / "StoreLogo.png", 50)
    save_ico(master, TAURI_ICONS / "icon.ico")
    save_icns(master, TAURI_ICONS / "icon.icns")
    save_png(master, PUBLIC_ICONS / "icon-192.png", 192)
    save_png(master, PUBLIC_ICONS / "icon-512.png", 512)
    save_png(master, PUBLIC_ICONS / "favicon.png", 64)
    for browser in ("chrome", "firefox"):
        ext_dir = ROOT / "browser-extension" / browser / "icons"
        ext_dir.mkdir(parents=True, exist_ok=True)
        for size in (16, 32, 48, 128):
            save_png(master, ext_dir / f"icon{size}.png", size)
    print("icons written")


if __name__ == "__main__":
    main()
