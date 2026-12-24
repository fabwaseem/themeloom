// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { Dialog } from "@/components/ui";
import { keysFor } from "@/lib/platform";

const GROUPS: [string, [string, string][]][] = [
  [
    "Coding",
    [
      ["Select text, then type", "Find a code or make a new one"],
      ["1 to 9", "Apply the code with that number"],
      ["Ctrl+I", "Use the selected words as a code"],
      ["Ctrl+M", "Write a memo about the passage"],
      ["Delete", "Remove the shown passage's codes"],
      ["F8 / Shift+F8", "Next or previous coded passage"],
      ["Esc", "Let go of the passage"],
    ],
  ],
  [
    "Texts and recordings",
    [
      ["Ctrl+F", "Find in this text"],
      ["Ctrl+E", "Turn editing on or off"],
      ["Ctrl+Space", "Play or pause"],
      ["Ctrl+Left / Right", "Back or forward 5 seconds in the player"],
      ["Ctrl+J", "Mark the playing time at the cursor"],
      ["Ctrl+P", "Print the text with its codes"],
    ],
  ],
  [
    "Codebook",
    [
      ["Arrow keys", "Move, fold and unfold"],
      ["F2", "Rename the code"],
      ["Alt+Up / Down", "Move the code"],
      ["Alt+Left / Right", "Move the code out or in"],
      ["Ctrl+click", "Choose several codes to merge"],
    ],
  ],
  [
    "Findings",
    [
      ["Up / Down", "Next or previous quote"],
      ["F, A or S", "Supports, speaks against, or set aside"],
      ["Delete", "Take the quote out of the finding"],
      ["Enter", "Show the quote in its text"],
    ],
  ],
  [
    "Everywhere",
    [
      ["Ctrl+K", "Go to anything"],
      ["Ctrl+Z / Ctrl+Y", "Undo or redo"],
      ["Ctrl+O", "Add sources"],
      ["Ctrl+1 to 8", "Switch views"],
      ["Ctrl+B", "Show or hide the side panel"],
      ["Ctrl+,", "Settings"],
    ],
  ],
];

export const Shortcuts = () => (
  <Dialog title="Keyboard shortcuts" width={780}>
    <div className="columns-1 gap-8 min-[760px]:columns-2">
      {GROUPS.map(([title, rows]) => (
        <section key={title} className="mb-5 break-inside-avoid">
          <h3 className="mb-1">{title}</h3>
          <dl>
            {rows.map(([keys, what]) => (
              <div key={keys} className="flex gap-3 border-b py-1">
                <dt className="w-[150px] shrink-0 font-semibold">{keysFor(keys)}</dt>
                <dd className="text-ink-2">{what}</dd>
              </div>
            ))}
          </dl>
        </section>
      ))}
    </div>
  </Dialog>
);
