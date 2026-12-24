# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum
"""Writes a large REFI-QDA project of invented words for speed tests.

60 interviews of 10,000 words, 200 codes in 20 groups, 9,000 codings by two coders.
Usage: python tools/large-project.py out.qdpx
"""
import random
import sys
import uuid
import zipfile
from xml.sax.saxutils import quoteattr

r = random.Random(11)
gid = lambda: str(uuid.UUID(int=r.getrandbits(128), version=4))
start = "ba be bi bo da de di do fa fe ga go ha he ka ke ko la le li lo ma me mi mo na ne no pa pe ra re ri ro sa se si so ta te to va ve wa we".split()
words = sorted({"".join(r.choice(start) for _ in range(r.choice((1, 2, 2, 3, 3, 4)))) for _ in range(9000)})
common = r.sample(words, 60)
pick = lambda: r.choice(common) if r.random() < 0.45 else r.choice(words)
users = [(gid(), "Coder One"), (gid(), "Coder Two")]
groups = [(gid(), f"Group {i + 1}", [(gid(), f"Code {i + 1}.{j + 1} {pick()}") for j in range(9)]) for i in range(20)]
codes = [c for g in groups for c in g[2]]
colours = ["#a8402f", "#3f7250", "#2f4a86", "#b8860b", "#66497d", "#2f7d7d"]
when = "2026-05-04T10:00:00Z"
x = ['<?xml version="1.0" encoding="utf-8"?>\n<Project name="Large study" origin="Themeloom test" '
     f'creatingUserGUID="{users[0][0]}" creationDateTime="{when}" xmlns="urn:QDA-XML:project:1.0"><Users>']
x += [f'<User guid="{g}" name="{n}"/>' for g, n in users]
x.append("</Users><CodeBook><Codes>")
for i, (g, n, kids) in enumerate(groups):
    c = colours[i % 6]
    x.append(f'<Code guid="{g}" name="{n}" isCodable="false" color="{c}">')
    x += [f'<Code guid="{k}" name={quoteattr(m)} isCodable="true" color="{c}"/>' for k, m in kids]
    x.append("</Code>")
x.append("</Codes></CodeBook><Sources>")
texts = []
for i in range(60):
    lines, n = [], 0
    while n < 10_000:
        k = r.randint(8, 120)
        lines.append(("Interviewer: " if len(lines) % 2 == 0 else f"Person{i + 1}: ") + " ".join(pick() for _ in range(k)).capitalize() + ".")
        n += k
    text = "\n".join(lines)
    s = gid()
    texts.append((s, text))
    x.append(f'<TextSource guid="{s}" name="Interview {i + 1:02}" plainTextPath="internal://{s}.txt" creatingUser="{users[0][0]}" creationDateTime="{when}">')
    for _ in range(150):
        a = r.randrange(0, len(text) - 500)
        a = text.index(" ", a) + 1
        b = text.index(" ", a + r.randint(20, 380))
        x.append(f'<PlainTextSelection guid="{gid()}" name="" startPosition="{a}" endPosition="{b}">'
                 f'<Coding guid="{gid()}" creatingUser="{r.choice(users)[0]}" creationDateTime="{when}"><CodeRef targetGUID="{r.choice(codes)[0]}"/></Coding></PlainTextSelection>')
    x.append("</TextSource>")
x.append("</Sources></Project>")
with zipfile.ZipFile(sys.argv[1], "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("project.qde", "".join(x))
    for s, t in texts:
        z.writestr(f"sources/{s}.txt", t)
print(sum(len(t.split()) for _, t in texts), "words")
