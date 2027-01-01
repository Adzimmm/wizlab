"""Gets Python, yt-dlp, ffmpeg and QuickJS for Android, as the project youtubedl-android publishes them, and lays them out for WizLab.
helpers.py <folder to keep downloads in> <folder for the app> <abi>..."""
import hashlib, io, pathlib, shutil, sys, urllib.request, zipfile
BASE = "https://repo1.maven.org/maven2/io/github/junkfood02/youtubedl-android"
V = "0.18.1"
SUMS = {"library": "579b5fb480892b1abc2b218c2089699d52759cc8d7ba256bf876453f0365faef", "ffmpeg": "0a87ffa6cf912b0fe76c1a99b9107f543ee2f247935fae2c71f0822eb7bc5f49"}
keep, app, abis = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]), sys.argv[3:]
keep.mkdir(parents=True, exist_ok=True)


def aar(name):
    f = keep / f"{name}-{V}.aar"
    if not f.exists():
        with urllib.request.urlopen(f"{BASE}/{name}/{V}/{f.name}") as r, open(f.with_suffix(".part"), "wb") as o:
            shutil.copyfileobj(r, o)
        f.with_suffix(".part").rename(f)
    if hashlib.sha256(f.read_bytes()).hexdigest() != SUMS[name]:
        sys.exit(f"{f} is not the file that was expected; delete it and try again")
    return zipfile.ZipFile(f)


lib, ff = aar("library"), aar("ffmpeg")
for abi in abis:
    out = app / abi
    (out / "lib").mkdir(parents=True, exist_ok=True)
    (out / "assets").mkdir(exist_ok=True)
    # programs: Android only starts what lies among the libraries of an app
    for z, names in ((lib, {"python": "python", "qjs": "qjs"}), (ff, {"ffmpeg": "ffmpeg", "ffprobe": "ffprobe"})):
        for n in names:
            (out / "lib" / f"lib{n}.so").write_bytes(z.read(f"jni/{abi}/lib{n}.so"))
    links = []
    with zipfile.ZipFile(out / "assets/tools.zip", "w", zipfile.ZIP_DEFLATED, compresslevel=9) as to:
        for where, z, n in (("python", lib, "python"), ("ffmpeg", ff, "ffmpeg")):
            inner = zipfile.ZipFile(io.BytesIO(z.read(f"jni/{abi}/lib{n}.zip.so")))
            for i in inner.infolist():
                p = f"{where}/{i.filename}"
                if ".." in p.split("/") or i.is_dir():
                    continue
                if i.external_attr >> 28 == 0xA:
                    links.append(f"{p}\t{inner.read(i).decode()}")
                else:
                    to.writestr(zipfile.ZipInfo(p, (2026, 1, 1, 0, 0, 0)), inner.read(i), zipfile.ZIP_DEFLATED)
        to.writestr(zipfile.ZipInfo("yt-dlp", (2026, 1, 1, 0, 0, 0)), lib.read("res/raw/ytdlp"), zipfile.ZIP_STORED)
    (out / "assets/links.txt").write_text("\n".join(links) + "\n")
