// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
/** What differs between Windows, macOS and Linux in the window. */
const agent = navigator.userAgent;
export const MAC = /Macintosh/.test(agent);
export const LINUX = /Linux/.test(agent);

type Keys = { ctrlKey: boolean; metaKey: boolean };
/** The command key: Cmd on a Mac, Ctrl elsewhere. */
export const mod = (e: Keys) => (MAC ? e.metaKey && !e.ctrlKey : e.ctrlKey);
/** A Mac keyboard's Delete key reports itself as Backspace. */
export const isDelete = (e: { key: string }) => e.key === "Delete" || (MAC && e.key === "Backspace");

/** macOS keeps Cmd+Space for Spotlight and Cmd+M for minimizing, so these two move. */
export const isPlay = (e: Keys & { code: string; altKey: boolean }) =>
  e.code === "Space" && (MAC ? e.altKey && !e.metaKey : e.ctrlKey && !e.altKey);
export const isMemo = (e: Keys & { key: string; altKey: boolean; shiftKey: boolean }) =>
  mod(e) && !e.altKey && e.key.toLowerCase() === "m" && (!MAC || e.shiftKey);

const macKeys = (keys: string) =>
  keys
    .replaceAll("Ctrl+Space", "⌥Space")
    .replaceAll("Ctrl+M", "⇧⌘M")
    .replaceAll("Ctrl+Y", "⇧⌘Z")
    .replaceAll("Ctrl+", "⌘")
    .replaceAll("Shift+", "⇧")
    .replaceAll("Alt+", "⌥");
/** Shortcuts as this system writes them. */
export const keysFor = (keys: string, mac = MAC) => (mac ? macKeys(keys) : keys);

export const VAULT = MAC
  ? "the macOS Keychain"
  : LINUX
    ? "your system's keyring"
    : "Windows Credential Manager";
