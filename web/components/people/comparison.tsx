"use client";

import { Surface, SurfaceDescription, SurfaceHeader, SurfaceTitle } from "@moritzbrantner/ui/shell";

import { propositionText } from "../../lib/people/labels";
import type { InvestigationReport, Supersedes } from "../../lib/people/types";
import { Details } from "../fields";
import { PersonCard } from "./cards";

const replaced = (supersedes: Supersedes) =>
  Object.entries(supersedes)
    .map(([next, old]) => `${next} supersedes ${old}`)
    .join(", ");

/** Who holds what about one proposition, and what earlier revisions said. */
export function Comparison(props: {
  view: InvestigationReport;
  proposition: string;
  correct(id: string): void;
  withdraw(id: string): void;
  showContext(): void;
}) {
  const { view, proposition, correct, withdraw, showContext } = props;
  const entry = view.propositions.find((item) => item.proposition.id === proposition);
  if (!entry) return null;
  const origin = view.context_distinctions.find((item) => item.id === entry.scoped_from);
  const corrections = replaced(entry.supersedes);
  return (
    <Surface aria-label="Comparison" className="grid min-w-0 gap-4">
      <SurfaceHeader>
        <SurfaceTitle>{entry.proposition.text}</SurfaceTitle>
        <SurfaceDescription>Scope: {entry.proposition.scope}</SurfaceDescription>
      </SurfaceHeader>
      {entry.context_review.map((id) => (
        <p key={id}>
          Possible context mismatch under review:{" "}
          <button type="button" className="underline" onClick={showContext}>
            {id}
          </button>
        </p>
      ))}
      {entry.scoped_from ? (
        <p>
          Scoped from “{propositionText(view, origin?.proposition_id)}” by accepted context
          distinction {entry.scoped_from}.
        </p>
      ) : null}
      <div className="grid gap-4 lg:grid-cols-2">
        {entry.people.map((person) => (
          <PersonCard key={person.id} person={person} actions={{ correct, withdraw }} />
        ))}
      </div>
      <p data-revision={view.revision}>
        {view.revision
          ? `Current annotation revision ${view.revision}: ${view.revision_reason}`
          : "Version-1 annotations. Earlier changes are not recorded."}
        {corrections ? ` (${corrections})` : ""}
      </p>
      {entry.history.length ? (
        <section aria-label="Attribution history" className="grid gap-2">
          <h3 className="font-medium">Attribution history</h3>
          {entry.history.map((snapshot) => (
            <Details
              key={snapshot.revision}
              summary={`Historical revision ${snapshot.revision}: ${snapshot.reason}`}
            >
              <p className="text-sm text-muted-foreground">
                Investigator-supplied historical annotation snapshot, not the current assessment.
                Checked again against the supplied evidence and the current policy.
              </p>
              {Object.keys(snapshot.supersedes).length ? (
                <p>{replaced(snapshot.supersedes)}</p>
              ) : null}
              <div className="grid gap-4 lg:grid-cols-2">
                {snapshot.people.map((person) => (
                  <PersonCard key={person.id} person={person} />
                ))}
              </div>
            </Details>
          ))}
        </section>
      ) : null}
    </Surface>
  );
}
