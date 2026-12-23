import { beforeAll, expect, test } from "bun:test";
import { readFileSync } from "node:fs";

import * as fc from "fast-check";

import { openProject } from "../../lib/belief";
import {
  type Edit,
  addProposition,
  addRevision,
  belongsTo,
  currentDocument,
  recordObservation,
  reviewContext,
  reviewRelationship,
  suggestContext,
  suggestRelationship,
  withdrawObservation,
} from "../../lib/people/annotations";
import { investigationView } from "../../lib/people/labels";
import type { Annotations, StoredBatch } from "../../lib/people/types";
import init from "../../wasm/belief_cli.js";

const example = (name: string) =>
  JSON.parse(readFileSync(`../examples/person-attributions/${name}.json`, "utf8"));
const batch = example("evidence") as NonNullable<StoredBatch["batch"]>;
const sources = batch.evidence!.filter((item) => item.subject);

beforeAll(() => init({ module_or_path: readFileSync("wasm/belief_cli_bg.wasm") }));

/** Rust reads the whole file again after every edit. */
function check(annotations: Annotations) {
  const { comparison } = openProject(
    JSON.stringify({
      schema: "belief_investigation_project",
      schemaVersion: 1,
      investigation: { id: "test", name: "Test", createdAt: "2026-01-01T00:00:00Z" },
      evidenceBatches: [{ importedAt: "2026-01-01T00:00:00Z", batch }],
      annotations,
    }),
  );
  return investigationView(comparison!);
}

const text = fc.string({ minLength: 1, maxLength: 20 }).filter((value) => Boolean(value.trim()));
const step = fc.record({
  // The last two depend on each other, so they come up more often.
  action: fc.oneof(
    fc.constantFrom("record", "correct", "withdraw", "propose", "relate", "review"),
    fc.constantFrom("scope", "accept"),
  ),
  pick: fc.nat(),
  other: fc.nat(),
  stance: fc.constantFrom("endorses", "endorses_negation", "suspends_judgment", "no_stance"),
  text,
  reason: text,
});
type Step = typeof step extends fc.Arbitrary<infer T> ? T : never;
const choose = <T>(items: T[], index: number): T | undefined => items[index % items.length];

/** What the form would send, or nothing when the page offers no such action. */
function edit(current: Annotations, proposition: string, move: Step): Edit | undefined {
  const document = currentDocument(current);
  const here = document.observations.filter((item) => belongsTo(document, item, proposition));
  const links = "propositions" in document ? document.relationships : [];
  const contexts = "propositions" in document ? (document.contextDistinctions ?? []) : [];
  const status = move.other % 2 ? "accepted" : "rejected";
  const record = (evidenceId: string | undefined, correcting?: string) => {
    const evidence = sources.find(({ id }) => id === evidenceId)!;
    const draft = {
      evidenceId: evidence.id,
      name: "Name",
      kind: "reported_position",
      stance: move.stance,
      passage: move.text,
      start: "0",
      end: String(move.text.length),
      observationScore: "",
      personScore: "",
      convictionScore: "",
      convictionBasis: "",
      expressedAt: "",
      publishedAt: "",
      discoveredAt: "",
      reviewedConflicts: false,
    };
    return recordObservation(current, evidence, draft, proposition, correcting);
  };
  switch (move.action) {
    case "record":
      return record(choose(sources, move.pick)!.id);
    case "correct": {
      const target = choose(here, move.pick);
      return target && record(target.evidenceId, target.id);
    }
    case "withdraw": {
      const target = choose(here, move.pick);
      return target && withdrawObservation(current, target.id);
    }
    case "propose":
      return addProposition(current, { text: move.text, scope: move.reason });
    case "relate": {
      if (!("propositions" in document)) return undefined;
      const others = document.propositions.filter(({ id }) => id !== proposition);
      const to = choose(others, move.other)?.id;
      const kind = "partial_overlap";
      const draft = { from: proposition, to: to!, kind, context: move.text, reasoning: move.text };
      return to ? suggestRelationship(current, { ...draft, confidence: "", note: "" }) : undefined;
    }
    case "review": {
      const link = choose(links, move.pick);
      return link && reviewRelationship(current, link.id, status, move.text);
    }
    case "scope": {
      const [first] = here;
      const second = here.find((item) => item.personId !== first!.personId);
      if (!first || !second) return undefined;
      const side = (id: string) => ({ text: `${move.text} ${id}`, scope: id, observations: [id] });
      return suggestContext(
        current,
        {
          dimension: "time",
          support: [first.id, second.id],
          reasoning: move.text,
          confidence: "",
          first: side(first.id),
          second: side(second.id),
          note: "",
        },
        proposition,
      );
    }
    case "accept": {
      // Refused once an assigned observation was corrected or withdrawn, and the page says so.
      const present = new Set(document.observations.map(({ id }) => id));
      const open = contexts.filter(
        ({ review, scopes }) =>
          review.status === "suggested" &&
          scopes.every(({ observationIds }) => observationIds.every((id) => present.has(id))),
      );
      const item = choose(open, move.pick);
      return item && reviewContext(current, item.id, status, move.text);
    }
  }
}

test("Rust accepts every edit the forms build, and no edit touches an earlier revision", () => {
  fc.assert(
    fc.property(fc.array(step, { minLength: 1, maxLength: 14 }), (steps) => {
      let current = example("attributions") as Annotations;
      let view = check(current);
      for (const move of steps) {
        const { proposition, people } = choose(view.propositions, move.other)!;
        const before = JSON.stringify(current);
        const change = edit(current, proposition.id, move);
        if (!change) continue;
        const next = addRevision(current, change, move.reason, proposition.id);
        expect(JSON.stringify(current)).toBe(before);

        const seen = check(next);
        expect(seen.revision).toBe((view.revision ?? 1) + 1);
        // The report of the revision before is now the last entry of the history.
        const history = seen.propositions.find((entry) => entry.proposition.id === proposition.id)!;
        expect(history.history.at(-1)!.people).toEqual(people);
        current = next;
        view = seen;
      }
    }),
    { seed: 1948, numRuns: 200 },
  );
}, 60_000);
