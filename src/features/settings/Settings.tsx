// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { useQuery } from "@tanstack/react-query";
import { type ReactNode, useState } from "react";
import { Button, Check, Choice, cx, Dialog, Draft, Fault, Field, Spinner } from "@/components/ui";
import {
  editProject,
  editUser,
  exportProject,
  fail,
  projectNow,
  run,
  saveSettings,
  useInfo,
  useProject,
  work,
} from "@/lib/actions";
import { plural } from "@/lib/format";
import { type AppError, type Assist, api, asError } from "@/lib/ipc";
import { VAULT } from "@/lib/platform";
import { say, show } from "@/lib/store";

type Page = "reading" | "project" | "suggestions" | "data" | "about";
const PAGES: { id: Page; label: string }[] = [
  { id: "reading", label: "Appearance" },
  { id: "project", label: "Project and coders" },
  { id: "suggestions", label: "Suggestions" },
  { id: "data", label: "Your data" },
  { id: "about", label: "About" },
];

export function Settings({ page, open }: { page?: string; open: boolean }) {
  const pages = PAGES.filter((p) => open || p.id !== "project");
  const [at, setAt] = useState<Page>(pages.find((p) => p.id === page)?.id ?? "reading");
  const Body = {
    reading: Reading,
    project: ProjectPage,
    suggestions: Suggestions,
    data: Data,
    about: About,
  }[at];
  return (
    <Dialog title="Settings" width={760} height={540}>
      <div className="-m-4 flex h-[calc(100%+32px)] min-h-0">
        <nav aria-label="Settings" className="flex w-[176px] shrink-0 flex-col gap-px border-r bg-panel p-2">
          {pages.map((p) => (
            <button
              key={p.id}
              type="button"
              data-first={p.id === at || undefined}
              aria-current={p.id === at}
              className="row px-2 text-left -outline-offset-2"
              onClick={() => setAt(p.id)}
            >
              {p.label}
            </button>
          ))}
        </nav>
        <div className="min-w-0 flex-1 overflow-auto p-5">
          <Body key={at} />
        </div>
      </div>
    </Dialog>
  );
}

const Part = ({ title, children, className }: { title: string; children: ReactNode; className?: string }) => (
  <section className={cx("mb-6 flex flex-col items-start gap-2.5", className)}>
    <h2 className="font-serif text-17">{title}</h2>
    {children}
  </section>
);

function Reading() {
  const { settings: s } = useInfo();
  return (
    <>
      <Part title="Theme">
        <Choice
          label="Theme"
          value={s.theme}
          options={[
            { value: "system", label: "Like the system" },
            { value: "light", label: "Linen" },
            { value: "dark", label: "Charcoal" },
          ]}
          onChange={(theme) => void saveSettings({ theme })}
        />
      </Part>
      <Part title="Reading">
        <Field label={`Text size, ${s.textSize} px`}>
          {(id) => (
            <input
              id={id}
              type="range"
              min={13}
              max={28}
              step={1}
              className="w-[240px] accent-[var(--thread)]"
              value={s.textSize}
              onChange={(e) => void saveSettings({ textSize: Number(e.target.value) })}
            />
          )}
        </Field>
        <Field label="Width of the text">
          {() => (
            <Choice
              label="Width of the text"
              value={s.column}
              options={[
                { value: "narrow", label: "Narrow" },
                { value: "medium", label: "Medium" },
                { value: "wide", label: "Wide" },
              ]}
              onChange={(column) => void saveSettings({ column })}
            />
          )}
        </Field>
        <Check
          label="Tint coded words"
          hint="Without it, only the threads in the margin show codes."
          checked={s.tint}
          onChange={(e) => void saveSettings({ tint: e.target.checked })}
        />
        <Check
          label="Number the paragraphs"
          checked={s.lineNumbers}
          onChange={(e) => void saveSettings({ lineNumbers: e.target.checked })}
        />
        <p className="max-w-[58ch] font-serif leading-[1.6]" style={{ fontSize: s.textSize }}>
          “I came to fix a lamp, and I stayed for the people.”
        </p>
      </Part>
    </>
  );
}

