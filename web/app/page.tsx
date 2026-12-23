import type { Metadata } from "next";

import { Evidence } from "../components/evidence";
import { readExamples } from "../lib/examples";

export const metadata: Metadata = {
  title: "Evidence",
  description: "What a policy admits as evidence, and which beliefs follow from it.",
};

export default function Page() {
  return <Evidence examples={readExamples()} />;
}
