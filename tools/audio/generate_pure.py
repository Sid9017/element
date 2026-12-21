#!/usr/bin/env python3
"""
Generate 8 whisper-soft, elusive ("若有若无"), ZERO-STRINGS & ZERO-WINDS
Chapter 1 ("原石静环 · 初醒") BGMs with Google Lyria 4 (48 kHz stereo).
"""
import base64
import concurrent.futures
import json
import os
import sys
import time
import urllib.error
import urllib.request

BASE_DIR = os.path.dirname(os.path.abspath(__file__))
RAW_DIR = os.path.join(BASE_DIR, "raw")
os.makedirs(RAW_DIR, exist_ok=True)

API_URL = "https://generativelanguage.googleapis.com/v1beta/interactions"
API_KEY = os.environ["GEMINI_API_KEY"]
MODEL = "lyria-4"

PURE_WHISPER_RULES = (
    "STRICTLY NO bowed strings (NO violin, NO viola, NO cello, NO string section) "
    "AND STRICTLY NO wind or brass instruments (NO flute, NO whistle, NO bamboo flute, NO ocarina, NO clarinet, NO oboe, NO English horn, NO woodwinds, NO brass). "
    "Ultra-gentle, whisper-soft, pianissimo (pp) ambient exploration background music designed to float barely-there "
    "underneath game sound effects like quiet morning mist. "
    "Very sparse, fleeting, understated notes drifting in and out of generous open silence—never heavy, never loud, "
    "no dramatic build-up, no climax, no strong melody. "
    "Strictly instrumental (only optional soft wordless hums where specified), zero lyrics, zero words, zero drums, zero rhythmic beats, zero electronic synthesizers. "
    "Authentic close-mic live acoustic room recording with warm natural hall reverberation. "
    "Maintain a completely steady, even, quiet, meditative energy from beginning to end so it can loop seamlessly forever. "
    "Duration around 80 to 90 seconds."
)

TRACKS = [
    {
        "id": 1,
        "slug": "01_dew_felt_piano_bowls",
        "prompt": (
            "Whisper-soft Breath-of-the-Wild style minimalist ambient meadow BGM in D Lydian, very slow ~54 BPM, 4/4 rubato. "
            "Purely an intimate close-mic felted upright piano with soft muted hammer thumps playing widely spaced single notes and sparse open chords "
            "amid long breathing silences, resting over faint slowly beating bronze singing bowl overtones and subtle morning dew water droplets echoing in a mossy stone basin. "
            + PURE_WHISPER_RULES
        ),
    },
    {
        "id": 2,
        "slug": "02_druidic_hushed_choir_bowls",
        "prompt": (
            "Barely-there, sacred Druidic forest mist ambient BGM in G Lydian and E Dorian, ultra-slow 3/4, ~52 BPM. "
            "Purely a soft, hushed floating cloud of distant wordless female vocal hums (quiet 'mm' and 'oo' air, zero lyrics), "
            "warm slowly beating Tibetan bronze singing bowls, very rare single muted felted upright piano notes, and gentle meadow breeze rustling tall grass. "
            + PURE_WHISPER_RULES
        ),
    },
    {
        "id": 3,
        "slug": "03_still_ring_celtic_harp_piano",
        "prompt": (
            "Hushed, ultra-spacious ambient sanctuary BGM for an ancient dry-stacked stone circle in B minor warming into D major 9, ~54 BPM. "
            "Purely feather-light plucked acoustic Celtic lever harp harmonics and widely spaced muted felted upright piano chords with generous open silence, "
            "supported by faint bronze singing bowl resonance, tranquil valley morning air, and occasional soft resonant water drips on hollow cedar wood. "
            + PURE_WHISPER_RULES
        ),
    },
    {
        "id": 4,
        "slug": "04_sunlit_glade_kalimba_piano",
        "prompt": (
            "Feather-light, luminous woodland morning ambience BGM in A major and A Lydian, gentle floating 6/8, ~56 BPM. "
            "Purely delicate, sparse organic hollow-gourd wooden kalimba dewdrop notes and soft muted felted upright piano droplets "
            "drifting over faint sunlit forest breeze and very distant, peaceful morning woodland birdsong. "
            + PURE_WHISPER_RULES
        ),
    },
    {
        "id": 5,
        "slug": "05_monolith_stone_chimes_bowls",
        "prompt": (
            "Quiet, mystical Druidic standing-stone temple ambient BGM in D Dorian, floating free-time 5/4, ~50 BPM. "
            "Purely deep resonant bronze and crystal singing bowls, soft carved-stone lithophone chimes, whisper-quiet distant wordless vocal hum mist (zero lyrics), "
            "sparse low felted upright piano tones, and gentle natural mountain air around ancient moss-covered stones. "
            + PURE_WHISPER_RULES
        ),
    },
    {
        "id": 6,
        "slug": "06_mossy_brook_harp_celesta",
        "prompt": (
            "Whisper-quiet, meditative shallow-creek ambient BGM in F-sharp Dorian and A major 9, slow 4/4, ~56 BPM. "
            "Very soft, gentle natural stream water trickling quietly over smooth river pebbles, accompanied purely by sparse muted Celtic harp plucks, "
            "delicate whisper-soft glassy celesta bell droplets, and widely spaced muted felted piano chords. "
            + PURE_WHISPER_RULES
        ),
    },
    {
        "id": 7,
        "slug": "07_canopy_handpan_choir_breeze",
        "prompt": (
            "Barely-there, sacred sunlit forest canopy ambient BGM in G major and G Lydian, very slow 3/4, ~52 BPM. "
            "Purely ultra-soft, unhurried resonant steel handpan harmonics played whisper-quietly with no steady beat, "
            "blended with a hushed distant wordless choir hum (zero lyrics), rare muted felt piano notes, soft pine-canopy breeze swells, and a faint distant morning bird. "
            + PURE_WHISPER_RULES
        ),
    },
    {
        "id": 8,
        "slug": "08_cliff_mist_lute_harp_bowls",
        "prompt": (
            "Elusive, expansive misty mountain-cliff overlook ambient BGM in E Lydian, ultra-slow 4/4, ~54 BPM. "
            "Open high-altitude morning air and very faint cliff-spring water drips, accompanied purely by sparse, intimate fingerpicked nylon acoustic lute harmonics, "
            "occasional feather-light Celtic harp shimmer, and warm distant bronze singing bowl hums floating in generous silence. "
            + PURE_WHISPER_RULES
        ),
    },
]