function ProjectPage() {
  const p = useProject();
  const [name, setName] = useState("");
  const add = async () => {
    if (!name.trim()) return;
    if (
      await run(
        { op: "saveUser", user: { id: "", name: name.trim(), initials: "" } },
        `${name.trim()} added as a coder.`,
      )
    )
      setName("");
  };
  return (
    <>
      <Part title="Project">
        <Field label="Name" className="w-full">
          {(id) => <Draft id={id} value={p.project.name} onSave={(v) => void editProject({ name: v })} />}
        </Field>
        <Field label="Research question or notes" className="w-full">
          {(id) => (
            <Draft
              id={id}
              area
              rows={3}
              value={p.project.description}
              onSave={(v) => void editProject({ description: v })}
            />
          )}
        </Field>
      </Part>
      <Part title="Coders">
        <p className="text-pretty text-ink-2">New codings belong to the coder who is chosen here.</p>
        <div className="w-full">
          {p.users.map((u) => (
            <div key={u.id} className="flex items-center gap-2 border-b py-1">
              <input
                type="radio"
                name="coder"
                aria-label={`${u.name} is coding now`}
                className="accent-[var(--thread)]"
                checked={u.id === p.project.userId}
                onChange={() => void run({ op: "setCoder", userId: u.id }, `${u.name} is coding now.`)}
              />
              <Draft
                value={u.name}
                aria-label="Name"
                className="bare flex-1"
                onSave={(v) => void editUser(u.id, { name: v })}
              />
              <Draft
                value={u.initials}
                maxLength={3}
                aria-label={`Initials of ${u.name}`}
                className="bare !w-[52px]"
                onSave={(v) => void editUser(u.id, { initials: v })}
              />
              <Button
                look="plain"
                disabled={p.users.length < 2 || u.id === p.project.userId}
                title={u.id === p.project.userId ? "Choose another coder first" : undefined}
                onClick={() =>
                  void run({ op: "deleteUser", userId: u.id }, `${u.name} and their codings removed.`)
                }
              >
                Remove
              </Button>
            </div>
          ))}
        </div>
        <form
          className="flex w-full max-w-[340px] gap-1.5"
          onSubmit={(e) => {
            e.preventDefault();
            void add();
          }}
        >
          <input
            className="input"
            aria-label="Name of the new coder"
            placeholder="Name of another coder"
            value={name}
            onChange={(e) => setName(e.target.value)}
          />
          <Button type="submit" disabled={!name.trim()}>
            Add coder
          </Button>
        </form>
        <Button onClick={() => show({ type: "colleague" })}>Add a colleague's coding from a file…</Button>
      </Part>
    </>
  );
}

const SENDS: Record<Assist["provider"], string> = {
  ollama:
    "The text and your code definitions go to Ollama, a program on this computer. Nothing leaves the computer, as long as the model you choose runs here and not in Ollama's cloud.",
  openai:
    "The text and your code definitions are sent to the address below. Names, places and health details in an interview go with them. Check that your consent forms, your ethics approval and the service's terms allow this.",
  anthropic:
    "The text and your code definitions are sent to Anthropic. Names, places and health details in an interview go with them. Anthropic keeps requests to its newest models for 30 days. Check that your consent forms and your ethics approval allow this.",
};

