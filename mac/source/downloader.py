import json
import os
import sys
import re
from pathlib import Path
from urllib.parse import urlparse
from urllib.request import Request, HTTPRedirectHandler, build_opener

def emit(kind, **values):
    print(json.dumps(dict(kind=kind, **values)), flush=True)

def valid_url(value):
    parsed = urlparse(value)
    host = (parsed.hostname or '').lower()
    return parsed.scheme == 'https' and any(host == h or host.endswith('.' + h) for h in ('youtube.com', 'youtu.be', 'tiktok.com', 'facebook.com', 'fb.watch', 'pinterest.com', 'pin.it')) and not parsed.username

def normalize_url(value):
    # Accept TikTok's copied share text as well as a plain link.
    match = re.search(r'https://[^\s<>"\u201c\u201d]+', value.strip())
    return match.group(0).rstrip('.,);') if match else value.strip()

def is_pinterest(value):
    host = (urlparse(value).hostname or '').lower()
    return any(host == h or host.endswith('.' + h) for h in ('pinterest.com', 'pin.it'))

def pinterest_pin(value):
    if not is_pinterest(value):
        return value
    if (urlparse(value).hostname or '').lower() == 'pin.it':
        class PinterestRedirect(HTTPRedirectHandler):
            def redirect_request(self, req, fp, code, msg, headers, newurl):
                if not valid_url(newurl) or not is_pinterest(newurl):
                    raise ValueError('The Pinterest short link redirected outside Pinterest.')
                return super().redirect_request(req, fp, code, msg, headers, newurl)
        with build_opener(PinterestRedirect()).open(Request(value, headers={'User-Agent': 'Mozilla/5.0'}), timeout=25) as response:
            value = response.url
    parsed = urlparse(value)
    match = re.fullmatch(r'/pin/(?:[\w-]+--)?(\d+)/?', parsed.path)
    if not valid_url(value) or not is_pinterest(value) or not match:
        raise ValueError('Paste a link to one Pinterest video Pin, not a board or profile.')
    return 'https://www.pinterest.com/pin/' + match.group(1) + '/'

def friendly_error(message):
    value = message.lower()
    if any(x in value for x in ('login required', 'log in', 'requiring login', 'private video', 'friends only')):
        return 'This platform requires access to this video. Open the link in your browser and check that it is public.'
    if any(x in value for x in ('403', '429', 'blocked', 'captcha', 'challenge')):
        return 'This platform blocked this request or limited downloads. Try again later or open the video in your browser.'
    if any(x in value for x in ('no video formats', 'no video could', 'no formats found')):
        return 'This Pin or post has no downloadable video. Image-only Pins are not supported.'
    if any(x in value for x in ('not available', 'unavailable', 'removed', 'not found')):
        return 'This video is unavailable, removed, or restricted in your region.'
    if any(x in value for x in ('timed out', 'resolve', 'network', 'connection')):
        return 'The connection failed. Check your internet connection and try again.'
    return 'Download failed. See the details below for the exact reason.'

VIDEO_FORMATS = ('MP4', 'MOV', 'MKV')
AUDIO_FORMATS = ('MP3', 'WAV')
H264_AAC = 'bestvideo[ext=mp4][vcodec^=avc1]+bestaudio[ext=m4a]/best[ext=mp4]/best'

def options(folder, mode):
    result = {
        'outtmpl': str(Path(folder) / '%(title).80s [%(id)s].%(ext)s'),
        'noplaylist': True,
        'overwrites': False,
        'quiet': True,
        'noprogress': True,
        'socket_timeout': 25,
        'retries': 3,
        'fragment_retries': 3,
        'extractor_retries': 2,
        'windowsfilenames': True,
        'ffmpeg_location': '/opt/homebrew/bin',
        # Lets yt-dlp recognise a file that was already saved in the chosen format.
        'final_ext': mode.lower(),
    }
    if mode == 'MP3':
        result.update(format='bestaudio/best', postprocessors=[{'key': 'FFmpegExtractAudio', 'preferredcodec': 'mp3', 'preferredquality': '192'}])
    elif mode == 'WAV':
        # Uncompressed 16-bit PCM decoded from the best audio stream.
        result.update(format='bestaudio/best', postprocessors=[{'key': 'FFmpegExtractAudio', 'preferredcodec': 'wav'}])
    elif mode == 'MOV':
        # H.264 + AAC fit QuickTime, so the streams are copied into MOV without re-encoding.
        result.update(format=H264_AAC, merge_output_format='mov')
    elif mode == 'MKV':
        # Matroska holds any codec, so it takes the best streams the site offers.
        result.update(format='bestvideo+bestaudio/best', merge_output_format='mkv')
    else:
        result.update(format=H264_AAC, merge_output_format='mp4', postprocessors=[{'key': 'FFmpegVideoConvertor', 'preferedformat': 'mp4'}])
    return result

