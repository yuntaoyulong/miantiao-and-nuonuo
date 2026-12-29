"""Build a completely offline preview from the companion and cursor atlases."""
import argparse
from base64 import b64encode
from pathlib import Path
from struct import unpack_from

ROOT = Path(__file__).resolve().parents[1]
INPUTS = {
    "GREETING": ("preview/greeting.png", (447, 295)),
    "CATS": ("Linux/Live/cats.png", (8 * 128, 44 * 128)),
    "EVENTS": ("Linux/Live/events.png", (8 * 128, 26 * 128)),
    "GLYPHS": ("preview/glyphs.png", (8 * 128, 26 * 128)),
}


def render(folder):
    template = Path(__file__).with_name("gallery.html").read_text(encoding="utf-8")
    for tag, (name, size) in INPUTS.items():
        data = (folder / name).read_bytes()
        if (len(data) < 24 or not data.startswith(b"\x89PNG\r\n\x1a\n")
                or unpack_from(">II", data, 16) != size):
            raise ValueError(f"{name} must be a {size[0]}×{size[1]} PNG")
        token = f"__{tag}__"
        if template.count(token) != 1:
            raise ValueError(f"Check {token} in gallery.html")
        template = template.replace(token, "data:image/png;base64," + b64encode(data).decode("ascii"))
    return template


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dist", type=Path, default=ROOT / "dist")
    folder = parser.parse_args().dist
    output = folder / "PawSprint.html"
    output.write_text(render(folder), encoding="utf-8")
    print(f"Gallery written to {output} ({output.stat().st_size / 1_048_576:.1f} MiB)")