function Suggestions() {
  const { settings } = useInfo();
  const a = settings.assist;
  const put = (c: Partial<Assist>) => saveSettings({ assist: { ...a, ...c } });
  const [key, setKey] = useState("");
  const [error, setError] = useState<AppError | null>(null);
  const has = useQuery({
    queryKey: ["key", a.provider],
    queryFn: () => api.hasKey(a.provider),
    enabled: a.provider !== "ollama",
  });
  const models = useQuery({
    queryKey: ["ollama"],
    queryFn: api.ollamaModels,
    enabled: a.on && a.provider === "ollama",
    retry: false,
  });
  const save = async (k: string) => {
    setError(null);
    try {
      await api.setKey(a.provider, k);
      setKey("");
      await has.refetch();
      say(k ? `Key saved in ${VAULT}.` : "Key removed.");
    } catch (e) {
      setError(asError(e));
    }
  };
  return (
    <Part title="Suggestions from a language model">
      <Check
        label="Offer suggestions"
        hint="Off unless you turn it on. Nothing is ever coded until you accept it, one suggestion at a time."
        checked={a.on}
        onChange={(e) => void put({ on: e.target.checked })}
      />
      {a.on && (
        <>
          <Choice
            label="Where the model runs"
            value={a.provider}
            options={[
              { value: "ollama", label: "On this computer" },
              { value: "anthropic", label: "Claude, own key" },
              { value: "openai", label: "Other service, own key" },
            ]}
            onChange={(provider) => void put({ provider, agreed: "" })}
          />
          <div className="w-full rounded-[3px] border border-line-2 bg-raised p-3">
            <h3>What is sent, and where</h3>
            <p className="mt-1 mb-2.5 max-w-[68ch] text-pretty">{SENDS[a.provider]}</p>
            <Check
              label={a.provider === "ollama" ? "I understand" : "I may send this participant data"}
              checked={a.agreed === a.provider}
              onChange={(e) => void put({ agreed: e.target.checked ? a.provider : "" })}
            />
          </div>
          {error && <Fault error={error} />}
          {a.provider === "ollama" ? (
            models.isPending ? (
              <p className="flex items-center gap-2">
                <Spinner /> Looking for Ollama
              </p>
            ) : models.data?.length ? (
              <Field label="Model" className="w-[320px]">
                {(id) => (
                  <select
                    id={id}
                    className="input"
                    value={a.ollamaModel}
                    onChange={(e) => void put({ ollamaModel: e.target.value })}
                  >
                    <option value="">Choose a model</option>
                    {models.data.map((m) => (
                      <option key={m}>{m}</option>
                    ))}
                  </select>
                )}
              </Field>
            ) : (
              <Fault
                error={
                  models.error
                    ? asError(models.error)
                    : {
                        kind: "network",
                        message: "Ollama has no models yet.",
                        hint: "Download one in Ollama, then look again.",
                      }
                }
                action={
                  <div className="flex gap-1.5">
                    <Button onClick={() => void models.refetch()}>Look again</Button>
                    <Button onClick={() => void api.openPage("ollama").catch(fail)}>Get Ollama</Button>
                  </div>
                }
              />
            )
          ) : (
            <>
              {a.provider === "openai" && (
                <Field
                  label="Address"
                  hint="Any service that speaks the OpenAI chat format."
                  className="w-full"
                >
                  {(id) => (
                    <Draft id={id} value={a.openaiUrl} onSave={(openaiUrl) => void put({ openaiUrl })} />
                  )}
                </Field>
              )}
              <Field label="Model" className="w-[320px]">
                {(id) =>
                  a.provider === "openai" ? (
                    <Draft
                      key="o"
                      id={id}
                      value={a.openaiModel}
                      onSave={(openaiModel) => void put({ openaiModel })}
                    />
                  ) : (
                    <Draft
                      key="a"
                      id={id}
                      value={a.anthropicModel}
                      onSave={(anthropicModel) => void put({ anthropicModel })}
                    />
                  )
                }
              </Field>
              <form
                className="flex w-full items-end gap-1.5"
                onSubmit={(e) => {
                  e.preventDefault();
                  if (key.trim()) void save(key.trim());
                }}
              >
                <Field
                  label={has.data ? "Your key is saved. Enter another to replace it." : "Your key"}
                  className="w-[320px]"
                >
                  {(id) => (
                    <input
                      id={id}
                      type="password"
                      autoComplete="off"
                      className="input"
                      value={key}
                      onChange={(e) => setKey(e.target.value)}
                    />
                  )}
                </Field>
                <Button type="submit" disabled={!key.trim()}>
                  Save key
                </Button>
                {has.data && <Button onClick={() => void save("")}>Remove key</Button>}
              </form>
              <p className="text-12 text-ink-2">Keys are kept in {VAULT}, never in your projects.</p>
            </>
          )}
        </>
      )}
    </Part>
  );
}

