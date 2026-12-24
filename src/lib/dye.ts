// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { useSyncExternalStore } from "react";

const rgb = (hex: string) => [1, 3, 5].map((i) => Number.parseInt(hex.slice(i, i + 2), 16));
const mix = (hex: string, to: number[], k: number) =>
  `rgb(${rgb(hex)
    .map((v, i) => Math.round(v + ((to[i] as number) - v) * k))
    .join(" ")})`;

/** A dye as it looks on linen or on charcoal wool, where it needs more light. */
export const dyed = (hex: string, dark: boolean) =>
  /^#[0-9a-f]{6}$/i.test(hex) ? (dark ? mix(hex, [240, 226, 200], 0.36) : hex) : "#5a5c63";
export const wash = (hex: string, dark: boolean, alpha: number) =>
  dyed(hex, dark)
    .replace(/^rgb\((.*)\)$/, `rgb($1 / ${alpha})`)
    .replace(/^(#.{6})$/, (_, h) => `rgb(${rgb(h).join(" ")} / ${alpha})`);

const root = document.documentElement;
export const useDark = () =>
  useSyncExternalStore(
    (f) => {
      const o = new MutationObserver(f);
      o.observe(root, { attributeFilter: ["data-theme"] });
      return () => o.disconnect();
    },
    () => root.dataset.theme === "dark",
  );
