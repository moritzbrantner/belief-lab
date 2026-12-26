import type { Metadata } from "next";

import { Evidence } from "../components/evidence";
import { readExamples } from "../lib/examples";

export const metadata: Metadata = {
  // The layout's title template does not reach the page beside it.
  title: { absolute: "Evidence · Belief Lab" },
  description: "What a policy admits as evidence, and which beliefs follow from it.",
};

export default function Page() {
  return <Evidence examples={readExamples()} />;
}