function Data() {
  const info = useInfo();
  const everything = async () => {
    const path = await api.pickSave("zip", "Themeloom export.zip").catch((e) => (fail(e), null));
    if (!path) return;
    const n = await work("Writing all projects", (job, tick) => api.exportEverything(path, job, tick));
    if (n !== null) say(`${plural(n, "project")} saved.`, { path });
  };
  return (
    <>
      <Part title="Where it is">
        <p className="text-pretty">
          Everything stays on this computer. Each project is a folder with its database and its files.
        </p>
        <p className="selectable max-w-full font-sans break-all text-ink-2">{info.dataDir}</p>
        <Button onClick={() => void api.showDataFolder().catch(fail)}>Open the folder</Button>
      </Part>
      <Part title="Take it with you">
        <p className="text-pretty">
          Saves every project as a REFI-QDA file, which NVivo, ATLAS.ti, MAXQDA and others can read, in one
          zip archive.
        </p>
        <div className="flex flex-wrap gap-1.5">
          <Button onClick={() => void everything()}>Export all projects…</Button>
          {projectNow() && <Button onClick={() => void exportProject()}>Export this project…</Button>}
        </div>
      </Part>
      {projectNow() && (
        <Part title="Earlier versions">
          <p className="text-pretty">
            Themeloom copies a project the first time you open it each day, and keeps the last twelve copies.
          </p>
          <Button onClick={() => show({ type: "backups" })}>Show earlier versions…</Button>
        </Part>
      )}
    </>
  );
}

function PageLink({ page, children }: { page: Parameters<typeof api.openPage>[0]; children: string }) {
  return (
    <button
      type="button"
      className="underline hover:text-ink"
      onClick={() => void api.openPage(page).catch(fail)}
    >
      {children}
    </button>
  );
}

function About() {
  const info = useInfo();
  const [found, setFound] = useState<string | null>(null);
  const [error, setError] = useState<AppError | null>(null);
  const look = async () => {
    setError(null);
    try {
      const u = await api.checkUpdate();
      setFound(u ? u.version : "");
    } catch (e) {
      setError(asError(e));
    }
  };
  return (
    <>
      <Part title="Themeloom">
        <p>Version {info.version}</p>
        <p className="max-w-[62ch] text-pretty text-ink-2">
          Themeloom sends no usage data. It uses the network only for suggestions you ask for
          {info.updates && " and to look for updates"}.
        </p>
        <p className="max-w-[62ch] text-pretty text-ink-2">
          PDF pages are read with PDFium (BSD licence). Texts are set in Newsreader and Figtree (SIL Open Font
          License). Projects are exchanged in the open REFI-QDA standard.
        </p>
        {!info.updates && (
          <p className="max-w-[62ch] text-pretty text-ink-2">This version does not look for updates.</p>
        )}
        <p className="max-w-[62ch] text-pretty text-ink-2">
          Made by Waseem Anjum, <PageLink page="maker">fabwaseem.com</PageLink>. Copyright © 2026 Waseem
          Anjum. Free software under the{" "}
          <PageLink page="licence">GNU Affero General Public License 3.0</PageLink>, with no warranty. The{" "}
          <PageLink page="source">source code is on GitHub</PageLink>.
        </p>
        <div className="flex flex-wrap gap-2">
          <Button onClick={() => show({ type: "shortcuts" })}>Keyboard shortcuts</Button>
          <Button onClick={() => void api.openPage("notices").catch(fail)}>Third-party notices</Button>
          <Button onClick={() => void api.openPage("refi").catch(fail)}>About REFI-QDA</Button>
        </div>
      </Part>
      {info.updates && (
        <Part title="Updates">
          <Check
            label="Look for updates when Themeloom starts"
            checked={info.settings.checkUpdates}
            onChange={(e) => void saveSettings({ checkUpdates: e.target.checked })}
          />
          {found ? (
            <Button look="main" onClick={() => void api.installUpdate().catch((e) => setError(asError(e)))}>
              Install version {found}
            </Button>
          ) : (
            <Button onClick={() => void look()}>Look now</Button>
          )}
          {found === "" && <p role="status">You have the newest version.</p>}
          {error && <Fault error={error} />}
        </Part>
      )}
    </>
  );
}
