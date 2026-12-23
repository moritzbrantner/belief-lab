import type { Metadata } from "next";

import { LocalModel } from "../../components/local-model";

export const metadata: Metadata = {
  title: "Local model",
  description: "Ask a model on your own computer whether evidence supports a proposition.",
};

export default function Page() {
  return <LocalModel />;
}
