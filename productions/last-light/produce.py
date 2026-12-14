"""Audio, timed captions and delivery QA. All scene pixels come from the Rust renderer."""
import argparse
import asyncio
import array
import hashlib
import json
import math
from pathlib import Path
import random
import subprocess
import wave

ROOT = Path(__file__).resolve().parent


def run(args):
    return subprocess.check_output([str(a) for a in args], text=True)


def duration(path):
    return float(json.loads(run(['ffprobe', '-v', 'error', '-show_entries', 'format=duration', '-of', 'json', path]))['format']['duration'])


async def voice():
    import edge_tts
    story = json.loads((ROOT / 'story.json').read_text())
    folder = ROOT / 'voice'
    folder.mkdir(exist_ok=True)
    lines, pieces, cursor = [], [], 0.0
    for i, beat in enumerate(story['beats']):
        mp3 = folder / f'line-{i:02}.mp3'
        metadata = folder / f'line-{i:02}.json'
        if not mp3.exists() or not metadata.exists():
            words = []
            print(f'Voicing {i + 1}: {beat["line"]}', flush=True)
            speaker = edge_tts.Communicate(beat['line'], story['voice']['id'], rate='+5%', boundary='WordBoundary')
            with mp3.open('wb') as audio:
                async for chunk in speaker.stream():
                    if chunk['type'] == 'audio':
                        audio.write(chunk['data'])
                    elif chunk['type'] == 'WordBoundary':
                        words.append({'word': chunk['text'], 'start': chunk['offset'] / 1e7,
                                      'end': (chunk['offset'] + chunk['duration']) / 1e7})
            assert words and mp3.stat().st_size > 1000, 'Speech provider returned no usable timed audio'
            metadata.write_text(json.dumps(words, indent=2))
        words = json.loads(metadata.read_text())
        seconds = duration(mp3)
        wav = folder / f'line-{i:02}.wav'
        run(['ffmpeg', '-v', 'error', '-y', '-i', mp3, '-ar', '24000', '-ac', '1', wav])
        with wave.open(str(wav)) as src:
            samples = src.readframes(src.getnframes())
        pause = beat['pause']
        # Quantize the whole shot, never speech samples, to the 30 fps delivery timeline.
        shot_seconds = math.ceil((len(samples) / 48000 + pause) * 30) / 30
        padding = round(shot_seconds * 24000) - len(samples) // 2
        pieces.append(samples + bytes(padding * 2))
        lines.append({'index': i, 'text': beat['line'], 'start': cursor, 'end': cursor + seconds,
                      'cut': cursor + shot_seconds, 'delivery': 'voiceover',
                      'timingSource': 'edge-word-boundaries',
                      'words': [{**w, 'start': w['start'] + cursor, 'end': w['end'] + cursor} for w in words]})
        cursor += shot_seconds
    with wave.open(str(folder / 'voice.wav'), 'wb') as dst:
        dst.setparams((1, 2, 24000, 0, 'NONE', 'not compressed'))
        dst.writeframes(b''.join(pieces))
    run(['ffmpeg', '-v', 'error', '-y', '-i', folder / 'voice.wav', '-c:a', 'libmp3lame', '-q:a', '2', folder / 'voice.mp3'])
    (folder / 'timing.json').write_text(json.dumps({'duration': cursor, 'lines': lines}, indent=2))
    assert len(lines) == len(story['beats']) and all(l['words'] for l in lines)
    print(f'Voice decoded and timed: {cursor:.3f} seconds, {round(cursor * 30)} frames')


def ass_time(value):
    cs = round(value * 100)
    return f'{cs // 360000}:{cs // 6000 % 60:02}:{cs // 100 % 60:02}.{cs % 100:02}'


def captions():
    timing = json.loads((ROOT / 'voice/timing.json').read_text())
    header = '''[Script Info]
ScriptType: v4.00+
PlayResX: 1080
PlayResY: 1920
ScaledBorderAndShadow: yes
[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Caption,DejaVu Sans,62,&H00FFFFFF,&H00FFFFFF,&H00101822,&H80000000,-1,0,0,0,100,100,0,0,1,4,2,2,90,90,300,1
Style: Title,DejaVu Sans,86,&H00E4D5A2,&H00FFFFFF,&H00101822,&H80000000,-1,0,0,0,100,100,2,0,1,3,1,8,70,70,200,1
[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
'''
    events = []
    for line in timing['lines']:
        words = line['words']
        # Display short phrases while highlighting the actual service-timed current word.
        for start in range(0, len(words), 4):
            group = words[start:start + 4]
            for j, current in enumerate(group):
                end = group[j + 1]['start'] if j + 1 < len(group) else current['end'] + 0.08
                text = ' '.join(('\\c&H0078D7FF&' + w['word'] + '\\c&H00FFFFFF&')
                                if k == j else w['word'] for k, w in enumerate(group))
                # ASS override tags must be enclosed separately, not interpreted as literal text.
                text = text.replace('\\c&H0078D7FF&', '{\\c&H0078D7FF&}').replace('\\c&H00FFFFFF&', '{\\c&H00FFFFFF&}')
                events.append(f'Dialogue: 1,{ass_time(current["start"])},{ass_time(end)},Caption,,0,0,0,,{text}')
    events.append('Dialogue: 0,0:00:00.10,0:00:03.40,Title,,0,0,0,,THE LAST LIGHT')
    (ROOT / 'captions.ass').write_text(header + '\n'.join(events) + '\n')