# Codecs QuickTime and Final Cut open from a MOV file; anything else is converted to H.264/AAC.
MOV_VIDEO = {'h264', 'hevc', 'prores', 'mpeg4', 'mjpeg'}
MOV_AUDIO = {'aac', 'alac', 'mp3', 'ac3', 'eac3', 'pcm_s16le', 'pcm_s16be', 'pcm_s24le', 'pcm_s24be', 'pcm_f32le'}

def container(ydl, target):
    """Save the finished video in the chosen container: copy the streams when they fit, otherwise convert to H.264/AAC."""
    from yt_dlp.postprocessor.ffmpeg import FFmpegPostProcessor, FFmpegPostProcessorError
    from yt_dlp.utils import PostProcessingError, replace_extension

    class Container(FFmpegPostProcessor):
        def codecs(self, path):
            try:
                streams = self.get_metadata_object(path).get('streams') or []
            except (PostProcessingError, ValueError):
                return None
            return {kind: {s.get('codec_name') for s in streams if s.get('codec_type') == kind} for kind in ('video', 'audio')}

        def run(self, info):
            path, source = info['filepath'], info['ext'].lower()
            if source == target:
                return [], info
            output = replace_extension(path, target, source)
            found = self.codecs(path)
            fits = target == 'mkv' or (found is not None and found['video'] <= MOV_VIDEO and found['audio'] <= MOV_AUDIO)
            copied = False
            if fits:
                emit('processing', status='Saving as ' + target.upper() + '…')
                tag = ['-tag:v', 'hvc1'] if target == 'mov' and found and 'hevc' in found['video'] else []
                try:
                    self.run_ffmpeg(path, output, [*self.stream_copy_opts(ext=target), *tag])
                    copied = True
                except FFmpegPostProcessorError:
                    pass
            if not copied:
                emit('processing', status='Converting to ' + target.upper() + '…')
                self.run_ffmpeg(path, output, ['-map', '0:v:0', '-map', '0:a:0?', '-dn', '-sn', '-c:v', 'libx264', '-preset', 'veryfast', '-crf', '18', '-pix_fmt', 'yuv420p', '-c:a', 'aac', '-b:a', '192k'])
            info['filepath'] = output
            info['format'] = info['ext'] = target
            return [path], info

    return Container(ydl)

def main():
    try:
        import yt_dlp
        url, folder, mode = sys.argv[1:4]
        mode = mode.upper()
        if mode not in VIDEO_FORMATS + AUDIO_FORMATS:
            raise ValueError('Choose MP4, MOV or MKV for video, or MP3 or WAV for audio.')
        url = normalize_url(url)
        if not valid_url(url):
            raise ValueError('Use a valid HTTPS YouTube, TikTok, Facebook or Pinterest video link.')
        if not Path(folder).is_dir():
            raise ValueError('Choose an existing download folder.')
        if is_pinterest(url):
            emit('processing', status='Opening your Pinterest Pin…')
            url = pinterest_pin(url)
        os.environ['PATH'] = '/opt/homebrew/bin:/usr/local/bin:' + os.environ.get('PATH', '')
        def progress(d):
            if d['status'] == 'downloading':
                total = d.get('total_bytes') or d.get('total_bytes_estimate') or 0
                emit('progress', value=min(1, d.get('downloaded_bytes', 0) / total) if total else 0, status='Downloading media…')
            elif d['status'] == 'finished':
                emit('processing', status='Preparing your file…')
        class Logger:
            def debug(self, msg): pass
            def warning(self, msg): emit('detail', message=msg)
            def error(self, msg): emit('detail', message=msg)
        opts = options(folder, mode)
        opts.update(progress_hooks=[progress], logger=Logger())
        emit('engine', message='yt-dlp ' + yt_dlp.version.__version__)
        hostname = (urlparse(url).hostname or '').lower()
        is_tiktok = hostname.endswith('tiktok.com')
        is_facebook = hostname == 'facebook.com' or hostname.endswith('.facebook.com') or hostname == 'fb.watch'
        if (is_tiktok or is_facebook or is_pinterest(url)) and mode not in AUDIO_FORMATS:
            # TikTok usually supplies a single video with audio, not separate streams.
            opts['format'] = 'best[ext=mp4]/best'
        def fetch(opts):
            with yt_dlp.YoutubeDL(opts) as ydl:
                if mode in ('MOV', 'MKV'):
                    ydl.add_post_processor(container(ydl, mode.lower()), when='post_process')
                return ydl.download([url])
        try:
            result = fetch(opts)
        except yt_dlp.utils.DownloadError as exc:
            if 'requested format' not in str(exc).lower():
                raise
            emit('processing', status='Trying another available media format…')
            opts['format'] = 'best/bestvideo+bestaudio'
            if mode == 'MOV':
                # Merge any codec safely first; the container step then copies or converts it to MOV.
                opts['merge_output_format'] = 'mkv'
            result = fetch(opts)
        if result:
            raise RuntimeError('The download could not be completed.')
        emit('success', status='Done. Your file is ready.')
    except Exception as exc:
        emit('error', message=friendly_error(str(exc)) + '\n\n' + str(exc))
        sys.exit(1)

if __name__ == '__main__':
    main()
