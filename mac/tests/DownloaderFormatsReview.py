"""Offline check of WizLab's downloader formats: runs the real yt-dlp pipeline
(options + post-processors) on locally generated media through file:// URLs."""
import importlib.util
import json
import subprocess
import sys
from pathlib import Path

source, work = Path(sys.argv[1]), Path(sys.argv[2])
spec = importlib.util.spec_from_file_location('downloader', source)
d = importlib.util.module_from_spec(spec)
spec.loader.exec_module(d)
import yt_dlp

FF, FP = '/opt/homebrew/bin/ffmpeg', '/opt/homebrew/bin/ffprobe'

def make(name, codec_args):
    path = work / name
    subprocess.run([FF, '-hide_banner', '-loglevel', 'error', '-y',
                    '-f', 'lavfi', '-i', 'testsrc=size=320x240:rate=25:duration=2',
                    '-f', 'lavfi', '-i', 'sine=frequency=440:duration=2',
                    *codec_args, '-shortest', str(path)], check=True)
    return path

def probe(path):
    out = subprocess.run([FP, '-v', 'error', '-show_entries', 'stream=codec_type,codec_name,codec_tag_string',
                          '-show_entries', 'format=format_name', '-of', 'json', str(path)],
                         capture_output=True, text=True, check=True)
    data = json.loads(out.stdout)
    return data['format']['format_name'], {(s['codec_type'], s['codec_name']) for s in data['streams']}, {s.get('codec_tag_string') for s in data['streams'] if s['codec_type'] == 'video'}

sources = {
    'h264': make('h264.mp4', ['-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-c:a', 'aac']),
    'hevc': make('hevc.mp4', ['-c:v', 'libx265', '-tag:v', 'hev1', '-pix_fmt', 'yuv420p', '-c:a', 'aac']) if b'libx265' in subprocess.run([FF, '-hide_banner', '-encoders'], capture_output=True).stdout else None,
    'vp9': make('vp9.webm', ['-c:v', 'libvpx-vp9', '-deadline', 'realtime', '-c:a', 'libopus']),
}
expect = {
    # mode: (format_name contains, allowed video codecs, allowed audio codecs)
    'MP4': ('mp4', {'h264', 'hevc'}, {'aac'}),
    'MOV': ('mov', {'h264', 'hevc'}, {'aac'}),
    'MKV': ('matroska', None, None),
    'MP3': ('mp3', set(), {'mp3'}),
    'WAV': ('wav', set(), {'pcm_s16le'}),
}
failures = 0
for name, media in sources.items():
    if media is None:
        print(f'SKIP {name}: libx265 not available')
        continue
    for mode, (container, videos, audios) in expect.items():
        folder = work / f'{mode}-{name}'
        folder.mkdir()
        opts = d.options(str(folder), mode)
        opts.update(enable_file_urls=True, logger=None, quiet=True)
        with yt_dlp.YoutubeDL(opts) as ydl:
            if mode in ('MOV', 'MKV'):
                ydl.add_post_processor(d.container(ydl, mode.lower()), when='post_process')
            code = ydl.download([media.as_uri()])
        files = sorted(folder.iterdir())
        ok = code == 0 and len(files) == 1 and files[0].suffix == '.' + mode.lower()
        detail = [f.name for f in files]
        if ok:
            fmt, streams, tags = probe(files[0])
            got_v = {c for t, c in streams if t == 'video'}
            got_a = {c for t, c in streams if t == 'audio'}
            ok = container in fmt and (videos is None or got_v <= videos) and (audios is None or got_a <= audios) and got_a
            if mode in ('MP4', 'MOV', 'MKV'):
                ok = ok and bool(got_v)
            if mode == 'MOV' and 'hevc' in got_v:
                ok = ok and tags == {'hvc1'}
            if mode == 'MKV' and name == 'vp9':
                ok = ok and got_v == {'vp9'} and got_a == {'opus'}   # copied, not re-encoded
            if mode == 'MOV' and name == 'h264':
                ok = ok and got_v == {'h264'}
            detail = f'{files[0].name} {fmt} {sorted(streams)} tags={sorted(t for t in tags if t)}'
        print(('PASS' if ok else 'FAIL'), mode, 'from', name, '->', detail)
        failures += not ok

# A second MOV run of the same source must reuse the saved file instead of downloading again.
folder = work / 'MOV-h264'
before = {p.name: p.stat().st_mtime_ns for p in folder.iterdir()}
opts = d.options(str(folder), 'MOV')
opts.update(enable_file_urls=True, quiet=True)
with yt_dlp.YoutubeDL(opts) as ydl:
    ydl.add_post_processor(d.container(ydl, 'mov'), when='post_process')
    code = ydl.download([sources['h264'].as_uri()])
after = {p.name: p.stat().st_mtime_ns for p in folder.iterdir()}
ok = code == 0 and before == after
print(('PASS' if ok else 'FAIL'), 'MOV repeat keeps the existing file', after)
failures += not ok

print('ALL DOWNLOADER FORMAT CHECKS PASSED' if not failures else f'{failures} CHECK(S) FAILED')
sys.exit(1 if failures else 0)
