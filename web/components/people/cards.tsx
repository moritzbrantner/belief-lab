"use client";

import { Button } from "@moritzbrantner/ui/components/stable/button";
import type { ReactNode } from "react";

import {
  dimensionLabel,
  propositionText,
  relationshipKinds,
  scoreLabel,
  seconds,
  stanceLabel,
  statusLabels,
  words,
} from "../../lib/people/labels";
import type {
  ContextReport,
  InvestigationReport,
  ObservationReport,
  PersonReport,
  RelationshipReport,
} from "../../lib/people/types";
import { Details } from "../fields";

const card = "grid min-w-0 content-start gap-3 rounded-lg border p-4 wrap-anywhere";

/** Named facts. A missing one reads "Unknown" instead of disappearing. */
function Facts({ items }: { items: (readonly [name: string, value: ReactNode])[] }) {
  return (
    <dl className="grid gap-x-4 gap-y-1 text-sm sm:grid-cols-[minmax(7rem,1fr)_2fr]">
      {items.map(([name, value]) => (
        <div key={name} className="contents">
          <dt className="font-medium text-muted-foreground">{name}</dt>
          <dd>{value ?? "Unknown"}</dd>
        </div>
      ))}
    </dl>
  );
}

/** Three scores answer three different questions, so each one says which. */
function Measure(props: { label: string; value: string; meaning: string }) {
  return (
    <div>
      <p className="text-sm font-medium">{props.label}</p>
      <p>{props.value}</p>
      <p className="text-sm text-muted-foreground">{props.meaning}</p>
    </div>
  );
}

type PersonActions = { correct(id: string): void; withdraw(id: string): void };

export function PersonCard({ person, actions }: { person: PersonReport; actions?: PersonActions }) {
  const last = person.last_documented;
  const current = person.current_stance;
  return (
    <article className={card} data-person={person.id}>
      <h3 className="text-lg font-medium">{person.display_name}</h3>
      <p>
        <strong>{stanceLabel(person.stance)}</strong>
        <span className="block" data-status={person.assessment_status}>
          {statusLabels[person.assessment_status] ?? person.assessment_status}
        </span>
      </p>
      <Measure
        label="Confidence (person)"
        value={scoreLabel(person.confidence_person)}
        meaning="How sure we are that this person holds this position across the cited observations."
      />
      <p>
        Contributing observations:{" "}
        {person.supporting_observation_ids.join(", ") || "none, no current scored assessment"}
      </p>
      {person.has_conflicting_positions ? (
        <p>
          Conflicting observations, both kept and no side chosen:{" "}
          {person.conflicting_observation_ids.join(", ")}
        </p>
      ) : null}
      <Measure
        label="Last documented stance"
        value={
          last
            ? `${stanceLabel(last.stance)}, expressed ${last.expressed_at.join(", ")} (${last.observation_ids.join(", ")})`
            : "Unknown, no single dated stance"
        }
        meaning={`What the person was observed to express, dated by when they said it.${
          last?.undated_observation_ids.length
            ? ` Undated observations not ordered: ${last.undated_observation_ids.join(", ")}.`
            : ""
        }`}
      />
      <Measure
        label="Current stance (tentative)"
        value={
          current.status === "estimated"
            ? `${stanceLabel(current.stance)}${current.as_of ? ` as of ${current.as_of}` : ""}. ${current.rationale}`
            : "Unknown, no reviewed estimate"
        }
        meaning="A reviewable estimate, not a new observation. Elapsed time alone is not evidence."
      />
      <p className="text-sm text-muted-foreground">
        Source-local person {person.subject_id} in {person.source_repository} / {person.scope_id}
      </p>
      {person.observations.length ? null : <p>No admitted observations. Attribution unknown.</p>}
      {person.observations.map((observation) => (
        <Observation key={observation.id} observation={observation} actions={actions} />
      ))}
    </article>
  );
}

function Observation(props: { observation: ObservationReport; actions?: PersonActions }) {
  const { observation, actions } = props;
  const { evidence, conviction, span } = observation;
  const dates = [observation.expressed_at, observation.published_at, observation.discovered_at];
  const media = evidence.media_span;
  return (
    <div className="grid gap-3 border-t pt-3">
      <p className="font-medium">
        {words(observation.kind)}: {stanceLabel(observation.stance)}
      </p>
      <blockquote className="border-l-2 pl-3 whitespace-pre-wrap">{observation.passage}</blockquote>
      <Measure
        label="Confidence (observation)"
        value={scoreLabel(observation.confidence_observation)}
        meaning="How strongly this passage implies that the person holds the position."
      />
      <Measure
        label="Conviction"
        value={
          conviction
            ? `${scoreLabel(conviction)}, ${words(conviction.basis)}`
            : "Unknown, insufficient evidence"
        }
        meaning="The person’s own certainty about the proposition."
      />
      <Details summary="Source and provenance">
        <Facts
          items={[
            [
              "Expressed / published / discovered",
              dates.map((value) => value ?? "unknown").join(" / "),
            ],
            ["Evidence ID / family", `${evidence.id} / ${evidence.family_id}`],
            [
              "Source",
              `${evidence.source_repository}, ${evidence.source_scope_id}, ${evidence.source_record_id}`,
            ],
            ["Source revision", evidence.source_revision],
            ["Source offsets", `${span.start} to ${span.end}`],
            ["Producer revision", `${evidence.producer_name}, ${evidence.producer_revision}`],
            ["Producer model", evidence.producer_model],
            ["Producer configuration", evidence.producer_config_hash],
            ["Authorization", `${evidence.policy_profile}, ${evidence.authorized_purpose}`],
            ...(media
              ? [
                  ["Media span", `${seconds(media.start)} to ${seconds(media.end)}`] as const,
                  ["Scenes", evidence.scene_ids.join(", ") || "no scene records"] as const,
                ]
              : []),
          ]}
        />
      </Details>
      {actions ? (
        <Actions
          id={observation.id}
          actions={{
            Correct: () => actions.correct(observation.id),
            Withdraw: () => actions.withdraw(observation.id),
          }}
        />
      ) : null}
    </div>
  );
}

