"""Generates the FastManager brand icon set from scripts/logo-source.png.

Run: python scripts/gen_icons.py
Outputs: src-tauri/icons/*, public/icons/* and browser-extension/*/icons/*.
"""
from pathlib import Path
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
TAURI_ICONS = ROOT / "src-tauri" / "icons"
PUBLIC_ICONS = ROOT / "public" / "icons"
SOURCE = ROOT / "scripts" / "logo-source.png"
TAURI_ICONS.mkdir(parents=True, exist_ok=True)
PUBLIC_ICONS.mkdir(parents=True, exist_ok=True)


def load_master() -> Image.Image:
    return Image.open(SOURCE).convert("RGBA")


def save_png(master: Image.Image, path: Path, size: int):
    master.resize((size, size), Image.LANCZOS).save(path, "PNG")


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
    import io
    import struct
    entries = [
        (b"icp4", 16), (b"icp5", 32), (b"icp6", 64), (b"ic11", 32), (b"ic12", 64),
        (b"ic07", 128), (b"ic08", 256), (b"ic09", 512), (b"ic10", 1024),
    ]
    chunks = []
    for code, size in entries:
        buf = io.BytesIO()
        master.resize((size, size), Image.LANCZOS).save(buf, "PNG")
        data = buf.getvalue()
        chunks.append(code + struct.pack(">I", len(data) + 8) + data)
    body = b"".join(chunks)
    path.write_bytes(b"icns" + struct.pack(">I", len(body) + 8) + body)


def main():
    master = load_master()
    save_png(master, TAURI_ICONS / "icon.png", 1024)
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
    save_png(master, PUBLIC_ICONS / "logo-mark.png", 256)
    save_png(master, PUBLIC_ICONS / "icon-192.png", 192)
    save_png(master, PUBLIC_ICONS / "icon-512.png", 512)
    save_png(master, PUBLIC_ICONS / "favicon.png", 64)
    for browser in ("chrome", "firefox"):
        ext_dir = ROOT / "browser-extension" / browser / "icons"
        ext_dir.mkdir(parents=True, exist_ok=True)
        for size in (16, 32, 48, 128):
            save_png(master, ext_dir / f"icon{size}.png", size)
    print("icons written from", SOURCE)


if __name__ == "__main__":
    main()
