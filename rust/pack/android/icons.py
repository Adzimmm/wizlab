"""Makes the icon of the Android app out of the one that the other apps have. icons.py <folder for res>"""
import pathlib, sys
from PIL import Image
here, out = pathlib.Path(__file__).parent, pathlib.Path(sys.argv[1])
icon = Image.open(here / "../icon/icon.png").convert("RGBA")
plate = icon.getpixel((icon.width // 2, icon.height // 8))
for name, k in {"mdpi": 1, "hdpi": 1.5, "xhdpi": 2, "xxhdpi": 3, "xxxhdpi": 4}.items():
    d = out / f"mipmap-{name}"
    d.mkdir(parents=True, exist_ok=True)
    # the phone cuts its own shape out of 108, and only the middle 66 are sure to be seen
    n, s = round(108 * k), round(90 * k)
    c = Image.new("RGBA", (n, n), plate)
    c.alpha_composite(icon.resize((s, s), Image.LANCZOS), ((n - s) // 2, (n - s) // 2))
    c.save(d / "front.png", optimize=True)
d = out / "mipmap-anydpi-v26"
d.mkdir(exist_ok=True)
(d / "icon.xml").write_text('<?xml version="1.0" encoding="utf-8"?>\n<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android"><background android:drawable="@color/plate"/><foreground android:drawable="@mipmap/front"/></adaptive-icon>\n')
(out / "values").mkdir(exist_ok=True)
(out / "values/plate.xml").write_text('<?xml version="1.0" encoding="utf-8"?>\n<resources><color name="plate">#%02x%02x%02x</color></resources>\n' % plate[:3])
