"use client";

import { useEffect, useRef, useState } from "react";

import { loadBelief, messageOf, openProject } from "../../lib/belief";
import { fetchExample, mebibyte, pretty } from "../../lib/files";
import { type Edit, addRevision, parseAnnotations } from "../../lib/people/annotations";
import { investigationView } from "../../lib/people/labels";
import { type Saved, type Storage, openStorage } from "../../lib/people/storage";
import type {
  Annotations,
  ComparisonReport,
  EvidenceRecord,
  Investigation,
  Project,
  StoredBatch,
} from "../../lib/people/types";
import { sessionToken } from "../../lib/session";

export const ready = "Comparison ready.";
const empty = "Add a producer evidence batch and a proposition to begin.";

type Shown = {
  investigation?: Investigation;
  /** Evidence and annotations stay text, so an unfinished edit is never lost. */
  evidence: string;
  annotations: string;
  report?: ComparisonReport;
};

const parseBatches = (text: string) => (text.trim() ? (JSON.parse(text) as StoredBatch[]) : []);
const now = () => new Date().toISOString();

function attempt<T>(read: () => T): T | undefined {
  try {
    return read();
  } catch {
    return undefined;
  }
}

function newId(name: string) {
  const slug = name
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 40);
  const random = [...crypto.getRandomValues(new Uint8Array(3))];
  const suffix = random.map((byte) => byte.toString(16).padStart(2, "0")).join("");
  return `${slug || "investigation"}-${suffix}`;
}

function projectText(
  investigation: Investigation | undefined,
  evidenceBatches: StoredBatch[],
  annotations: Annotations | null,
) {
  if (!investigation) throw new Error("Open or start an investigation first.");
  const project: Project = {
    schema: "belief_investigation_project",
    schemaVersion: 1,
    investigation,
    evidenceBatches,
    annotations,
  };
  return pretty(project);
}

async function readFile(file: File, limit = 1) {
  if (file.size > limit * mebibyte) throw new Error(`A file must be at most ${limit} MiB.`);
  return file.text();
}

