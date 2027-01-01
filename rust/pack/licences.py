#!/usr/bin/env python3
"""Writes the licences of everything that is inside WizLab: the libraries, the font and, for Windows and Android, the helpers. `licences.py mac|windows|android`"""
import json, os, re, subprocess, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
WIN, PHONE = sys.argv[1:] == ["windows"], sys.argv[1:] == ["android"]
libs = {}
for target in ("x86_64-pc-windows-gnullvm" if WIN else "aarch64-linux-android" if PHONE else "aarch64-apple-darwin",):
    m = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked", "--offline", "--filter-platform", target], cwd=ROOT, capture_output=True, check=True).stdout)
    used = {n["id"] for n in m["resolve"]["nodes"]}
    for p in m["packages"]:
        if p["id"] in used and p["name"] not in ("wizlab", "wizlab-engine", "wizlab-android"):
            libs[(p["name"], p["version"])] = p

texts, bare = {}, []
for (name, version), p in sorted(libs.items()):
    here = os.path.dirname(p["manifest_path"])
    found = sorted(f for f in os.listdir(here) if re.match(r"(licen[cs]e|copying|copyright|notice|unlicen[cs]e)", f, re.I) and os.path.isfile(os.path.join(here, f)))
    mit = [f for f in found if "mit" in f.lower()]
    if mit and "MIT" in (p["license"] or ""):
        found = mit + [f for f in found if re.match(r"(notice|copyright)", f, re.I)]
    for f in found:
        with open(os.path.join(here, f), encoding="utf8", errors="replace") as o:
            texts.setdefault(o.read().strip(), []).append(f"{name} {version}")
    if not found:
        bare.append(f"{name} {version}")

print("WizLab is made with the libraries and the font below. Thanks to the people who made them.\n")
print("The libraries are used unchanged. Their source is at https://crates.io/crates/<name>.\n")
for (name, version), p in sorted(libs.items()):
    by = ", ".join(re.sub(r" *<.*?>", "", a) for a in p["authors"])
    print(f"{name} {version}: {p['license'] or 'see its text below'}{f' ({by})' if by else ''}")
for t, who in sorted(texts.items(), key=lambda x: x[1][0].lower()):
    print("\n" + "=" * 78 + "\n" + ", ".join(sorted(set(who))) + "\n" + "=" * 78 + "\n\n" + t)
plain = [b for b in bare if "MIT" in (libs[tuple(b.rsplit(" ", 1))]["license"] or "")]
print("\n" + "=" * 78 + "\nUsed under the MIT licence, by the people named above: " + ", ".join(plain) + "\n" + "=" * 78 + """

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.""")
with open(os.path.join(ROOT, "app/assets/fonts/OFL-Inter.txt"), encoding="utf8") as o:
    print("\n" + "=" * 78 + "\nInter, the font\n" + "=" * 78 + "\n\n" + o.read().strip())
with open(os.path.join(ROOT, "app/assets/color-names-licence.txt"), encoding="utf8") as o:
    print("\n" + "=" * 78 + "\ncolor-names, some of the names of colors\n" + "=" * 78 + "\n\n" + o.read().strip())
if WIN:
    with open(os.path.join(ROOT, "vendor/win-x64/ffmpeg-licence.txt"), encoding="utf8") as o:
        print("\n" + "=" * 78 + "\nThe helpers in the folder bin\n" + "=" * 78 + """

WizLab starts these programs; they are not part of it.
FFmpeg (ffmpeg, ffprobe and their libraries): GPL version 3, text below. Source: https://github.com/FFmpeg/FFmpeg, built by https://github.com/BtbN/FFmpeg-Builds
yt-dlp: The Unlicense; its Windows program holds parts under other licences, GPL version 3 or later as a whole. Source: https://github.com/yt-dlp/yt-dlp
gallery-dl: GPL version 2, text at the end; its program holds Python (PSF License), requests (Apache License 2.0), urllib3 and charset-normalizer (MIT), idna (BSD 3-Clause), certifi (MPL 2.0). Source: https://github.com/mikf/gallery-dl
""")
        print(o.read().strip())
if PHONE:
    with open(os.path.join(ROOT, "pack/android/GPL-3.txt"), encoding="utf8") as o:
        print("\n" + "=" * 78 + "\nThe helpers\n" + "=" * 78 + """

WizLab starts these programs; they are not part of it. yt-dlp and gallery-dl come from their makers, the others from youtubedl-android. Their code is unchanged; only what Python makes of it at the first start was added.
FFmpeg (ffmpeg, ffprobe and their libraries): GPL version 3, text below. Source: https://github.com/FFmpeg/FFmpeg
yt-dlp: The Unlicense, with parts under other licences. Source: https://github.com/yt-dlp/yt-dlp
gallery-dl: GPL version 2, text at the end. Source: https://codeberg.org/mikf/gallery-dl
With it: requests (Apache License 2.0), urllib3 and charset-normalizer (MIT), idna (BSD 3-Clause), certifi (MPL 2.0). Source of all: https://pypi.org
Python: PSF License, https://docs.python.org/3/license.html
QuickJS: MIT, https://github.com/quickjs-ng/quickjs
How they were built for Android: https://github.com/JunkFood02/youtubedl-android (GPL version 3), from the packages of https://github.com/termux/termux-packages
""")
        print(o.read().strip())
if WIN or PHONE:
    with open(os.path.join(ROOT, "pack/android/GPL-2.txt"), encoding="utf8") as o:
        print("\n" + "=" * 78 + "\ngallery-dl\n" + "=" * 78 + "\n\n" + o.read().strip())
