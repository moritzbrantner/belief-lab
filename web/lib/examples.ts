import { readdirSync } from "node:fs";
import path from "node:path";

import { readCommitted } from "./repository";

export type Preset = { id: string; profile: string; settings: Record<string, string> } & Files;
type Files = { evidence: string; judgments?: string };
export type Example = { id: string; description: string; presets: Preset[] };

type Case = { description: string; runs: { name: string; args: string[] }[] };

const root = "examples/explain";
const first = "offline-demo";

/** The committed cases that `cargo test` runs through the command line, with the same settings. */
export function readExamples(): Example[] {
  return readdirSync(path.join(process.cwd(), "../fixtures/explain"))
    .sort((left, right) => Number(right === first) - Number(left === first))
    .map((id) => {
      const { description, runs } = JSON.parse(
        readCommitted("fixtures/explain", id, "case.json"),
      ) as Case;
      return { id, description, presets: runs.map(({ name, args }) => preset(id, name, args)) };
    });
}

function preset(example: string, id: string, args: string[]): Preset {
  const [evidence = "", ...flags] = args;
  const url = (file: string) => path.posix.join(root, example, file);
  const found: Preset = { id, profile: "observe_only", settings: {}, evidence: url(evidence) };
  for (let index = 0; index < flags.length; index += 2) {
    const value = flags[index + 1]!;
    if (flags[index] === "--judgments") found.judgments = url(value);
    else if (flags[index] === "--profile") found.profile = value;
    else if (flags[index] === "--policy") {
      const [key = "", setting = ""] = value.split("=");
      found.settings[key] = setting;
    } else throw new Error(`Unknown flag ${flags[index]} in ${example}`);
  }
  return found;
}