/** One investigation on screen, checked by Rust after every change and saved afterwards. */
export function useInvestigation() {
  const storage = useRef<Storage>(null);
  const started = useRef(false);
  const [usable, setUsable] = useState(false);
  const [storageLabel, setStorageLabel] = useState("");
  const [saved, setSaved] = useState<Saved[]>([]);
  const [shown, setShown] = useState<Shown>({ evidence: "", annotations: "" });
  const [selected, setProposition] = useState<string>();
  const [reason, setReason] = useState("");
  const [message, setMessage] = useState<{ text: string; failed?: boolean }>({
    text: "Loading the Rust attribution pipeline…",
  });

  const batches = attempt(() => parseBatches(shown.evidence)) ?? [];
  const annotations = attempt(() => parseAnnotations(shown.annotations));
  const evidence: EvidenceRecord[] = batches.flatMap((entry) => entry.batch?.evidence ?? []);
  const view = shown.report && investigationView(shown.report);
  const ids = view?.propositions.map((entry) => entry.proposition.id) ?? [];
  const proposition = selected && ids.includes(selected) ? selected : ids[0];

  const succeed = (text = ready) => setMessage({ text });
  const fail = (error: unknown) => setMessage({ text: messageOf(error), failed: true });
  const guard = async (action: () => unknown) => {
    try {
      await action();
      return true;
    } catch (error) {
      fail(error);
      return false;
    }
  };

  const list = async () => {
    const found = (await storage.current?.list()) ?? [];
    setSaved(found.toSorted((left, right) => left.name.localeCompare(right.name)));
    return found;
  };
  const save = async (text: string) => {
    await storage.current?.put(JSON.parse(text) as Project, text);
    await list();
  };
  const saveLater = (text: string) => {
    save(text).catch((error: unknown) =>
      fail(new Error(`Saved state may be stale: ${messageOf(error)}`)),
    );
  };

  /** Replaces what is on screen, unless Rust refuses the project. */
  const show = (text: string) => {
    const { comparison } = openProject(text);
    const project = JSON.parse(text) as Project;
    setShown({
      investigation: project.investigation,
      evidence: pretty(project.evidenceBatches),
      annotations: project.annotations ? pretty(project.annotations) : "",
      report: comparison ?? undefined,
    });
    succeed(comparison ? ready : empty);
    return comparison;
  };
  const open = async (id: string) => {
    const text = await storage.current?.get(id);
    if (!text) throw new Error(`Saved investigation ${id} was not found.`);
    show(text);
  };
  const start = async (name: string, imported: StoredBatch[], notes: Annotations | null) => {
    const text = projectText({ id: newId(name), name, createdAt: now() }, imported, notes);
    show(text);
    await save(text);
  };
  const startExample = async () => {
    const [batch, notes] = await Promise.all(
      ["evidence", "attributions"].map((name) =>
        fetchExample(`examples/person-attributions/${name}.json`),
      ),
    );
    await start(
      "Two-person example",
      [{ importedAt: now(), batch: JSON.parse(batch!) as StoredBatch["batch"] }],
      JSON.parse(notes!) as Annotations,
    );
  };

  useEffect(() => {
    if (started.current) return;
    started.current = true;
    void guard(async () => {
      await loadBelief().catch((error: unknown) => {
        throw new Error(
          `The page could not load. Check your connection and reload it. (${messageOf(error)})`,
        );
      });
      setUsable(true);
      storage.current = openStorage(sessionToken());
      setStorageLabel(storage.current.label);
      const found = await list();
      const latest = found.toSorted((left, right) =>
        (right.updatedAt ?? "").localeCompare(left.updatedAt ?? ""),
      )[0];
      await (latest ? open(latest.id) : startExample());
    });
  }, []);

  /** Checks annotations against the evidence on screen and shows the result. */
  const apply = (next: Annotations | null) => {
    const text = projectText(shown.investigation, parseBatches(shown.evidence), next);
    const { comparison } = openProject(text);
    if (!comparison) throw new Error("Open person-attribution annotations first.");
    setShown({ ...shown, annotations: pretty(next), report: comparison });
    succeed();
    return text;
  };

  /** Appends an edit as a new revision. Returns whether Rust accepted it. */
  const commit = (edit: (current: Annotations | null) => Edit) => {
    try {
      const previous = parseAnnotations(shown.annotations);
      saveLater(apply(addRevision(previous, edit(previous), reason, proposition)));
      setReason("");
      return true;
    } catch (error) {
      fail(error);
      return false;
    }
  };

  return {
    usable,
    storageLabel,
    saved,
    shown,
    batches,
    annotations,
    evidence,
    view,
    proposition,
    setProposition,
    reason,
    setReason,
    message,
    fail,
    guard,
    commit,
    open: (id: string) => guard(() => open(id)),
    startExample: () => guard(startExample),
    startNew: (name: string) =>
      guard(async () => {
        if (!name.trim()) throw new Error("Name the new investigation.");
        await start(name.trim(), [], null);
      }),
    /** Text typed into the editors counts only after a comparison. */
    editText: (field: "evidence" | "annotations", text: string) =>
      setShown({ ...shown, [field]: text, report: undefined }),
    compare: () => {
      try {
        saveLater(apply(parseAnnotations(shown.annotations)));
      } catch (error) {
        setShown({ ...shown, report: undefined });
        fail(error);
      }
    },
    addEvidence: (file: File) =>
      guard(async () => {
        const batch = JSON.parse(await readFile(file)) as StoredBatch["batch"];
        const next = [...parseBatches(shown.evidence), { importedAt: now(), batch }];
        const notes = parseAnnotations(shown.annotations);
        const text = projectText(shown.investigation, next, notes);
        const comparison = show(text);
        await save(text);
        if (!comparison) succeed("Evidence batch added.");
      }),
    importAnnotations: (file: File) =>
      guard(async () => save(apply(parseAnnotations(await readFile(file))))),
    exportProject: () => {
      const notes = parseAnnotations(shown.annotations);
      const text = projectText(shown.investigation, parseBatches(shown.evidence), notes);
      openProject(text);
      return { name: `${shown.investigation?.id}.belief-project.json`, text: `${text}\n` };
    },
    importProject: (file: File) =>
      guard(async () => {
        const project = JSON.parse(await readFile(file, 4)) as Project;
        openProject(JSON.stringify(project));
        const { investigation } = project;
        const exists = (await storage.current?.list())?.some(({ id }) => id === investigation.id);
        // Both are kept unless the visitor explicitly chooses to replace the saved one.
        const question = `Replace the saved investigation “${investigation.name}” with the imported file? Cancel imports it as a separate copy.`;
        if (exists && !window.confirm(question)) {
          project.investigation = {
            ...investigation,
            id: newId(investigation.name),
            name: `${investigation.name} (imported copy)`,
          };
        }
        const text = pretty(project);
        show(text);
        await save(text);
      }),
    remove: () =>
      guard(async () => {
        const { investigation } = shown;
        const question = `Delete the saved investigation “${investigation?.name}”? Export it first to keep a copy.`;
        if (!investigation || !window.confirm(question)) return;
        await storage.current?.remove(investigation.id);
        const [next] = await list();
        await (next ? open(next.id) : startExample());
      }),
    exportAnnotations: () => {
      const text = projectText(
        shown.investigation,
        parseBatches(shown.evidence),
        parseAnnotations(shown.annotations),
      );
      if (!openProject(text).comparison) {
        throw new Error("Open person-attribution annotations first.");
      }
      return `${pretty(JSON.parse(shown.annotations))}\n`;
    },
  };
}

export type InvestigationLab = ReturnType<typeof useInvestigation>;