def soundtrack():
    timing = json.loads((ROOT / 'voice/timing.json').read_text())
    seconds = timing['duration']
    sr = 24000
    rng = random.Random(71)
    data = array.array('h')
    cues = [l['start'] for l in timing['lines']]
    for i in range(round(seconds * sr)):
        t = i / sr
        # Quiet original D-minor pad, wind, sparse bell notes and motivated effects.
        envelope = min(t / 2, (seconds - t) / 2, 1)
        pad = sum(math.sin(2 * math.pi * f * t + 0.2 * math.sin(t * 0.3)) for f in [73.416, 110, 146.832]) * 0.012
        wind = (rng.random() * 2 - 1) * 0.006 * (0.6 + 0.4 * math.sin(t * 0.7))
        bell = 0.0
        for cue in [0.2, cues[3] + 0.3, cues[5] + 1.1, cues[7] + 0.2]:
            dt = t - cue
            if 0 <= dt < 3:
                bell += 0.055 * math.exp(-dt * 2) * (math.sin(2 * math.pi * 587.33 * dt) + 0.25 * math.sin(2 * math.pi * 1179.1 * dt))
        steps = 0.0
        if cues[2] <= t < cues[4]:
            step = (t - cues[2]) % 0.52
            if step < 0.1:
                steps = (rng.random() * 2 - 1) * math.exp(-step * 45) * 0.07
        # Electrical buzz collapses into a warmer chime on the repair cue.
        buzz = 0.012 * math.sin(t * 2 * math.pi * 90) if cues[1] + 0.5 < t < cues[1] + 1.4 else 0
        data.append(round(max(-1, min(1, (pad + wind + bell + steps + buzz) * envelope)) * 32767))
    with wave.open(str(ROOT / 'soundtrack.wav'), 'wb') as dst:
        dst.setparams((1, 2, sr, 0, 'NONE', 'not compressed'))
        dst.writeframes(data.tobytes())


def finish(folder):
    folder = Path(folder).resolve()
    timing = json.loads((ROOT / 'voice/timing.json').read_text())
    frames = round(timing['duration'] * 30)
    assert len(list((folder / 'frames').glob('*.png'))) == frames
    captions()
    soundtrack()
    output = folder / 'the-last-light-1080x1920.mp4'
    run(['ffmpeg', '-v', 'error', '-y', '-framerate', '30', '-i', folder / 'frames/%06d.png',
         '-i', ROOT / 'voice/voice.wav', '-i', ROOT / 'soundtrack.wav',
         '-filter_complex', f'[0:v]ass={ROOT / "captions.ass"}[v];[1:a]volume=1.3[voice];[2:a]volume=0.65[music];[voice][music]amix=inputs=2:duration=longest:normalize=0,alimiter=limit=0.94[a]',
         '-map', '[v]', '-map', '[a]', '-c:v', 'libx264', '-preset', 'fast', '-crf', '18',
         '-pix_fmt', 'yuv420p', '-c:a', 'aac', '-b:a', '192k', '-movflags', '+faststart',
         '-frames:v', frames, '-t', timing['duration'], output])
    info = json.loads(run(['ffprobe', '-v', 'error', '-count_frames', '-show_streams', '-show_format', '-of', 'json', output]))
    video = next(s for s in info['streams'] if s['codec_type'] == 'video')
    audio = next(s for s in info['streams'] if s['codec_type'] == 'audio')
    assert (video['width'], video['height'], video['r_frame_rate']) == (1080, 1920, '30/1')
    assert int(video['nb_read_frames']) == frames and float(audio['duration']) > timing['duration'] - 0.2
    run(['ffmpeg', '-v', 'error', '-i', output, '-f', 'null', '-'])
    evidence = {'video': info, 'sha256': hashlib.sha256(output.read_bytes()).hexdigest(),
                'renderer': 'studio-render Rust cinematic CPU rasterizer', 'complete_decode': True,
                'speech_timing': 'Edge word boundaries', 'frames': frames}
    (folder / 'evidence.json').write_text(json.dumps(evidence, indent=2))
    run(['ffmpeg', '-v', 'error', '-y', '-i', output, '-ss', timing['lines'][4]['start'] + 0.8, '-frames:v', '1', folder / 'cover.png'])
    print(output)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('action', choices=['voice', 'finish'])
    parser.add_argument('--output', default=str(ROOT / 'out'))
    args = parser.parse_args()
    if args.action == 'voice':
        asyncio.run(voice())
    else:
        finish(args.output)
