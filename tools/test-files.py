# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum
"""Makes the files that the end-to-end tests import. Invented content only.
Needs python-docx, reportlab, pillow and ffmpeg. Usage: python tools/test-files.py"""
import os, subprocess
import docx
from reportlab.pdfgen import canvas
from PIL import Image, ImageDraw

out = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), ".fixtures", "files")
os.makedirs(out, exist_ok=True)
at = lambda n: os.path.join(out, n)

d = docx.Document()
d.add_heading("Interview with Noor", 1)
p = d.add_paragraph()
p.add_run("Interviewer: ").bold = True
p.add_run("What do you grow?")
p = d.add_paragraph()
p.add_run("Noor: ").bold = True
p.add_run("Beans, mostly. 🌱 And ")
p.add_run("patience").italic = True
p.add_run(", my mother would say. Café tables, too: they sit where the naïve gardener puts them.")
t = d.add_table(rows=2, cols=2)
for i, c in enumerate(["Month", "Harvest", "June", "Beans"]):
    t.cell(i // 2, i % 2).text = c
d.save(at("noor.docx"))

open(at("emoji.txt"), "wb").write("Interviewer: How was the garden?\r\nIbrahim: Good 👩‍🌾👩‍🌾 days and bad days. The soil is tired 🌍.\r\nIbrahim: We share the water. Everybody shares the water.\r\n".encode("utf-8-sig"))
open(at("latin.txt"), "wb").write("Interviewer: Où étiez-vous?\nZoë: Près de la forêt, à côté du café.\n".encode("cp1252"))
open(at("notes.rtf"), "wb").write(rb"{\rtf1\ansi\ansicpg1252{\fonttbl{\f0 Times;}}\f0\b Field notes\b0\par The gate was open. Caf\'e9 closed, \u9786? smiling anyway.\par{\*\generator hidden}Rain at noon.\par}")
open(at("talk.srt"), "w", encoding="utf8").write("1\n00:00:00,500 --> 00:00:02,000\n<i>Sana:</i> The bench was empty.\n\n2\n00:00:02,500 --> 00:00:05,000\nSana: Then the children came.\n")
open(at("talk.vtt"), "w", encoding="utf8").write("WEBVTT\n\n00:00.000 --> 00:02.000\n<v Sana>The bench was empty.\n\n00:02.500 --> 00:05.000\n<v Omar>Then the children came.\n")

c = canvas.Canvas(at("letter.pdf"), pagesize=(420, 595))
c.setFont("Helvetica", 14)
for i, l in enumerate(["Letter to the garden committee", "We ask for a second tap near the gate.", "The first tap is far for older members.", "Water should be close to those who need it."]):
    c.drawString(50, 500 - i * 24, l)
c.showPage()
c.setFont("Helvetica", 14)
c.drawString(50, 500, "Signed by eleven gardeners.")
c.showPage()
c.save()
open(at("broken.pdf"), "wb").write(b"%PDF-1.7\nthis is not a real file")

im = Image.new("RGB", (900, 600), "#dfe6cf")
g = ImageDraw.Draw(im)
g.rectangle((90, 80, 380, 300), fill="#8aa35b")
g.rectangle((480, 200, 800, 520), fill="#b98a55")
im.save(at("garden.jpg"), quality=90)
long = "A very long file name about the garden behind the old school building and everything that happened there last summer"
im.save(at(long + ".png"))

subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "lavfi", "-i", "testsrc=size=640x360:rate=12:duration=6", "-f", "lavfi", "-i", "sine=frequency=330:duration=6", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-shortest", at("walk.mp4")], check=True)
subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "lavfi", "-i", "sine=frequency=220:duration=5", at("bench.wav")], check=True)
print(sorted(os.listdir(out)))
