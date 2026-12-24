// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { create } from "zustand";

/** The one player. Its time is read by the transcript, the wave and the shortcuts. */
export const usePlayer = create<{
  el: HTMLMediaElement | null;
  sourceId: string | null;
  ms: number;
  playing: boolean;
}>()(() => ({ el: null, sourceId: null, ms: 0, playing: false }));
export const seek = (ms: number, play?: boolean) => {
  const { el } = usePlayer.getState();
  if (!el) return;
  el.currentTime = Math.max(0, ms / 1000);
  usePlayer.setState({ ms: Math.max(0, ms) });
  if (play) void el.play().catch(() => {});
};
export const toggle = () => {
  const { el } = usePlayer.getState();
  if (!el) return;
  if (el.paused) void el.play().catch(() => {});
  else el.pause();
};
