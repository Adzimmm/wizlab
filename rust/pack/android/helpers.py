"""Gets Python, yt-dlp, ffmpeg and QuickJS for Android, as the project youtubedl-android publishes them, and lays them out for WizLab.
helpers.py <folder to keep downloads in> <folder for the app> <abi>..."""
import hashlib, io, pathlib, shutil, subprocess, sys, tempfile, urllib.request, zipfile
BASE = "https://repo1.maven.org/maven2/io/github/junkfood02/youtubedl-android"
V = "0.18.1"
SUMS = {"library": "579b5fb480892b1abc2b218c2089699d52759cc8d7ba256bf876453f0365faef", "ffmpeg": "0a87ffa6cf912b0fe76c1a99b9107f543ee2f247935fae2c71f0822eb7bc5f49"}
# the newest of its own project, because sites change faster than the other one is published
YT, YT_SUM = "2026.12.12", "64dc23fcd1838b1c085d20b4e60c63add7d8847f93348f58f28dc91ddf9a07cf"
# gallery-dl, for pictures, and what it is built on, from PyPI
WHEELS = [
    ("6d/39/5eec3296860b94ac20bb8ed807725b88f6adfab3f343df592afd975f5f86/certifi-2026.11.20-py3-none-any.whl", "7422df25243767b9877031a2248cb14d09ddac9beee846f4cef3d5c9191d488f"),
    ("d2/0d/07ab8eb9b7015274353eac2add4067bde1ab1b51912bbae505392905eedd/charset_normalizer-3.5.3-py3-none-any.whl", "96e268b0cbda016ac519513294fcd17032264085b600abaac58b93049477e132"),
    ("30/a7/caf58945e4b58d65a2e1600a58874c054186ed409c4ea39de423a0862dcb/idna-3.22-py3-none-any.whl", "31a31af1332d71003834bba75d6ace36b5c68932a27e803d745d3fb0e78988e4"),
    ("a0/f4/c67b0b3f1b9245e8d266f0f112c500d50e5b4e83cb6f3b71b6528104182a/requests-2.34.2-py3-none-any.whl", "2a0d60c172f83ac6ab31e4554906c0f3b3588d37b5cb939b1c061f4907e278e0"),
    ("2a/6c/4df62db7d535c9b55abf7dfc92f86f15234eb82f7f45ce9ffc2be9f70743/urllib3-2.8.1-py3-none-any.whl", "12e17a1ecf5a4b92c85b50e43c624b039033bf0ffadb98f77cd8e53fa57b0435"),
    ("c4/df/eff64daee42cf54a4227942410e36123fd9f1facca3b9b21dbc3508fafd5/gallery_dl-1.32.23-py3-none-any.whl", "f21e8e5f821e631f5c0e4a38fb33603ce5c00a7cb7ff16866327296133eeac8c"),
]
keep, app, abis = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]), sys.argv[3:]
keep.mkdir(parents=True, exist_ok=True)


def get(f, url, want):
    part = f.with_name(f.name + ".part")
    if not f.exists():
        with urllib.request.urlopen(url) as r, open(part, "wb") as o:
            shutil.copyfileobj(r, o)
        part.rename(f)
    if hashlib.sha256(f.read_bytes()).hexdigest() != want:
        sys.exit(f"{f} is not the file that was expected; delete it and try again")
    return f


def aar(name):
    f = f"{name}-{V}.aar"
    return zipfile.ZipFile(get(keep / f, f"{BASE}/{name}/{V}/{f}", SUMS[name]))


DAY = (2026, 1, 1, 0, 0, 0)


def translated(files):
    """The same files, and what Python makes of them at the first start, which takes a phone a long time. Needs the Python of the phone, 3.12."""
    py = shutil.which("python3.12")
    if not py:
        print("python3.12 is not here: the first download after an installation will be slow")
        return files
    with tempfile.TemporaryDirectory() as d:
        for n, b in files.items():
            if n.endswith(".py"):
                f = pathlib.Path(d, n)
                f.parent.mkdir(parents=True, exist_ok=True)
                f.write_bytes(b)
        # some files of Python's own tests are wrong on purpose, so its word about that does not count
        subprocess.run([py, "-I", "-m", "compileall", "-q", "-j0", "--invalidation-mode", "unchecked-hash", "-s", d, d], stdout=subprocess.DEVNULL)
        new = {f.relative_to(d).as_posix(): f.read_bytes() for f in sorted(pathlib.Path(d).rglob("*.pyc"))}
    return {**files, **new}


def program(files):
    whole = io.BytesIO()
    with zipfile.ZipFile(whole, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as to:
        for n, b in translated(files).items():
            to.writestr(zipfile.ZipInfo(n, DAY), b, zipfile.ZIP_DEFLATED)
    return whole.getvalue()


def ytdlp():
    z = zipfile.ZipFile(get(keep / f"yt-dlp-{YT}", f"https://github.com/yt-dlp/yt-dlp/releases/download/{YT}/yt-dlp", YT_SUM))
    return program({n: z.read(n) for n in z.namelist() if not n.endswith("/")})


def gallery():
    """One file that Python can start, like the one of yt-dlp."""
    files = {"__main__.py": b"import sys\nfrom gallery_dl import main\nsys.exit(main())\n"}
    for path, want in WHEELS:
        z = zipfile.ZipFile(get(keep / path.split("/")[-1], f"https://files.pythonhosted.org/packages/{path}", want))
        files |= {n: z.read(n) for n in z.namelist() if ".data/" not in n and not n.endswith("/")}
    return program(files)


lib, ff = aar("library"), aar("ffmpeg")
yt, gal = ytdlp(), gallery()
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
            files = {}
            for i in inner.infolist():
                p = f"{where}/{i.filename}"
                if ".." in p.split("/") or i.is_dir():
                    continue
                if i.external_attr >> 28 == 0xA:
                    links.append(f"{p}\t{inner.read(i).decode()}")
                else:
                    files[p] = inner.read(i)
            for p, b in (translated(files) if where == "python" else files).items():
                to.writestr(zipfile.ZipInfo(p, DAY), b, zipfile.ZIP_DEFLATED)
        to.writestr(zipfile.ZipInfo("yt-dlp", DAY), yt, zipfile.ZIP_STORED)
        to.writestr(zipfile.ZipInfo("gallery-dl", DAY), gal, zipfile.ZIP_STORED)
    (out / "assets/links.txt").write_text("\n".join(links) + "\n")
