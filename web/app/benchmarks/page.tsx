import type { Metadata } from "next";

import { Benchmarks } from "../../components/benchmarks";

export const metadata: Metadata = {
  title: "Benchmarks",
  description:
    "How well a local model finds who holds which position, and what a full history costs.",
};

export default function Page() {
  return <Benchmarks />;
}
