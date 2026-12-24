// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
/**
 * The database counts code points and JavaScript counts UTF-16 units. They differ after
 * every character outside the basic plane, such as an emoji.
 */
export class Units {
  /** Unit offsets of characters that take two units. */
  private readonly wide: number[] = [];
  readonly points: number;
  constructor(readonly text: string) {
    for (let i = 0; i < text.length; i++) {
      const c = text.charCodeAt(i);
      if (c >= 0xd800 && c < 0xdc00 && i + 1 < text.length) {
        const d = text.charCodeAt(i + 1);
        if (d >= 0xdc00 && d < 0xe000) {
          this.wide.push(i);
          i++;
        }
      }
    }
    this.points = text.length - this.wide.length;
  }
  /** How many wide characters start before this unit. */
  private before(unit: number) {
    let [a, b] = [0, this.wide.length];
    while (a < b) {
      const m = (a + b) >> 1;
      if ((this.wide[m] as number) < unit) a = m + 1;
      else b = m;
    }
    return a;
  }
  toPoint(unit: number) {
    return unit - this.before(unit);
  }
  toUnit(point: number) {
    let [a, b] = [0, this.wide.length];
    // The k-th wide character starts at point wide[k] - k.
    while (a < b) {
      const m = (a + b) >> 1;
      if ((this.wide[m] as number) - m < point) a = m + 1;
      else b = m;
    }
    return Math.min(point + a, this.text.length);
  }
  slice(start: number, end: number) {
    return this.text.slice(this.toUnit(start), this.toUnit(end));
  }
}

const graphemes = new Intl.Segmenter(undefined, { granularity: "grapheme" });

/** Widens a range so that it never cuts a letter from its accent or an emoji in half. */
export function whole(text: string, from: number, to: number): [number, number] {
  const edge = (at: number, side: -1 | 1) => {
    if (at <= 0 || at >= text.length) return at;
    // Clusters never cross a line break, so one line is enough to look at.
    const start = text.lastIndexOf("\n", at - 1) + 1;
    const line = text.slice(Math.max(start, at - 200), at + 200);
    const base = Math.max(start, at - 200);
    const seg = graphemes.segment(line).containing(at - base);
    if (!seg || base + seg.index === at) return at;
    return side < 0 ? base + seg.index : base + seg.index + seg.segment.length;
  };
  return [edge(from, -1), edge(to, 1)];
}

/** Drops spaces and line breaks at both ends, which nobody means to code. */
export function trimmed(text: string, from: number, to: number): [number, number] {
  let [a, b] = [from, to];
  while (a < b && /\s/.test(text[a] as string)) a++;
  while (b > a && /\s/.test(text[b - 1] as string)) b--;
  return [a, b];
}
