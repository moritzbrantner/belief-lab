import { expect, test } from "bun:test";
import { readFileSync, readdirSync } from "node:fs";

import type { ExplainReport } from "../../lib/belief";
import { exampleGroups, exampleText } from "../../lib/evidence-text";
import { readExamples } from "../../lib/examples";
import { lineOf, withoutEvidence } from "../../lib/inputs";
import { languages } from "../../lib/language";
import { reasonText, statement, words } from "../../lib/words";

const root = "../fixtures/explain";
const examples = readExamples();
const reports = examples.flatMap(({ id }) =>
  readdirSync(`${root}/${id}/expected`)
    .filter((name) => name.endsWith(".json"))
    .map((name) => JSON.parse(readFileSync(`${root}/${id}/expected/${name}`, "utf8"))),
) as ExplainReport[];

test.each(languages.map(([language]) => language))(
  "every example, reason and statement has words in %s",
  (language) => {
    const grouped = Object.values(exampleGroups).flat();
    expect(grouped.toSorted()).toEqual(examples.map(({ id }) => id).toSorted());
    for (const { id, presets } of examples) {
      expect(exampleText[language][id], id).toBeDefined();
      for (const run of presets) expect(words[language].runs[run.id], run.id).toBeDefined();
    }
    for (const { rejection, batch, inferences } of reports) {
      const reasons = [
        rejection?.reason,
        batch?.import.reason,
        ...(batch?.evidence ?? []).flatMap(({ admission }) => admission.rejection_reasons),
        ...inferences.map(({ reason }) => reason),
      ];
      for (const reason of reasons) {
        if (reason) expect(reasonText(language, reason), reason).toBeDefined();
      }
      for (const { proposition } of inferences) {
        expect(words[language].statements[proposition.predicate]).toBeDefined();
        expect(statement(language, proposition)).not.toMatch(/[{}_]/);
      }
      for (const { class: kind } of batch?.evidence ?? []) {
        expect(words[language].terms[kind], kind).toBeDefined();
      }
    }
  },
);

const read = (name: string) => readFileSync(`${root}/${name}.json`, "utf8");

test("evidence that is switched off takes along what was made from it", () => {
  const evidence = read("semantic-research/evidence");
  const judgments = read("semantic-research/judgments");
  expect(withoutEvidence(evidence, judgments, new Set())).toMatchObject({ evidence, judgments });

  const source = withoutEvidence(evidence, judgments, new Set(["evidence:transcript:1"]));
  expect(JSON.parse(source.evidence).evidence).toEqual([]);
  expect(JSON.parse(source.judgments).inferences).toEqual([]);
  expect(source.left.records.map(({ id }) => id)).toEqual([
    "evidence:transcript:1",
    "evidence:entity:1",
  ]);
  expect(source.left.questions).toMatchObject([{ predicate: "prefers_customization" }]);

  const name = withoutEvidence(evidence, judgments, new Set(["evidence:entity:1"]));
  expect(JSON.parse(name.evidence).evidence).toHaveLength(1);
});

test("a message is traced to its line", () => {
  expect(lineOf("", "missing field at line 31 column 1")).toBe(31);
  expect(lineOf('{\n  "id": "evidence:a:1"\n}', "evidence evidence:a:1 is wrong")).toBe(2);
  expect(lineOf("{}", "unsupported version")).toBeFalsy();
});
