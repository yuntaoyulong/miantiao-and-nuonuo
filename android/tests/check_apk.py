"""Verify the packaged phone strips against the desktop atlas. Requires Pillow."""
from io import BytesIO
from pathlib import Path
from zipfile import ZipFile

from PIL import Image

dist = Path(__file__).resolve().parents[2] / "dist"
with ZipFile(dist / "PawSprint-Android.apk") as apk, Image.open(dist / "preview/cats.png") as sheet:
    assert apk.testzip() is None
    assets = {p for p in apk.namelist() if p.startswith("assets/")}
    assert assets == {"assets/greeting.png"} | {f"assets/rows/{i}.png" for i in range(44)}
    assert apk.read("assets/greeting.png") == (dist / "preview/greeting.png").read_bytes()
    assert sheet.size == (1024, 128 * 44)
    for i in range(44):
        with Image.open(BytesIO(apk.read(f"assets/rows/{i}.png"))) as strip:
            expected = sheet.crop((0, 128*i, 1024, 128*(i+1)))
            assert strip.mode == "RGBA" and strip.size == expected.size
            assert strip.tobytes() == expected.tobytes(), i
    assert {"classes.dex", "AndroidManifest.xml", "resources.arsc"} <= set(apk.namelist())
    assert not any(name.endswith((".p12", ".jks", ".keystore", ".jpg", ".mp4")) for name in apk.namelist())
print("APK matches all 352 frames of the desktop renderer and the full-size greeting.")
