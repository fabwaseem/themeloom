// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { ContextMenu as CM } from "@base-ui/react/context-menu";
import { Dialog as D } from "@base-ui/react/dialog";
import { Menu as M } from "@base-ui/react/menu";
import { Tooltip as T } from "@base-ui/react/tooltip";
import { CaretRight, CircleNotch, Check as Tick, WarningCircle, X } from "@phosphor-icons/react";
import {
  type ComponentProps,
  type ReactElement,
  type ReactNode,
  useEffect,
  useId,
  useRef,
  useState,
} from "react";
import { copyText } from "@/lib/actions";
import { dyed, useDark } from "@/lib/dye";
import type { AppError } from "@/lib/ipc";
import { keysFor } from "@/lib/platform";
import { dismiss } from "@/lib/store";

export const cx = (...c: (string | false | null | undefined)[]) => c.filter(Boolean).join(" ");

export function Button({
  look,
  className,
  ...p
}: ComponentProps<"button"> & { look?: "main" | "fault" | "plain" }) {
  return <button type="button" className={cx("btn", look && `btn-${look}`, className)} {...p} />;
}

export function Tip({ label, keys, children }: { label: string; keys?: string; children: ReactElement }) {
  return (
    <T.Root>
      <T.Trigger render={children} delay={450} />
      <T.Portal>
        <T.Positioner sideOffset={5} className="z-60">
          <T.Popup className="popup tip">
            {label}
            {keys && <span className="kbd">{keysFor(keys)}</span>}
          </T.Popup>
        </T.Positioner>
      </T.Portal>
    </T.Root>
  );
}

export function IconButton({
  label,
  keys,
  className,
  ...p
}: ComponentProps<"button"> & { label: string; keys?: string }) {
  return (
    <Tip label={label} keys={keys}>
      <button type="button" aria-label={label} className={cx("btn btn-plain btn-icon", className)} {...p} />
    </Tip>
  );
}

export type Item =
  | {
      label: string;
      icon?: ReactNode;
      keys?: string;
      disabled?: boolean;
      danger?: boolean;
      checked?: boolean;
      run: () => void;
    }
  | { label: string; icon?: ReactNode; items: Item[]; disabled?: boolean }
  | null
  | false
  | undefined;

function Items({ items, P }: { items: Item[]; P: typeof M | typeof CM }) {
  const shown = items.filter((i) => i !== false && i !== undefined);
  return shown.map((i, n) => {
    if (!i)
      return n > 0 && n < shown.length - 1 && shown[n - 1] ? (
        // biome-ignore lint/suspicious/noArrayIndexKey: rules have no identity
        <P.Separator key={`rule-${n}`} className="menu-rule" />
      ) : null;
    if ("items" in i)
      return (
        <P.SubmenuRoot key={i.label}>
          <P.SubmenuTrigger className="menu-item" disabled={i.disabled}>
            <span className="grid w-4 place-items-center text-ink-2">{i.icon}</span>
            {i.label}
            <CaretRight size={12} className="ml-auto text-ink-3" />
          </P.SubmenuTrigger>
          <P.Portal>
            <P.Positioner className="z-50" sideOffset={2} alignOffset={-5}>
              <P.Popup className="popup menu">
                <Items items={i.items} P={P} />
              </P.Popup>
            </P.Positioner>
          </P.Portal>
        </P.SubmenuRoot>
      );
    return (
      <P.Item
        key={i.label}
        className={cx("menu-item", i.danger && "text-fault")}
        disabled={i.disabled}
        onClick={i.run}
      >
        <span className="grid w-4 shrink-0 place-items-center text-ink-2">
          {i.checked ? <Tick size={14} weight="bold" /> : i.icon}
        </span>
        <span className="truncate">{i.label}</span>
        {i.keys && <span className="kbd">{keysFor(i.keys)}</span>}
      </P.Item>
    );
  });
}

