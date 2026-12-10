import importlib.util
import pathlib
import tempfile
import subprocess
import json
import sys
spec = importlib.util.spec_from_file_location('worker', pathlib.Path(__file__).with_name('downloader.py'))
worker = importlib.util.module_from_spec(spec)
spec.loader.exec_module(worker)
assert worker.valid_url('https://www.youtube.com/watch?v=test')
assert worker.valid_url('https://vm.tiktok.com/test')
assert worker.valid_url('https://www.facebook.com/reel/123456789')
assert worker.valid_url('https://fb.watch/abc123/')
for value in ['file:///etc/passwd', 'https://youtube.com.evil.test/watch', 'https://evil.test/youtube.com', 'https://user@youtube.com/watch', 'http://youtube.com/watch', '--exec=bad']:
    assert not worker.valid_url(value), value
result = subprocess.run([sys.executable, str(pathlib.Path(__file__).with_name('downloader.py')), 'https://evil.test/', tempfile.gettempdir(), 'MP4'], capture_output=True, text=True)
assert result.returncode == 1
assert json.loads(result.stdout)['kind'] == 'error'
import yt_dlp
root = pathlib.Path(tempfile.mkdtemp(prefix='adzim-download-test-'))
source = root/'fixture.mp4'
subprocess.run(['/opt/homebrew/bin/ffmpeg','-v','error','-f','lavfi','-i','color=c=blue:s=160x90:d=1','-f','lavfi','-i','sine=frequency=440:duration=1','-c:v','libx264','-c:a','aac','-shortest',str(source)],check=True)
for audio in (False, True):
    folder = root/('audio' if audio else 'video'); folder.mkdir()
    opts = worker.options(str(folder), audio)
    opts.update(enable_file_urls=True, quiet=True)
    with yt_dlp.YoutubeDL(opts) as ydl:
        assert ydl.download([source.as_uri()]) == 0
    ext = 'mp3' if audio else 'mp4'
    outputs = list(folder.glob('*.'+ext))
    assert len(outputs) == 1, list(folder.iterdir())
    probe = subprocess.check_output(['/opt/homebrew/bin/ffprobe','-v','error','-show_entries','format=duration','-of','json',str(outputs[0])],text=True)
    assert float(json.loads(probe)['format']['duration']) > 0.9
print('PASS: supported links, invalid links, structured errors, actual MP4 download and MP3 conversion using existing engine')
