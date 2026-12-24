import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";

import { stanceRun } from "../../lib/benchmarks";

const readme = readFileSync("../README.md", "utf8");
/** The cells of the table that follows a sentence, without bold marks. */
const tableAfter = (text: string) =>
  readme
    .slice(readme.indexOf(text))
    .split("\n\n")[1]!
    .split("\n")
    .slice(2)
    .map((row) =>
      row
        .replaceAll("*", "")
        .split("|")
        .slice(1, -1)
        .map((cell) => cell.trim()),
    );

test("the benchmarks page repeats the scored run in the README", () => {
  const summary = tableAfter(`Run of ${stanceRun.run}`);
  const sweep = tableAfter("Option-score floor sweep");
  const { baseline, models, default_floor: floor, expected_attributions: expected } = stanceRun;
  type Row = { hit: number; partial: number; miss: number; false_attributions: number };
  const scores = (row: Row) => [row.hit, row.partial, row.miss, row.false_attributions].map(String);

  expect(summary[0]!.slice(1, 5)).toEqual(scores(baseline));
  for (const model of models) {
    const described = summary.find(([name]) => name!.includes(model.name))!;
    expect(described.slice(1, 5)).toEqual(scores(model.floors.find((row) => row.floor === floor)!));
    const column = model.name === "Qwen3.5-4B" ? 1 : 2;
    expect(model.floors.map((row) => scores(row).join(" / "))).toEqual(
      sweep.map((row) => row[column]!.replace(" (rule violated)", "")),
    );
    expect(model.floors.map((row) => row.floor)).toEqual(sweep.map(([value]) => Number(value)));
    for (const row of model.floors) expect(row.hit + row.partial + row.miss).toBe(expected);
  }
});
