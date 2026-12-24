# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum
"""Draws the sample floor plan (PNG) and the volunteer handbook (PDF). Usage: python tools/sample-files.py"""
import os
from PIL import Image, ImageDraw, ImageFont
from reportlab.lib.pagesizes import A5
from reportlab.lib.styles import ParagraphStyle
from reportlab.platypus import Paragraph, SimpleDocTemplate, Spacer, PageBreak

root = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "src-tauri", "resources", "sample")
S = 2
img = Image.new("RGB", (1200 * S, 820 * S), "#f6f1e4")
d = ImageDraw.Draw(img)
pen = "#3b382f"
font = lambda n: ImageFont.truetype(r"C:\Windows\Fonts\segoepr.ttf", n * S)
def box(x, y, w, h, fill=None, width=3): d.rounded_rectangle([x * S, y * S, (x + w) * S, (y + h) * S], 6 * S, outline=pen, width=width * S, fill=fill)
def text(x, y, t, n=20): d.text((x * S, y * S), t, fill=pen, font=font(n))
def stool(x, y): d.ellipse([(x - 13) * S, (y - 13) * S, (x + 13) * S, (y + 13) * S], outline=pen, width=2 * S)
box(40, 80, 1120, 690, width=6)
text(44, 22, "Cellar, Saturday morning", 28)
box(70, 110, 150, 60, "#e8dfc8"); text(84, 122, "11 hooks", 18)
d.line([(40 * S, 230 * S), (40 * S, 330 * S)], fill="#f6f1e4", width=10 * S); text(60, 262, "door", 18)
tables = [(330, 180, "electrical"), (620, 180, "electrical"), (910, 180, "Samira: phones"), (330, 440, "Marta: sewing"), (620, 440, "wood, metal"), (910, 440, "Milan's plate")]
for x, y, t in tables:
    box(x, y, 190, 100, "#efe7d3"); text(x + 14, y + 34, t, 18)
    for i in range(3): stool(x + 35 + i * 60, y - 24); stool(x + 35 + i * 60, y + 124)
box(70, 640, 330, 100, "#e8dfc8"); text(84, 668, "waiting: 9 people at 12:40", 18)
box(760, 650, 160, 90, "#e8dfc8"); text(778, 676, "kettle, tea", 18)
box(950, 650, 180, 90, "#e8dfc8"); text(964, 664, "good soldering", 18); text(964, 694, "station", 18)
text(500, 690, "one socket until 2019", 18)
img.resize((1200, 820), Image.LANCZOS).save(os.path.join(root, "floor-plan.png"), optimize=True)

body = ParagraphStyle("b", fontName="Times-Roman", fontSize=11, leading=16, spaceAfter=8)
head = ParagraphStyle("h", fontName="Times-Bold", fontSize=15, leading=20, spaceAfter=10)
sub = ParagraphStyle("s", fontName="Times-Bold", fontSize=11.5, leading=16, spaceBefore=6, spaceAfter=4)
P = Paragraph
story = [
    P("Linden Street Repair Café", head), P("Handbook for volunteers, fourth edition", sub), Spacer(1, 6),
    P("1. What we are for", sub),
    P("We repair things together with the people who own them. A visitor who only watches has not been helped, even when the thing works again.", body),
    P("We are not a free repair service. If someone wants to leave an item and collect it later, send them kindly to the shop on Mill Lane.", body),
    P("2. At the table", sub),
    P("Give the screwdriver to the owner. Nobody explains anything unless they are asked.", body),
    P("Say it early when a thing cannot be saved. Open it all the same, so that the owner sees why.", body),
    P("Write every item in the book, also the ones that failed.", body),
    PageBreak(),
    P("3. Safety", sub),
    P("Every mains appliance is tested before it leaves the cellar. No test, no plug. The tester is on the top shelf and only the people on the list may use it.", body),
    P("Do not work on microwave ovens. They can kill you after they have been unplugged.", body),
    P("4. Looking after each other", sub),
    P("Drink the tea when there is tea. Nobody works more than two Saturdays in a row.", body),
    P("If you are tired, turn the sign on the door. The queue will understand, or it will not, but you will be able to come back.", body),
    P("If you want to stop, tell Anneke. You do not need a reason and you may keep your hook.", body),
]
SimpleDocTemplate(os.path.join(root, "handbook.pdf"), pagesize=A5, leftMargin=52, rightMargin=52, topMargin=50, bottomMargin=50, title="Handbook for volunteers", author="Linden Street Repair Café (invented)").build(story)
