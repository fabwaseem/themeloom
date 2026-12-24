# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum
"""Reads the sample interview with Leila aloud and notes when each line starts.
Voices: Kokoro 82M (Apache-2.0). Usage: python tools/sample-audio.py <kokoro folder>"""
import json, re, subprocess, sys, tempfile, os
import numpy as np, soundfile as sf
import onnxruntime as ort
from kokoro_onnx.tokenizer import Tokenizer

root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
kok = sys.argv[1]
voices = {"Interviewer": "bf_emma", "Leila": "af_heart"}
names = os.listdir(os.path.join(kok, "voices"))
print(names)
tok = Tokenizer()
sess = ort.InferenceSession(os.path.join(kok, "model_fp16.onnx"))
inputs = [i.name for i in sess.get_inputs()]
def load(v):
    v = v if v + ".bin" in names else names[0][:-4]
    return np.fromfile(os.path.join(kok, "voices", v + ".bin"), dtype=np.float32).reshape(-1, 1, 256)
text = open(os.path.join(root, "src-tauri/resources/sample/leila.txt"), encoding="utf8").read()
text = re.sub(r"</?[a-z0-9]+>", "", text).strip()
out, times, at = [], [], 0.0
for line in text.split("\n"):
    who, said = line.split(": ", 1)
    style = load(voices[who])
    times.append(round(at * 1000))
    for part in re.split(r"(?<=[.?!]) ", said):
        ids = tok.tokenize(tok.phonemize(part, "en-us"))
        feed = {inputs[0]: np.array([[0, *ids, 0]], dtype=np.int64), inputs[1]: style[min(len(ids), len(style) - 1)], inputs[2]: np.array([1.0], dtype=np.float32)}
        a = sess.run(None, feed)[0].reshape(-1).astype(np.float32)
        # Half precision can overflow and give a constant level in place of speech.
        for _ in range(4):
            if np.isfinite(a).all() and abs(a).max() < 1.5 and abs(a.mean()) < 0.02:
                break
            feed[inputs[2]] = feed[inputs[2]] * np.float32(0.97)
            a = sess.run(None, feed)[0].reshape(-1).astype(np.float32)
        else:
            sys.exit(f"No clean speech for: {part}")
        out += [a, np.zeros(24000 // 6, np.float32)]
        at += len(a) / 24000 + 1 / 6
    out.append(np.zeros(24000 // 3, np.float32)); at += 1 / 3
audio = np.concatenate(out)
tmp = os.path.join(tempfile.mkdtemp(), "a.wav")
sf.write(tmp, audio, 24000)
subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", tmp, "-ac", "1", "-b:a", "56k", os.path.join(root, "src-tauri/resources/sample/leila.mp3")], check=True)
json.dump(times, open(os.path.join(root, "src-tauri/resources/sample/leila-times.json"), "w"))
print(len(audio) / 24000, times)
