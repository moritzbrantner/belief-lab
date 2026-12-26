import type { Proposition } from "./words";

type EvidenceFile = {
  evidence: { id: string; class: string; subject?: string; parentEvidenceIds?: string[] }[];
};
type JudgmentFile = {
  inferences: {
    id: string;
    proposition: {
      subject: string;
      predicate: string;
      object: { entity?: string; text?: string; boolean?: boolean };
    };
    judgments: { evidence: { id: string }[] }[];
  }[];
};

export type LeftOut = {
  records: EvidenceFile["evidence"];
  /** Conclusions that no judgment is left for. */
  questions: (Proposition & { id: string })[];
};

/**
 * The files without the evidence a visitor switched off. What was derived from it, and the
 * judgments made from it, leave with it. Rust then decides about the rest as about any file.
 */
export function withoutEvidence(evidence: string, judgments: string, off: ReadonlySet<string>) {
  const left: LeftOut = { records: [], questions: [] };
  if (!off.size) return { evidence, judgments, left };

  const file = JSON.parse(evidence) as EvidenceFile;
  const gone = new Set(off);
  for (let size = 0; size !== gone.size;) {
    size = gone.size;
    for (const { id, parentEvidenceIds } of file.evidence) {
      if (parentEvidenceIds?.some((parent) => gone.has(parent))) gone.add(id);
    }
  }
  left.records = file.evidence.filter(({ id }) => gone.has(id));
  const kept = { ...file, evidence: file.evidence.filter(({ id }) => !gone.has(id)) };
  if (!judgments.trim()) return { evidence: JSON.stringify(kept), judgments, left };

  const script = JSON.parse(judgments) as JudgmentFile;
  const inferences = script.inferences.map((inference) => ({
    ...inference,
    judgments: inference.judgments.filter((judgment) =>
      judgment.evidence.every(({ id }) => !gone.has(id)),
    ),
  }));
  left.questions = inferences
    .filter((inference) => !inference.judgments.length)
    .map(({ id, proposition: { subject, predicate, object } }) => ({
      id,
      subject,
      predicate,
      object: String(object.entity ?? object.text ?? object.boolean),
    }));
  const asked = inferences.filter((inference) => inference.judgments.length);
  return {
    evidence: JSON.stringify(kept),
    judgments: JSON.stringify({ ...script, inferences: asked }),
    left,
  };
}

/** The line of a text that an error message names, or that holds the id it names. */
export function lineOf(text: string, reason: string) {
  const named = /line (\d+) column \d+/.exec(reason);
  if (named) return Number(named[1]);
  const id = (reason.match(/[^\s,()]+:[^\s,()]+/g) ?? []).find((part) =>
    text.includes(`"${part}"`),
  );
  return id && text.slice(0, text.indexOf(`"${id}"`)).split("\n").length;
}

/** Selects a line and brings it into view. */
export function showLine(field: HTMLTextAreaElement, line: number) {
  const lines = field.value.split("\n");
  const start = lines.slice(0, line - 1).join("\n").length + (line > 1 ? 1 : 0);
  field.focus();
  field.setSelectionRange(start, start + (lines[line - 1]?.length ?? 0));
  field.scrollTop = Math.max(0, (field.scrollHeight / lines.length) * (line - 4));
  field.scrollIntoView({ block: "center" });
}
