// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { Plus, X } from "@phosphor-icons/react";
import { Button, Field, IconButton } from "@/components/ui";
import { useProject } from "@/lib/actions";
import type { AttributeTest, Filter } from "@/lib/ipc";
import { emptyQuery } from "@/lib/store";
import { PickMany } from "./Pick";

const OPS: Record<string, string> = {
  is: "is",
  isNot: "is not",
  atLeast: "is at least",
  atMost: "is at most",
  contains: "contains",
  empty: "is empty",
};
const opsFor = (type?: string) =>
  type === "Boolean"
    ? ["is", "empty"]
    : type === "Text"
      ? ["is", "isNot", "contains", "empty"]
      : ["is", "isNot", "atLeast", "atMost", "empty"];

export const noFilter = emptyQuery.filter;
export const filtered = (f: Filter) =>
  f.sources.length + f.groups.length + f.cases.length + f.users.length + f.attributes.length;

/** Limits any question to sources, cases, coders and attributes. */
export function Filters({
  value,
  onChange,
  coders = true,
}: {
  value: Filter;
  onChange: (f: Filter) => void;
  coders?: boolean;
}) {
  const p = useProject();
  const put = (f: Partial<Filter>) => onChange({ ...value, ...f });
  const test = (i: number, t: Partial<AttributeTest>) =>
    put({ attributes: value.attributes.map((a, k) => (k === i ? { ...a, ...t } : a)) });
  const groups = p.sets.filter((s) => s.kind === "group");
  return (
    <div className="flex flex-col gap-2.5">
      <Field label="Sources">
        {() => (
          <PickMany
            label="Sources"
            options={p.sources}
            value={value.sources}
            onChange={(sources) => put({ sources })}
            none="All sources"
          />
        )}
      </Field>
      {groups.length > 0 && (
        <Field label="Groups">
          {() => (
            <PickMany
              label="Groups"
              options={groups}
              value={value.groups}
              onChange={(v) => put({ groups: v })}
              none="All groups"
            />
          )}
        </Field>
      )}
      {p.cases.length > 0 && (
        <Field label="Cases">
          {() => (
            <PickMany
              label="Cases"
              options={p.cases}
              value={value.cases}
              onChange={(cases) => put({ cases })}
              none="All cases"
            />
          )}
        </Field>
      )}
      {coders && p.users.length > 1 && (
        <Field label="Coders">
          {() => (
            <PickMany
              label="Coders"
              options={p.users}
              value={value.users}
              onChange={(users) => put({ users })}
              none="Everybody"
            />
          )}
        </Field>
      )}
      {p.attributes.length > 0 && (
        <div className="flex flex-col gap-1.5">
          <span className="text-12 text-ink-2">Attributes</span>
          {value.attributes.map((t, i) => {
            const a = p.attributes.find((x) => x.id === t.attribute);
            const known = [
              ...new Set(p.values.filter((v) => v.attributeId === t.attribute).map((v) => v.value)),
            ].sort();
            return (
              // biome-ignore lint/suspicious/noArrayIndexKey: tests have no identity of their own
              <div key={i} className="flex flex-col gap-1 rounded-[3px] border p-1.5">
                <div className="flex gap-1">
                  <select
                    className="input"
                    aria-label="Attribute"
                    value={t.attribute}
                    onChange={(e) => test(i, { attribute: e.target.value, op: "is", value: "" })}
                  >
                    {p.attributes.map((x) => (
                      <option key={x.id} value={x.id}>
                        {x.name}
                      </option>
                    ))}
                  </select>
                  <IconButton
                    label="Remove this limit"
                    onClick={() => put({ attributes: value.attributes.filter((_, k) => k !== i) })}
                  >
                    <X size={13} />
                  </IconButton>
                </div>
                <div className="flex gap-1">
                  <select
                    className="input"
                    aria-label="Comparison"
                    value={t.op}
                    onChange={(e) => test(i, { op: e.target.value })}
                  >
                    {opsFor(a?.type).map((o) => (
                      <option key={o} value={o}>
                        {OPS[o]}
                      </option>
                    ))}
                  </select>
                  {t.op !== "empty" &&
                    (a?.type === "Boolean" ? (
                      <select
                        className="input"
                        aria-label="Value"
                        value={t.value}
                        onChange={(e) => test(i, { value: e.target.value })}
                      >
                        <option value="">Choose</option>
                        <option value="true">Yes</option>
                        <option value="false">No</option>
                      </select>
                    ) : (
                      <input
                        className="input"
                        aria-label="Value"
                        type={a?.type === "Date" ? "date" : "text"}
                        list={`known-${i}`}
                        value={t.value}
                        onChange={(e) => test(i, { value: e.target.value })}
                      />
                    ))}
                  <datalist id={`known-${i}`}>
                    {known.map((v) => (
                      <option key={v} value={v} />
                    ))}
                  </datalist>
                </div>
              </div>
            );
          })}
          <Button
            className="self-start"
            onClick={() =>
              put({
                attributes: [
                  ...value.attributes,
                  { attribute: p.attributes[0]?.id ?? "", op: "is", value: "" },
                ],
              })
            }
          >
            <Plus size={13} /> Limit by attribute
          </Button>
        </div>
      )}
      {filtered(value) > 0 && (
        <Button look="plain" className="self-start text-ink underline" onClick={() => onChange(noFilter)}>
          Clear limits
        </Button>
      )}
    </div>
  );
}

/** Tests without a value would match nothing, so they wait until they are filled in. */
export const ready = (f: Filter): Filter => ({
  ...f,
  attributes: f.attributes.filter((t) => t.op === "empty" || t.value.trim()),
});