function Actions({ id, actions }: { id: string; actions: Record<string, () => void> }) {
  return (
    <div className="flex flex-wrap gap-2">
      {Object.entries(actions).map(([label, action]) => (
        <Button key={label} size="sm" variant="outline" onClick={action}>
          {label} {id}
        </Button>
      ))}
    </div>
  );
}

type ReviewActions = { review(id: string, status: string): void; correct(id: string): void };

const reviewButtons = (id: string, actions: ReviewActions) => ({
  Accept: () => actions.review(id, "accepted"),
  Reject: () => actions.review(id, "rejected"),
  Correct: () => actions.correct(id),
});

export function RelationshipCard(props: {
  view: InvestigationReport;
  link: RelationshipReport;
  actions?: ReviewActions;
}) {
  const { view, link, actions } = props;
  const { receipt } = link;
  return (
    <article className={card}>
      <h3 className="font-medium">
        {propositionText(view, link.from_proposition_id)} {link.directed ? "→" : "↔"}{" "}
        {propositionText(view, link.to_proposition_id)}
      </h3>
      <p>
        Suggested relationship: {relationshipKinds[link.kind] ?? link.kind}
        {link.directed ? " (this direction only, the reverse is not implied)" : ""},{" "}
        {link.review_status}
      </p>
      <Facts
        items={[
          ["Context", link.context],
          ["Reasoning", link.reasoning],
          ["Confidence (relationship)", scoreLabel(link.confidence_relation)],
          ["Suggested by", words(link.suggested_by)],
          ...(receipt
            ? ([
                [
                  "Model",
                  `${receipt.provider}, ${receipt.model} @ ${receipt.model_revision} (${receipt.runtime})`,
                ],
                [
                  "Selected option",
                  `${words(receipt.selected_option)} (A = ${receipt.proposition_a}, B = ${receipt.proposition_b})`,
                ],
                [
                  "Option scores (conditional option probabilities, not confidence)",
                  Object.entries(receipt.scores)
                    .map(([id, value]) => `${words(id)} ${value.toFixed(3)}`)
                    .join(", "),
                ],
                [
                  "Authorized evidence",
                  `${receipt.evidence_ids.join(", ")} under ${receipt.policy_profile}`,
                ],
                ["Prompt SHA-256", receipt.prompt_sha256],
              ] as const)
            : []),
          ["Review note", link.review_note],
          ...(link.supersedes ? [["Corrects", link.supersedes] as const] : []),
        ]}
      />
      <p className="text-sm text-muted-foreground">
        Does not attribute either proposition to any person.
      </p>
      {actions ? <Actions id={link.id} actions={reviewButtons(link.id, actions)} /> : null}
    </article>
  );
}

export function ContextCard(props: {
  view: InvestigationReport;
  item: ContextReport;
  passageOf(id: string): string | undefined;
  actions?: ReviewActions;
}) {
  const { view, item, passageOf, actions } = props;
  const moved = Object.entries(item.moved_observations);
  return (
    <article className={card}>
      <h3 className="font-medium">
        Possible context mismatch in “{propositionText(view, item.proposition_id)}”
      </h3>
      <p>
        Dimension: {dimensionLabel(item.dimension)}, {item.review_status}
      </p>
      <Facts
        items={[
          [
            "Supporting passages",
            item.supporting_observation_ids.map((id) => (
              <span key={id} className="block">
                {id}: “{passageOf(id) ?? "unknown"}”
              </span>
            )),
          ],
          ["Reasoning", item.reasoning],
          ["Confidence (distinction)", scoreLabel(item.confidence_distinction)],
          ...item.scopes.map(
            ({ proposition, observation_ids }, index) =>
              [
                `Scoped proposition ${index + 1}`,
                `${proposition.text}. Scope: ${proposition.scope}. Observations: ${observation_ids.join(", ") || "none"}`,
              ] as const,
          ),
          ["Suggested by", words(item.suggested_by)],
          ["Review note", item.review_note],
          ...(item.supersedes ? [["Corrects", item.supersedes] as const] : []),
          ...(item.accepted_in_revision
            ? ([
                ["Accepted in revision", item.accepted_in_revision],
                [
                  "Moved observations",
                  moved.map(([next, old]) => `${next} supersedes ${old}`).join(", ") || "none",
                ],
              ] as const)
            : []),
        ]}
      />
      <p className="text-sm text-muted-foreground">
        A suggestion is neither a proven contradiction nor proof that the sources agree.
      </p>
      {actions && item.review_status !== "accepted" ? (
        <Actions id={item.id} actions={reviewButtons(item.id, actions)} />
      ) : null}
    </article>
  );
}