export function DropMenu({
  trigger,
  items,
  align = "start",
}: {
  trigger: ReactElement;
  items: Item[];
  align?: "start" | "end";
}) {
  return (
    <M.Root>
      <M.Trigger render={trigger} />
      <M.Portal>
        <M.Positioner className="z-50" sideOffset={3} align={align}>
          <M.Popup className="popup menu">
            <Items items={items} P={M} />
          </M.Popup>
        </M.Positioner>
      </M.Portal>
    </M.Root>
  );
}

/** `items` is read when the menu opens, so it can depend on what was clicked. */
export function ContextMenu({
  children,
  items,
  className,
  ...p
}: { children: ReactNode; items: () => Item[] } & Omit<ComponentProps<"div">, "children">) {
  return (
    <CM.Root>
      <CM.Trigger className={className} {...p}>
        {children}
      </CM.Trigger>
      <CM.Portal>
        <CM.Positioner className="z-50">
          <CM.Popup className="popup menu">
            <Late items={items} />
          </CM.Popup>
        </CM.Positioner>
      </CM.Portal>
    </CM.Root>
  );
}
const Late = ({ items }: { items: () => Item[] }) => <Items items={items()} P={CM} />;

export function Dialog({
  title,
  width = 480,
  height,
  children,
  footer,
  onClose = dismiss,
  busy,
  plain,
}: {
  title: string;
  width?: number;
  height?: number;
  children: ReactNode;
  footer?: ReactNode;
  onClose?: () => void;
  busy?: boolean;
  plain?: boolean;
}) {
  const popup = useRef<HTMLDivElement>(null);
  return (
    <D.Root open onOpenChange={(o) => !o && !busy && onClose()}>
      <D.Portal>
        <D.Backdrop className="scrim" />
        <D.Popup
          ref={popup}
          className="dialog"
          style={{ width, height }}
          initialFocus={() => popup.current?.querySelector<HTMLElement>("[data-first]") ?? true}
        >
          {plain ? (
            <D.Title className="sr-only">{title}</D.Title>
          ) : (
            <header className="flex h-11 shrink-0 items-center border-b pr-2 pl-4">
              <D.Title className="truncate text-14">{title}</D.Title>
              <D.Close aria-label="Close dialog" disabled={busy} className="btn btn-plain btn-icon ml-auto">
                <X size={15} />
              </D.Close>
            </header>
          )}
          <div className={cx("min-h-0 flex-1", plain ? "flex flex-col" : "overflow-auto p-4")}>
            {children}
          </div>
          {footer && (
            <footer className="flex shrink-0 items-center justify-end gap-2 border-t px-4 py-3">
              {footer}
            </footer>
          )}
        </D.Popup>
      </D.Portal>
    </D.Root>
  );
}

export function Field({
  label,
  hint,
  children,
  className,
}: {
  label: string;
  hint?: ReactNode;
  children: (id: string) => ReactNode;
  className?: string;
}) {
  const id = useId();
  return (
    <div className={cx("flex min-w-0 flex-col gap-1", className)}>
      <label htmlFor={id} className="text-12 text-ink-2">
        {label}
      </label>
      {children(id)}
      {hint && <div className="text-12 text-ink-3">{hint}</div>}
    </div>
  );
}

export function Check({
  label,
  hint,
  ...p
}: Omit<ComponentProps<"input">, "type"> & { label: ReactNode; hint?: ReactNode }) {
  const id = useId();
  return (
    <div className="flex min-h-6 min-w-0 items-start gap-2 py-0.5">
      <input
        id={id}
        type="checkbox"
        className="mt-[2px] size-[14px] shrink-0 accent-[var(--thread)]"
        {...p}
      />
      <label htmlFor={id} className="min-w-0">
        {label}
        {hint && <div className="text-12 text-ink-3">{hint}</div>}
      </label>
    </div>
  );
}

