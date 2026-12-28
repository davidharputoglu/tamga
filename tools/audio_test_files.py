#!/usr/bin/env python3
"""Fichiers d'essai pour le CD audio (sans ffmpeg) : deux .wav (la, mi) et, pour Windows, la même
musique brute de CD (44,1 kHz, 16 bits, stéréo) en deux pistes de 5 secondes et en une seule de 10 s.

    python3 tools/audio_test_files.py DOSSIER
"""
import math
import os
import struct
import sys
import wave

out = sys.argv[1]
os.makedirs(out, exist_ok=True)


def samples(freq, seconds, rate):
    for i in range(int(seconds * rate)):
        v = int(12000 * math.sin(2 * math.pi * freq * i / rate))
        yield v


def write_wav(path, freq, seconds, rate=48000, channels=1):
    with wave.open(path, "wb") as w:
        w.setnchannels(channels)
        w.setsampwidth(2)
        w.setframerate(rate)
        w.writeframes(b"".join(struct.pack("<h", v) * channels for v in samples(freq, seconds, rate)))


write_wav(os.path.join(out, "01 La.wav"), 440, 6.2)
write_wav(os.path.join(out, "02 Mi.wav"), 330, 4.5, rate=44100, channels=2)

# Musique brute de CD : 5 s = 375 secteurs de 2352 octets.
def raw(freq, seconds):
    return b"".join(struct.pack("<hh", v, v) for v in samples(freq, seconds, 44100))

a, b = raw(440, 5), raw(330, 5)
assert len(a) == 375 * 2352
open(os.path.join(out, "piste1.raw"), "wb").write(a)
open(os.path.join(out, "piste2.raw"), "wb").write(b)
open(os.path.join(out, "ensemble.raw"), "wb").write(a + b)
print("ok")
