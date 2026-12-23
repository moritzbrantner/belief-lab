import history from "../../.performance/results.json";
import stance from "../../.performance/stance-results.json";

/** The run over the Russell-Copleston debate, scored against owner-approved expectations. */
export const stanceRun = stance;
export type StanceModel = (typeof stance.models)[number];
export type StanceRow = StanceModel["floors"][number];

export type Measure = "project_bytes" | "checked_observations";
export type HistoryRow = Record<Measure, number> & {
  revisions: number;
  current_observations: number;
  report_bytes: number;
};
/** Exact counts. CI repeats them and requires the same values. */
export const histories = history as { id: string; results: HistoryRow[] }[];

export const historyLabels: Record<string, string> = {
  record: "Each revision adds a statement",
  correct: "Each revision corrects a statement",
};
