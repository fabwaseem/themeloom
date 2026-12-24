// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
export const plural = (n: number, one: string, many = `${one}s`) =>
  `${n.toLocaleString()} ${n === 1 ? one : many}`;

export function clock(ms: number, tenths = false) {
  const s = Math.max(0, ms) / 1000;
  const [h, m, sec] = [Math.floor(s / 3600), Math.floor(s / 60) % 60, Math.floor(s) % 60];
  const two = (n: number) => String(n).padStart(2, "0");
  const base = h ? `${h}:${two(m)}:${two(sec)}` : `${m}:${two(sec)}`;
  return tenths ? `${base}.${Math.floor((s * 10) % 10)}` : base;
}

const day = new Intl.DateTimeFormat(undefined, { day: "numeric", month: "short", year: "numeric" });
const hour = new Intl.DateTimeFormat(undefined, { hour: "2-digit", minute: "2-digit" });
export function when(iso: string) {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  const today = new Date();
  return d.toDateString() === today.toDateString() ? `Today, ${hour.format(d)}` : day.format(d);
}

export const percent = (v: number, digits = 0) =>
  `${(v * 100).toLocaleString(undefined, { minimumFractionDigits: digits, maximumFractionDigits: digits })}%`;

export const short = (s: string, n: number) => (s.length > n ? `${s.slice(0, n - 1).trimEnd()}…` : s);
