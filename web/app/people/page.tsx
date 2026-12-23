import type { Metadata } from "next";

import { People } from "../../components/people/people";

export const metadata: Metadata = {
  title: "People",
  description: "Which person holds which position on a proposition, traced to the source passage.",
};

export default function Page() {
  return <People />;
}
