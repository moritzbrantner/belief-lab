import { globSync, readFileSync } from "node:fs";
import path from "node:path";

export const dynamic = "force-static";
export const dynamicParams = false;

// Public address on the left, committed directory on the right.
const directories: Record<string, string> = {
  explain: "fixtures/explain",
  "evidence-interchange": "fixtures/evidence-interchange",
  decisions: "examples/decisions",
  "person-attributions": "examples/person-attributions",
};
const repository = path.join(process.cwd(), "..");

export function generateStaticParams() {
  return Object.entries(directories).flatMap(([name, directory]) =>
    globSync("**/*.{json,txt,md}", { cwd: path.join(repository, directory) }).map((file) => ({
      path: [name, ...file.split(path.sep)],
    })),
  );
}

export async function GET(_: Request, context: { params: Promise<{ path: string[] }> }) {
  const [name = "", ...file] = (await context.params).path;
  const directory = directories[name];
  if (!directory) return new Response("Not found", { status: 404 });
  return new Response(readFileSync(path.join(repository, directory, ...file)));
}
