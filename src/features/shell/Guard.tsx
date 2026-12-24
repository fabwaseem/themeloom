// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Component, type ReactNode } from "react";
import { Button, Fault } from "@/components/ui";

/** The last net under the interface. Saved work is not touched by anything that fails here. */
export class Guard extends Component<{ children: ReactNode }, { error: unknown }> {
  state = { error: null as unknown };
  static getDerivedStateFromError(error: unknown) {
    return { error };
  }
  render() {
    const { error } = this.state;
    if (!error) return this.props.children;
    return (
      <main className="grid h-full place-items-center bg-sheet p-8">
        <div className="w-full max-w-[560px]">
          <Fault
            error={{
              kind: "data",
              message: "Themeloom ran into a problem and stopped showing this window.",
              hint: "Everything up to your last change is saved. Load the window again to go on.",
              detail: error instanceof Error ? `${error.message}\n${error.stack ?? ""}` : String(error),
            }}
            action={
              <>
                <Button look="main" onClick={() => location.reload()}>
                  Load again
                </Button>
                <Button onClick={() => void getCurrentWindow().close()}>Close Themeloom</Button>
              </>
            }
          />
        </div>
      </main>
    );
  }
}
