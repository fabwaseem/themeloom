// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { Popover as P } from "@base-ui/react/popover";
import { X } from "@phosphor-icons/react";
import { useMemo, useState } from "react";
import { cx, Thread } from "@/components/ui";
import { useProject } from "@/lib/actions";
import { flat, match, tree } from "@/lib/codes";

export type Option = { id: string; name: string; colour?: string; hollow?: boolean; depth?: number };

/** A button with a list behind it where several entries can be ticked. */
export function PickMany({
  label,
  options,
  value,
  onChange,
  none = "Any",
  text: fixed,
  className,
}: {
  label: string;
  options: Option[];
  value: string[];
  onChange: (v: string[]) => void;
  none?: string;
  /** Shown in place of the chosen names. */
  text?: string;
  className?: string;
}) {
  const [text, setText] = useState("");
  const shown = options.filter((o) => o.name.toLowerCase().includes(text.trim().toLowerCase()));
  const names = options.filter((o) => value.includes(o.id)).map((o) => o.name);
  return (
    <P.Root onOpenChange={(o) => o && setText("")}>
      <P.Trigger
        render={
          <button
            type="button"
            aria-label={`${label}: ${fixed ?? (names.join(", ") || none)}`}
            className={cx("input flex items-center text-left", className)}
          >
            <span className={cx("truncate", !names.length && !fixed && "text-ink-3")}>
              {fixed ?? (names.join(", ") || none)}
            </span>
          </button>
        }
      />
      <P.Portal>
        <P.Positioner className="z-50" sideOffset={3} align="start">
          <P.Popup className="popup flex max-h-[340px] w-[280px] flex-col">
            {options.length > 8 && (
              <input
                className="h-8 shrink-0 border-b bg-transparent px-3 select-text focus-visible:outline-none"
                aria-label="Filter the list"
                placeholder="Filter"
                value={text}
                onChange={(e) => setText(e.target.value)}
              />
            )}
            <div className="min-h-0 overflow-auto p-1">
              {!shown.length && <p className="p-2 text-ink-2">Nothing here.</p>}
              {shown.map((o) => (
                <label
                  key={o.id}
                  className="row gap-2 pr-2"
                  style={{ paddingLeft: 8 + (text ? 0 : (o.depth ?? 0) * 14) }}
                >
                  <input
                    type="checkbox"
                    className="size-[13px] shrink-0 accent-[var(--thread)]"
                    checked={value.includes(o.id)}
                    onChange={(e) =>
                      onChange(e.target.checked ? [...value, o.id] : value.filter((v) => v !== o.id))
                    }
                  />
                  {o.colour && <Thread colour={o.colour} hollow={o.hollow} />}
                  <span className="truncate">{o.name}</span>
                </label>
              ))}
            </div>
            {value.length > 0 && (
              <button type="button" className="btn btn-plain m-1 shrink-0" onClick={() => onChange([])}>
                Clear
              </button>
            )}
          </P.Popup>
        </P.Positioner>
      </P.Portal>
    </P.Root>
  );
}

export function useCodeOptions(): Option[] {
  const { codes } = useProject();
  return useMemo(
    () =>
      flat(tree(codes)).map((n) => ({
        id: n.code.id,
        name: n.code.name,
        colour: n.code.colour,
        hollow: !n.code.codable,
        depth: n.depth,
      })),
    [codes],
  );
}

/** Codes as small labels, with a field to add more. */
export function CodeField({
  label,
  value,
  onChange,
  placeholder = "Add a code",
}: {
  label: string;
  value: string[];
  onChange: (v: string[]) => void;
  placeholder?: string;
}) {
  const { codes } = useProject();
  const [text, setText] = useState("");
  const [open, setOpen] = useState(false);
  const [at, setAt] = useState(0);
  const list = match(codes, text)
    .filter((c) => !value.includes(c.id))
    .slice(0, 40);
  const add = (id?: string) => {
    if (!id) return;
    onChange([...value, id]);
    setText("");
    setAt(0);
  };
  return (
    <div className="relative">
      <div className="flex min-h-7 flex-wrap items-center gap-1 rounded-[3px] border border-line-2 bg-raised p-[3px] focus-within:outline-2 focus-within:-outline-offset-1 focus-within:outline-thread">
        {value.map((id) => {
          const c = codes.find((x) => x.id === id);
          return c ? (
            <span key={id} className="flex h-5 max-w-full items-center gap-1 rounded-[2px] bg-hover pl-1">
              <Thread colour={c.colour} hollow={!c.codable} size={11} />
              <span className="truncate text-12">{c.name}</span>
              <button
                type="button"
                aria-label={`Remove ${c.name}`}
                className="grid size-5 shrink-0 place-items-center text-ink-2 hover:text-ink"
                onClick={() => onChange(value.filter((v) => v !== id))}
              >
                <X size={10} />
              </button>
            </span>
          ) : null;
        })}
        <input
          className="h-5 min-w-[70px] flex-1 bg-transparent px-1 select-text focus-visible:outline-none"
          aria-label={label}
          role="combobox"
          aria-expanded={open}
          aria-controls={`list-${label}`}
          placeholder={value.length ? "" : placeholder}
          value={text}
          onFocus={() => setOpen(true)}
          onBlur={() => setOpen(false)}
          onChange={(e) => {
            setText(e.target.value);
            setOpen(true);
            setAt(0);
          }}
          onKeyDown={(e) => {
            const d = { ArrowDown: 1, ArrowUp: -1 }[e.key];
            if (d) {
              e.preventDefault();
              setOpen(true);
              setAt((at + d + list.length) % Math.max(1, list.length));
            }
            if (e.key === "Enter") {
              e.preventDefault();
              add(list[at]?.id);
            }
            if (e.key === "Escape") setOpen(false);
            if (e.key === "Backspace" && !text) onChange(value.slice(0, -1));
          }}
        />
      </div>
      {open && list.length > 0 && (
        <div
          id={`list-${label}`}
          role="listbox"
          className="popup absolute inset-x-0 top-full z-20 mt-1 max-h-[240px] overflow-auto p-1"
        >
          {list.map((c, i) => (
            <div
              key={c.id}
              role="option"
              tabIndex={-1}
              aria-selected={i === at}
              className="row gap-2 px-2"
              onPointerMove={() => i !== at && setAt(i)}
              onPointerDown={(e) => {
                e.preventDefault();
                add(c.id);
              }}
            >
              <Thread colour={c.colour} hollow={!c.codable} />
              <span className="truncate">{c.name}</span>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