export function Choice<V extends string>({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: V;
  options: { value: V; label: string }[];
  onChange: (v: V) => void;
}) {
  const name = useId();
  return (
    <div
      role="radiogroup"
      aria-label={label}
      className="flex h-7 w-fit shrink-0 rounded-[3px] border border-line-2 bg-raised p-px"
    >
      {options.map((o) => (
        <label
          key={o.value}
          className="flex items-center rounded-[2px] px-2.5 whitespace-nowrap text-ink-2 hover:text-ink has-checked:bg-thread has-checked:font-semibold has-checked:text-on-thread has-focus-visible:outline-2 has-focus-visible:outline-offset-1 has-focus-visible:outline-thread"
        >
          <input
            type="radio"
            name={name}
            className="sr-only"
            checked={o.value === value}
            onChange={() => onChange(o.value)}
          />
          {o.label}
        </label>
      ))}
    </div>
  );
}

/** A field that saves when the user leaves it or stops typing for a moment. */
export function Draft({
  value,
  onSave,
  area,
  wait = 0,
  ...p
}: {
  value: string;
  onSave: (v: string) => void;
  area?: boolean;
  /** Saves this many milliseconds after the last key. 0 waits until the field is left. */
  wait?: number;
} & Omit<ComponentProps<"input"> & ComponentProps<"textarea">, "value" | "onChange" | "ref">) {
  const [text, setText] = useState(value);
  const now = useRef({ text, value, onSave });
  now.current = { text, value, onSave };
  const dirty = useRef(false);
  useEffect(() => {
    if (!dirty.current) setText(value);
  }, [value]);
  const save = () => {
    if (!dirty.current) return;
    dirty.current = false;
    if (now.current.text !== now.current.value) now.current.onSave(now.current.text);
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: `text` restarts the clock
  useEffect(() => {
    if (!wait || !dirty.current) return;
    const t = setTimeout(save, wait);
    return () => clearTimeout(t);
  }, [text, wait]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: only when the field goes away
  useEffect(() => save, []);
  const shared = {
    ...p,
    value: text,
    onChange: (e: { target: { value: string } }) => {
      dirty.current = true;
      setText(e.target.value);
    },
    onBlur: save,
  };
  return area ? (
    <textarea {...(shared as ComponentProps<"textarea">)} className={cx("input", p.className)} />
  ) : (
    <input
      {...(shared as ComponentProps<"input">)}
      className={cx("input", p.className)}
      onKeyDown={(e) => {
        if (e.key === "Enter") e.currentTarget.blur();
        if (e.key === "Escape" && dirty.current) {
          e.stopPropagation();
          dirty.current = false;
          setText(value);
        }
      }}
    />
  );
}

/** A short piece of dyed thread. The name always stands beside it. */
export function Thread({ colour, hollow, size = 14 }: { colour: string; hollow?: boolean; size?: number }) {
  const c = dyed(colour, useDark());
  return (
    <svg
      width={6}
      height={size}
      viewBox="0 0 6 14"
      preserveAspectRatio="none"
      aria-hidden
      className="shrink-0"
    >
      <rect
        x={hollow ? 0.75 : 0}
        y={hollow ? 0.75 : 0}
        width={hollow ? 4.5 : 6}
        height={hollow ? 12.5 : 14}
        rx={1.5}
        fill={hollow ? "none" : c}
        stroke={hollow ? c : "none"}
        strokeWidth={1.5}
      />
      {!hollow && <path d="M0 4.5 6 1.5M0 9 6 6M0 13.5 6 10.5" stroke="var(--sheet)" strokeOpacity=".38" />}
    </svg>
  );
}

export function Fault({ error, action }: { error: AppError; action?: ReactNode }) {
  return (
    <div role="alert" className="flex gap-2 rounded-[3px] border border-fault bg-fault-wash p-3">
      <WarningCircle size={16} className="mt-px shrink-0 text-fault" />
      <div className="min-w-0 flex-1">
        <div className="selectable break-words">{error.message}</div>
        {error.hint && <div className="mt-0.5 break-words text-ink-2">{error.hint}</div>}
        {error.detail && error.detail !== error.message && (
          <details className="mt-1 text-12">
            <summary className="w-fit text-ink-2 hover:text-ink">Technical detail</summary>
            <pre className="selectable mt-1 max-h-40 overflow-auto font-sans break-words whitespace-pre-wrap text-ink-2">
              {error.detail}
            </pre>
            <button type="button" className="underline" onClick={() => copyText(error.detail ?? "")}>
              Copy detail
            </button>
          </details>
        )}
        {action && <div className="mt-2 flex gap-2">{action}</div>}
      </div>
    </div>
  );
}

export function Empty({ title, text, children }: { title: string; text?: ReactNode; children?: ReactNode }) {
  return (
    <div className="m-auto flex max-w-[400px] flex-col items-center gap-2 p-6 text-center">
      <h2 className="font-serif text-17">{title}</h2>
      {text && <p className="text-pretty text-ink-2">{text}</p>}
      {children && <div className="mt-2 flex flex-wrap justify-center gap-2">{children}</div>}
    </div>
  );
}

export const Spinner = ({ size = 14 }: { size?: number }) => (
  <CircleNotch size={size} className="spin shrink-0" aria-hidden />
);

export function Splitter({
  axis,
  label,
  onMove,
}: {
  axis: "x" | "y";
  label: string;
  onMove: (delta: number) => void;
}) {
  return (
    <div
      role="separator"
      aria-label={label}
      aria-orientation={axis === "x" ? "vertical" : "horizontal"}
      aria-valuenow={0}
      tabIndex={0}
      className={cx(
        "relative z-10 shrink-0 bg-line hover:bg-line-2",
        axis === "x"
          ? "w-px cursor-col-resize before:absolute before:-inset-x-[3px] before:inset-y-0"
          : "h-px cursor-row-resize before:absolute before:inset-x-0 before:-inset-y-[3px]",
      )}
      onPointerDown={(e) => {
        const el = e.currentTarget;
        el.setPointerCapture(e.pointerId);
        let last = axis === "x" ? e.clientX : e.clientY;
        const go = (m: PointerEvent) => {
          const now = axis === "x" ? m.clientX : m.clientY;
          onMove(now - last);
          last = now;
        };
        el.addEventListener("pointermove", go);
        el.addEventListener("lostpointercapture", () => el.removeEventListener("pointermove", go), {
          once: true,
        });
      }}
      onKeyDown={(e) => {
        const [back, on] = axis === "x" ? ["ArrowLeft", "ArrowRight"] : ["ArrowUp", "ArrowDown"];
        if (e.key !== back && e.key !== on) return;
        e.preventDefault();
        onMove(e.key === back ? -16 : 16);
      }}
    />
  );
}

/** Tab-like buttons inside a view. */
export function Tabs<V extends string>({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: V;
  options: { value: V; label: string }[];
  onChange: (v: V) => void;
}) {
  return (
    <div
      role="tablist"
      aria-label={label}
      className="flex h-full"
      onKeyDown={(e) => {
        const d = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
        if (!d) return;
        const i = (options.findIndex((o) => o.value === value) + d + options.length) % options.length;
        onChange((options[i] as { value: V }).value);
        (e.currentTarget.children[i] as HTMLElement).focus();
      }}
    >
      {options.map((o) => (
        <button
          key={o.value}
          type="button"
          role="tab"
          aria-selected={o.value === value}
          tabIndex={o.value === value ? 0 : -1}
          className="relative px-3 whitespace-nowrap text-ink-2 -outline-offset-2 hover:text-ink aria-selected:font-semibold aria-selected:text-ink aria-selected:after:absolute aria-selected:after:inset-x-3 aria-selected:after:bottom-0 aria-selected:after:h-[2px] aria-selected:after:bg-thread"
          onClick={() => onChange(o.value)}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}
