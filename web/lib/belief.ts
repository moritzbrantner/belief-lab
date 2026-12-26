import init, { explain_json, open_project_json } from "../wasm/belief_cli.js";

import type { ProjectReport } from "./people/types";

let ready: Promise<unknown> | undefined;

/** Loads the Rust pipeline once. It owns every policy, inference and attribution rule. */
export function loadBelief() {
  ready ??= init().catch((error: unknown) => {
    // A lost connection must not decide the rest of the visit.
    ready = undefined;
    throw error;
  });
  return ready;
}

export type Policy = Record<string, unknown>;
type Score = { value: number; semantics: string };

export type ExplainReport = {
  outcome: "explained" | "input_rejected";
  rejection: { stage: string; reason: string } | null;
  batch: {
    evidence: {
      id: string;
      class: string;
      subject: string | null;
      admission: { admitted: boolean; rejection_reasons: string[] };
    }[];
    import: { reason: string | null };
  } | null;
  inferences: {
    id: string;
    class: string;
    proposition: { subject: string; predicate: string; object: string };
    status: "derived" | "refused" | "not_run" | "no_belief";
    reason: string | null;
    belief: Score | null;
    judgments: {
      id: string;
      outcome: "supports" | "contradicts" | "unknown";
      confidence: Score;
      evidence: { evidence: string; purpose: string }[];
      selection: "selected" | "ignored_correlated" | "ignored_unknown" | null;
    }[];
    provenance: unknown;
  }[];
};

export function explain(evidence: string, judgments: string, policy: Policy) {
  return JSON.parse(explain_json(evidence, judgments, JSON.stringify(policy))) as ExplainReport;
}

const attributionPolicy = JSON.stringify({ BELIEF_POLICY_PROFILE: "semantic_research" });

/** Replays a whole investigation under the current rules, or throws when they refuse it. */
export function openProject(text: string) {
  return JSON.parse(open_project_json(text, attributionPolicy)) as ProjectReport;
}

export const messageOf = (error: unknown) =>
  error instanceof Error ? error.message : String(error);
