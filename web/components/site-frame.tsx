"use client";

import { PageShell, ShowcaseShell, labCatalog } from "@moritzbrantner/ui/shell";
import Link from "next/link";
import { usePathname } from "next/navigation";
import type { ReactNode } from "react";

import { useSessionToken } from "../lib/session";

const pages = [
  { label: "Evidence", href: "/" },
  { label: "People", href: "/people/" },
  { label: "Local model", href: "/local/" },
  { label: "Benchmarks", href: "/benchmarks/" },
];

export function SiteFrame({ children }: { children: ReactNode }) {
  const pathname = usePathname();
  // In the local workbench every link keeps the session, so a reload does not lose it.
  const token = useSessionToken();
  const session = token ? `#token=${token}` : "";
  return (
    <ShowcaseShell
      projects={labCatalog}
      currentId="belief-lab"
      homeHref={`/${session}`}
      linkComponent={Link}
      familyLabel="Labs"
      nav={pages.map(({ label, href }) => ({
        label,
        href: href + session,
        active: pathname === href,
      }))}
      builtWith={[
        {
          label: "ui",
          href: "https://github.com/moritzbrantner/ui",
          description: "Components, theme and this page frame.",
        },
        {
          label: "tables",
          href: "https://github.com/moritzbrantner/tables",
          description: "The tables of evidence, judgments and benchmarks.",
        },
        {
          label: "charts",
          href: "https://github.com/moritzbrantner/charts",
          description: "The charts of the benchmarks.",
        },
        {
          label: "audio-analysis",
          href: "https://github.com/moritzbrantner/audio-analysis",
          description: "Turned the debate of the benchmark into words and speakers.",
        },
      ]}
    >
      <PageShell background="none" maxWidth="wide">
        {children}
      </PageShell>
    </ShowcaseShell>
  );
}