def extract_audio_and_text(resp: dict):
    audio_bytes = None
    mime_type = "audio/mpeg"
    texts = []

    def walk(obj):
        nonlocal audio_bytes, mime_type
        if isinstance(obj, dict):
            t = obj.get("type", "")
            if t == "audio" and obj.get("data"):
                audio_bytes = base64.b64decode(obj["data"])
                mime_type = obj.get("mime_type") or obj.get("mimeType") or mime_type
            elif "inlineData" in obj and isinstance(obj["inlineData"], dict):
                inl = obj["inlineData"]
                mt = inl.get("mimeType", "")
                if mt.startswith("audio/") and inl.get("data"):
                    audio_bytes = base64.b64decode(inl["data"])
                    mime_type = mt
            elif t == "text" and obj.get("text"):
                texts.append(obj["text"])
            for v in obj.values():
                walk(v)
        elif isinstance(obj, list):
            for item in obj:
                walk(item)

    walk(resp)
    return audio_bytes, mime_type, "\n".join(texts)


def generate_one(track: dict):
    slug = track["slug"]
    t0 = time.time()
    payload = json.dumps({"model": MODEL, "input": track["prompt"]}).encode("utf-8")
    req = urllib.request.Request(
        API_URL,
        data=payload,
        headers={
            "Content-Type": "application/json",
            "Api-Revision": "2026-05-20",
            "x-goog-api-key": API_KEY,
        },
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=240) as resp:
            body = json.loads(resp.read().decode("utf-8"))
    except urllib.error.HTTPError as e:
        return slug, False, f"HTTP {e.code}: {e.read().decode('utf-8', errors='replace')[:400]}"
    except Exception as e:
        return slug, False, str(e)

    audio_bytes, mime_type, notes = extract_audio_and_text(body)
    if not audio_bytes:
        return slug, False, "No audio payload in response"

    ext = ".wav" if "wav" in mime_type else ".mp3"
    out_path = os.path.join(RAW_DIR, f"{slug}{ext}")
    with open(out_path, "wb") as f:
        f.write(audio_bytes)
    if notes.strip():
        with open(os.path.join(RAW_DIR, f"{slug}_meta.txt"), "w", encoding="utf-8") as f:
            f.write(notes)
    return slug, True, f"{out_path} ({len(audio_bytes)/1024:.0f} KB, {time.time()-t0:.1f}s)"


def main():
    ids = [int(x) for x in sys.argv[1:]] if len(sys.argv) > 1 else [t["id"] for t in TRACKS]
    selected = [t for t in TRACKS if t["id"] in ids]
    print(f"Generating {len(selected)} pure-acoustic (no-string, no-wind) Lyria 4 tracks -> {RAW_DIR}", flush=True)
    with concurrent.futures.ThreadPoolExecutor(max_workers=4) as ex:
        futs = [ex.submit(generate_one, tr) for tr in selected]
        for fut in concurrent.futures.as_completed(futs):
            slug, ok, msg = fut.result()
            print(f"[{'OK' if ok else 'FAIL'}] {slug}: {msg}", flush=True)


if __name__ == "__main__":
    main()
