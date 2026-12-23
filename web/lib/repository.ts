import { readFileSync } from "node:fs";
import path from "node:path";

/** Reads a committed file of the repository while the site is built. */
export function readCommitted(...parts: string[]) {
  return readFileSync(path.join(process.cwd(), "..", ...parts), "utf8");
}
