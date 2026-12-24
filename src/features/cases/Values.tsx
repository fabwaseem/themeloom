// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { cx, Draft } from "@/components/ui";
import { run, useProject } from "@/lib/actions";
import type { Attribute, Target } from "@/lib/ipc";

/** One value, with a field that fits its type. */
export function ValueField({ a, target, bare }: { a: Attribute; target: Target; bare?: boolean }) {
  const p = useProject();
  const value =
    p.values.find((v) => v.attributeId === a.id && v.targetKind === target.kind && v.targetId === target.id)
      ?.value ?? "";
  const save = (v: string) =>
    void run({
      op: "setValue",
      value: { attributeId: a.id, targetKind: target.kind, targetId: target.id, value: v.trim() },
    });
  const look = cx(bare && "bare", "h-[26px]");
  if (a.type === "Boolean")
    return (
      <select
        className={cx("input", look)}
        aria-label={a.name}
        value={value}
        onChange={(e) => save(e.target.value)}
      >
        <option value="" />
        <option value="true">Yes</option>
        <option value="false">No</option>
      </select>
    );
  const list =
    a.type === "Text" ? [...new Set(p.values.filter((v) => v.attributeId === a.id).map((v) => v.value))] : [];
  return (
    <>
      <Draft
        value={value}
        aria-label={a.name}
        className={look}
        type={a.type === "Date" ? "date" : a.type === "DateTime" ? "datetime-local" : "text"}
        inputMode={a.type === "Integer" ? "numeric" : a.type === "Float" ? "decimal" : undefined}
        list={list.length ? `values-${a.id}` : undefined}
        onSave={save}
      />
      {list.length > 0 && (
        <datalist id={`values-${a.id}`}>
          {list.map((v) => (
            <option key={v} value={v} />
          ))}
        </datalist>
      )}
    </>
  );
}

export function Values({ target }: { target: Target }) {
  const p = useProject();
  return (
    <div className="grid grid-cols-[minmax(0,2fr)_minmax(0,3fr)] items-center gap-x-2">
      {p.attributes.map((a) => (
        <div key={a.id} className="contents">
          <span className="truncate text-12 text-ink-2" title={a.name}>
            {a.name}
          </span>
          <ValueField a={a} target={target} bare />
        </div>
      ))}
    </div>
  );
}
