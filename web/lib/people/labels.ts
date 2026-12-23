import type { ComparisonReport, InvestigationReport, ReportedScore } from "./types";

export const stances = [
  ["endorses", "Endorses P"],
  ["endorses_negation", "Endorses not-P"],
  ["suspends_judgment", "Explicitly suspends judgment"],
  ["no_stance", "No stance in this passage"],
] as const;

export const kinds = [
  ["explicit_endorsement", "Explicit endorsement"],
  ["reported_position", "Reported position"],
  ["inferred_belief", "Inferred belief"],
  ["quotation_or_criticism", "Quotation / criticism (not endorsement)"],
] as const;

export const dimensions = [
  ["time", "Time or period"],
  ["population", "Population"],
  ["location", "Location"],
  ["condition", "Condition"],
  ["term_meaning", "Meaning of a term"],
] as const;

export const statusLabels: Record<string, string> = {
  assessed: "Reviewed documented stance",
  unassessed: "Stance evidence recorded, not yet assessed",
  conflicted: "Conflicted: opposing stances that may overlap in time",
  differs_over_time:
    "Opposing stances at different times, which is not by itself proof of a change of mind",
  no_stance_evidence: "No evidence of a stance. This is unknown, not indecision",
};

export const relationshipKinds: Record<string, string> = {
  implication: "implies",
  equivalence: "may be equivalent to",
  partial_overlap: "partially overlaps",
};

const find = (options: readonly (readonly [string, string])[], value: string) =>
  options.find(([id]) => id === value)?.[1] ?? value;

export const stanceLabel = (value: string | null | undefined) =>
  value ? find(stances, value) : "Not assessed";
export const dimensionLabel = (value: string) => find(dimensions, value).toLowerCase();
export const words = (value: string) => value.replaceAll("_", " ");

const number = (value: number) => value.toLocaleString("en", { maximumFractionDigits: 3 });

export function scoreLabel(score: ReportedScore | null) {
  if (!score) return "Unknown, insufficient evidence";
  const by = score.assessedBy ?? score.assessed_by;
  const source =
    by === "scripted_example"
      ? "scripted example"
      : by === "analyst"
        ? "analyst assessment"
        : "unspecified assessor";
  return `${number(score.value)}, ${source}`;
}

/** Seconds are only for display. The report keeps exact rational media time. */
export const seconds = (time: { pts: number; timebase: { num: number; den: number } }) =>
  `${number((time.pts * time.timebase.num) / time.timebase.den)} s`;

/** Reports on one proposition read like an investigation that has only that one. */
export function investigationView(report: ComparisonReport): InvestigationReport {
  if (report.report === "person_belief_investigation") return report;
  const { proposition, people, history = [], supersedes = {} } = report;
  return {
    report: "person_belief_investigation",
    revision: report.revision,
    revision_reason: report.revision_reason,
    propositions: [
      { proposition, people, history, supersedes, context_review: [], scoped_from: null },
    ],
    relationships: [],
    relationship_history: [],
    context_distinctions: [],
    context_distinction_history: [],
  };
}

export const propositionText = (view: InvestigationReport, id: string | undefined) =>
  view.propositions.find((entry) => entry.proposition.id === id)?.proposition.text ?? id ?? "";
