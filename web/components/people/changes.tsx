"use client";

import { Button } from "@moritzbrantner/ui/components/stable/button";
import { Checkbox } from "@moritzbrantner/ui/components/stable/checkbox";
import { Label } from "@moritzbrantner/ui/components/stable/label";
import {
  Tabs,
  TabsContent,
  TabsList,
  TabsTrigger,
} from "@moritzbrantner/ui/components/stable/tabs";
import { Surface, SurfaceHeader, SurfaceTitle } from "@moritzbrantner/ui/shell";
import { type ReactNode, useId, useRef, useState } from "react";

import {
  type AssessmentDraft,
  type ContextDraft,
  type Edit,
  type RecordDraft,
  type RelationshipDraft,
  type ScopeDraft,
  addProposition,
  allObservations,
  belongsTo,
  currentDocument,
  findContext,
  findPerson,
  findRelationship,
  reassess,
  recordObservation,
  reviewContext,
  reviewRelationship,
  suggestContext,
  suggestRelationship,
  withdrawObservation,
} from "../../lib/people/annotations";
import { dimensions, kinds, stanceLabel, stances } from "../../lib/people/labels";
import type { Annotations, ContextReport, RelationshipReport } from "../../lib/people/types";
import {
  AreaField,
  Details,
  MultiSelectField,
  type Option,
  ScoreField,
  SelectField,
  TextField,
} from "../fields";
import { ContextCard, RelationshipCard } from "./cards";
import type { InvestigationLab } from "./use-investigation";

type Tab = "record" | "reassess" | "relate" | "context";
type Correction = { of: "observation" | "link" | "context"; id: string; investigation?: string };

const noScope: ScopeDraft = { text: "", scope: "", observations: [] };
const emptyRecord: Omit<RecordDraft, "name"> & { name?: string } = {
  evidenceId: "",
  kind: "explicit_endorsement",
  stance: "endorses",
  passage: "",
  start: "0",
  end: "",
  observationScore: "",
  personScore: "",
  convictionScore: "",
  convictionBasis: "",
  expressedAt: "",
  publishedAt: "",
  discoveredAt: "",
  reviewedConflicts: false,
};
const emptyAssessment: AssessmentDraft = {
  personId: "",
  scope: "documented",
  stance: "endorses",
  score: "",
  support: [],
  rationale: "",
  asOf: "",
  reviewedConflicts: false,
};
const emptyRelationship: RelationshipDraft = {
  from: "",
  to: "",
  kind: "implication",
  context: "",
  reasoning: "",
  confidence: "",
  note: "",
};
const emptyContext: ContextDraft = {
  dimension: "time",
  support: [],
  reasoning: "",
  confidence: "",
  first: noScope,
  second: noScope,
  note: "",
};

const pick = (id: string, ids: string[]) => (ids.includes(id) ? id : (ids[0] ?? ""));
const among = (chosen: string[], ids: string[]) => chosen.filter((id) => ids.includes(id));
const text = (value: number | undefined) => value?.toString() ?? "";

function readDocument(annotations: Annotations | null | undefined) {
  try {
    return currentDocument(annotations ?? null);
  } catch {
    return currentDocument(null);
  }
}

/** The four forms, including what "Correct" loads into them. */
export function useChanges(lab: InvestigationLab) {
  const [tab, setTab] = useState<Tab>("record");
  const [record, setRecord] = useState(emptyRecord);
  const [assessment, setAssessment] = useState(emptyAssessment);
  const [relationship, setRelationship] = useState(emptyRelationship);
  const [context, setContext] = useState(emptyContext);
  const [correction, setCorrection] = useState<Correction>();
  const reasonInput = useRef<HTMLInputElement>(null);

  const { proposition } = lab;
  const document = readDocument(lab.annotations);
  const observations = document.observations.filter((item) =>
    belongsTo(document, item, proposition),
  );
  const observationIds = observations.map(({ id }) => id);
  const investigation = lab.shown.investigation?.id;

  // A correction ends as soon as what it corrects is no longer current.
  const links = "propositions" in document ? document.relationships : [];
  const contexts = "propositions" in document ? (document.contextDistinctions ?? []) : [];
  const correctable = { observation: observations, link: links, context: contexts };
  const correcting = (of: Correction["of"]) =>
    correction?.of === of &&
    correction.investigation === investigation &&
    correctable[of].some(({ id }) => id === correction.id)
      ? correction.id
      : undefined;

  const evidenceId = pick(
    record.evidenceId,
    lab.evidence.map(({ id }) => id),
  );
  const evidence = lab.evidence.find(({ id }) => id === evidenceId);
  const recordDraft: RecordDraft = {
    ...record,
    evidenceId,
    name: record.name ?? findPerson(document, evidence)?.displayName ?? "",
  };

  const personId = pick(
    assessment.personId,
    document.people.map(({ id }) => id),
  );
  const personObservations = observations.filter((item) => item.personId === personId);
  const assessmentDraft: AssessmentDraft = {
    ...assessment,
    personId,
    support: among(
      assessment.support,
      personObservations.map(({ id }) => id),
    ),
  };

  const propositions = lab.view?.propositions.map((entry) => entry.proposition) ?? [];
  const propositionIds = propositions.map(({ id }) => id);
  const from = pick(relationship.from, propositionIds);
  const to = pick(relationship.to, propositionIds);
  const relationshipDraft: RelationshipDraft = {
    ...relationship,
    from,
    to: to === from ? (propositionIds.find((id) => id !== from) ?? to) : to,
  };
  const contextDraft: ContextDraft = {
    ...context,
    support: among(context.support, observationIds),
    first: { ...context.first, observations: among(context.first.observations, observationIds) },
    second: { ...context.second, observations: among(context.second.observations, observationIds) },
  };

  const commit = (edit: (current: Annotations | null) => Edit) => {
    const accepted = lab.commit(edit);
    if (!accepted && !lab.reason.trim()) reasonInput.current?.focus();
    return accepted;
  };
  const correct = (of: Correction["of"], id: string, next: Tab) => {
    setCorrection({ of, id, investigation });
    setTab(next);
    reasonInput.current?.focus();
  };

  return {
    tab,
    show: (next: Tab) => {
      setTab(next);
      reasonInput.current?.focus();
    },
    setTab,
    reasonInput,
    correcting,
    cancel: () => setCorrection(undefined),
    propositions,
    observations,
    personObservations,
    people: document.people,

    record: recordDraft,
    setRecord: (change: Partial<RecordDraft>) =>
      setRecord({ ...record, ...("evidenceId" in change ? { name: undefined } : {}), ...change }),
    submitRecord: () => {
      const target = correcting("observation");
      const accepted = commit((current) =>
        recordObservation(current, evidence, recordDraft, proposition, target),
      );
      if (accepted) setRecord({ ...record, name: undefined });
    },
    withdraw: (id: string) => void commit((current) => withdrawObservation(current, id)),
    correctObservation: (id: string) => {
      const found = observations.find((item) => item.id === id);
      if (!found) return lab.fail("Observation is no longer current.");
      setRecord({
        evidenceId: found.evidenceId,
        kind: found.kind,
        stance: found.stance,
        passage: found.passage,
        start: text(found.span.start),
        end: text(found.span.end),
        observationScore: text(found.confidenceObservation?.value),
        personScore: "",
        convictionScore: text(found.conviction?.value),
        convictionBasis: found.conviction?.basis ?? "",
        expressedAt: found.expressedAt ?? "",
        publishedAt: found.publishedAt ?? "",
        discoveredAt: found.discoveredAt ?? "",
        reviewedConflicts: false,
      });
      correct("observation", id, "record");
    },

    assessment: assessmentDraft,
    setAssessment: (change: Partial<AssessmentDraft>) =>
      setAssessment({ ...assessment, ...change }),
    submitAssessment: () =>
      void commit((current) => reassess(current, assessmentDraft, proposition)),

    addProposition: (entry: { text: string; scope: string }) =>
      commit((current) => addProposition(current, entry)),
    relationship: relationshipDraft,
    setRelationship: (change: Partial<RelationshipDraft>) =>
      setRelationship({ ...relationship, ...change }),
    submitRelationship: () => {
      const target = correcting("link");
      if (commit((current) => suggestRelationship(current, relationshipDraft, target))) {
        setRelationship({
          ...relationshipDraft,
          context: "",
          reasoning: "",
          confidence: "",
          note: "",
        });
      }
    },
    reviewRelationship: (id: string, status: string) => {
      if (commit((current) => reviewRelationship(current, id, status, relationship.note))) {
        setRelationship({ ...relationship, note: "" });
      }
    },
    correctRelationship: (id: string) => {
      const link = findRelationship(lab.annotations ?? null, id);
      if (!link) return;
      setRelationship({
        ...relationship,
        from: link.fromPropositionId,
        to: link.toPropositionId,
        kind: link.kind,
        context: link.context,
        reasoning: link.reasoning,
        confidence: text(link.confidenceRelation?.value),
      });
      correct("link", id, "relate");
    },

    context: contextDraft,
    setContext: (change: Partial<ContextDraft>) => setContext({ ...context, ...change }),
    submitContext: () => {
      const target = correcting("context");
      if (commit((current) => suggestContext(current, contextDraft, proposition, target))) {
        setContext({
          ...contextDraft,
          reasoning: "",
          confidence: "",
          note: "",
          first: { ...contextDraft.first, text: "", scope: "" },
          second: { ...contextDraft.second, text: "", scope: "" },
        });
      }
    },
    reviewContext: (id: string, status: string) => {
      if (commit((current) => reviewContext(current, id, status, context.note))) {
        setContext({ ...context, note: "" });
      }
    },
    correctContext: (id: string) => {
      const item = findContext(lab.annotations ?? null, id);
      if (!item) return;
      const [first, second] = item.scopes.map((scope) => ({
        text: scope.proposition.text,
        scope: scope.proposition.scope,
        observations: scope.observationIds,
      }));
      lab.setProposition(item.propositionId);
      setContext({
        ...context,
        dimension: item.dimension,
        support: item.supportingObservationIds,
        reasoning: item.reasoning,
        confidence: text(item.confidenceDistinction?.value),
        first: first ?? noScope,
        second: second ?? noScope,
      });
      correct("context", id, "context");
    },
  };
}

type ChangesState = ReturnType<typeof useChanges>;
type Part = { lab: InvestigationLab; changes: ChangesState };

export function Changes({ lab, changes }: Part) {
  return (
    <Surface aria-label="Changes" className="grid min-w-0 gap-4">
      <SurfaceHeader>
        <SurfaceTitle>Add or correct a source-backed position</SurfaceTitle>
      </SurfaceHeader>
      <TextField
        label="Revision reason"
        placeholder="Why are you changing these annotations?"
        value={lab.reason}
        onValue={lab.setReason}
        ref={changes.reasonInput}
      />
      <Tabs value={changes.tab} onValueChange={(tab) => changes.setTab(tab as Tab)}>
        <TabsList className="h-auto flex-wrap justify-start">
          <TabsTrigger value="record">Record</TabsTrigger>
          <TabsTrigger value="reassess">Reassess</TabsTrigger>
          <TabsTrigger value="relate">Relate propositions</TabsTrigger>
          <TabsTrigger value="context">Context mismatch</TabsTrigger>
        </TabsList>
        <TabsContent value="record" className="grid gap-4 pt-3">
          <RecordForm lab={lab} changes={changes} />
        </TabsContent>
        <TabsContent value="reassess" className="grid gap-4 pt-3">
          <AssessmentForm lab={lab} changes={changes} />
        </TabsContent>
        <TabsContent value="relate" className="grid gap-6 pt-3">
          <Relationships lab={lab} changes={changes} />
        </TabsContent>
        <TabsContent value="context" className="grid gap-6 pt-3">
          <Contexts lab={lab} changes={changes} />
        </TabsContent>
      </Tabs>
    </Surface>
  );
}

const wide = "md:col-span-2";
const datePlaceholder = "YYYY, YYYY-MM or YYYY-MM-DD";
const scopePlaceholder = "Population, period, definitions, conditions";
const observationOption = (item: { id: string; stance: string; passage: string }): Option => [
  item.id,
  `${item.id}: ${stanceLabel(item.stance)}. ${item.passage}`,
];

function Fields({ children }: { children: ReactNode }) {
  return <div className="grid min-w-0 gap-4 md:grid-cols-2">{children}</div>;
}

function Note({ children }: { children: ReactNode }) {
  return <p className="max-w-prose text-sm text-muted-foreground">{children}</p>;
}

function Check(props: { label: string; checked: boolean; onChecked(checked: boolean): void }) {
  const id = useId();
  return (
    <div className={`flex items-center gap-2 ${wide}`}>
      <Checkbox
        id={id}
        checked={props.checked}
        onCheckedChange={(checked) => props.onChecked(checked === true)}
      />
      <Label htmlFor={id}>{props.label}</Label>
    </div>
  );
}

function Submit(props: {
  label: string;
  disabled: boolean;
  onSubmit(): void;
  correcting?: string;
  onCancel?(): void;
}) {
  return (
    <div className="grid gap-2">
      {props.correcting ? (
        <p>
          Correcting {props.correcting}. This creates a new entry. The original stays in history.
        </p>
      ) : null}
      <div className="flex flex-wrap gap-2">
        <Button disabled={props.disabled} onClick={props.onSubmit}>
          {props.label}
        </Button>
        {props.correcting ? (
          <Button variant="outline" onClick={props.onCancel}>
            Cancel correction
          </Button>
        ) : null}
      </div>
    </div>
  );
}

function RecordForm({ lab, changes }: Part) {
  const { record, setRecord } = changes;
  const bind = (field: Exclude<keyof RecordDraft, "reviewedConflicts">) => ({
    value: record[field],
    onValue: (value: string) => setRecord({ [field]: value }),
  });
  return (
    <>
      <Fields>
        <SelectField
          label="Evidence record"
          {...bind("evidenceId")}
          options={lab.evidence.map(({ id, subject, source }) => [
            id,
            `${id}: ${subject ?? "no person"}, ${source.recordId}`,
          ])}
        />
        <TextField
          label="Person display name"
          placeholder="As identified in this source"
          {...bind("name")}
        />
        <SelectField label="Attribution type" {...bind("kind")} options={kinds} />
        <SelectField label="Observed stance" {...bind("stance")} options={stances} />
        <AreaField
          label="Source passage"
          placeholder="Copy the exact relevant words"
          rows={3}
          className={wide}
          {...bind("passage")}
        />
        <TextField
          label="Source span start offset"
          type="number"
          min={0}
          step={1}
          {...bind("start")}
        />
        <TextField label="Source span end offset" type="number" min={1} step={1} {...bind("end")} />
        <TextField label="Expressed on" placeholder={datePlaceholder} {...bind("expressedAt")} />
        <TextField label="Published on" placeholder="Unknown" {...bind("publishedAt")} />
        <TextField label="Discovered on" placeholder="Unknown" {...bind("discoveredAt")} />
        <ScoreField label="Confidence (observation)" {...bind("observationScore")} />
        <ScoreField label="Confidence (person)" {...bind("personScore")} />
        <ScoreField label="Conviction" {...bind("convictionScore")} />
        <SelectField
          label="Conviction basis"
          {...bind("convictionBasis")}
          options={[
            ["", "Unknown"],
            ["self_reported", "Self-reported"],
            ["inferred", "Inferred"],
          ]}
        />
        <Check
          label="I reviewed conflicting positions before assigning confidence (person)"
          checked={record.reviewedConflicts}
          onChecked={(reviewedConflicts) => setRecord({ reviewedConflicts })}
        />
      </Fields>
      <Note>
        Leave a score empty when the evidence is insufficient. Hesitation or silence is not a
        suspended judgment. New evidence makes an earlier confidence in this person unknown until
        you reassess them.
      </Note>
      <Submit
        label="Record attribution and compare"
        disabled={!lab.usable}
        onSubmit={changes.submitRecord}
        correcting={changes.correcting("observation")}
        onCancel={changes.cancel}
      />
    </>
  );
}

function AssessmentForm({ lab, changes }: Part) {
  const { assessment, setAssessment } = changes;
  return (
    <>
      <Fields>
        <SelectField
          label="Person to reassess"
          value={assessment.personId}
          onValue={(personId) => setAssessment({ personId })}
          options={changes.people.map(({ id, displayName }) => [id, `${displayName} (${id})`])}
        />
        <SelectField
          label="Assessment"
          value={assessment.scope}
          onValue={(scope) => setAssessment({ scope })}
          options={[
            ["documented", "Documented stance"],
            ["current", "Current-stance estimate (tentative)"],
          ]}
        />
        <SelectField
          label="Assessed stance"
          value={assessment.stance}
          onValue={(stance) => setAssessment({ stance })}
          options={[...stances.slice(0, 3), ["no_stance", "No reviewed stance (remove)"]]}
        />
        <ScoreField
          label="Reviewed confidence (person)"
          value={assessment.score}
          onValue={(score) => setAssessment({ score })}
        />
        <MultiSelectField
          label="Supporting observations"
          className={wide}
          value={assessment.support}
          onValue={(support) => setAssessment({ support })}
          options={changes.personObservations.map(observationOption)}
        />
        {assessment.scope === "current" ? (
          <>
            <AreaField
              label="Rationale for a current-stance estimate"
              placeholder="Why the dated evidence supports this estimate, and its limits"
              rows={2}
              className={wide}
              value={assessment.rationale}
              onValue={(rationale) => setAssessment({ rationale })}
            />
            <TextField
              label="Estimate as of"
              placeholder={datePlaceholder}
              value={assessment.asOf}
              onValue={(asOf) => setAssessment({ asOf })}
            />
          </>
        ) : null}
        <Check
          label="I reviewed conflicting positions for this assessment"
          checked={assessment.reviewedConflicts}
          onChecked={(reviewedConflicts) => setAssessment({ reviewedConflicts })}
        />
      </Fields>
      <Submit
        label="Reassess person and compare"
        disabled={!lab.usable}
        onSubmit={changes.submitAssessment}
      />
    </>
  );
}

function PropositionForm({ lab, changes }: Part) {
  const [entry, setEntry] = useState({ text: "", scope: "" });
  return (
    <section aria-label="New proposition" className="grid gap-4">
      <Fields>
        <TextField
          label="New proposition text"
          value={entry.text}
          onValue={(value) => setEntry({ ...entry, text: value })}
        />
        <TextField
          label="New proposition scope"
          placeholder={scopePlaceholder}
          value={entry.scope}
          onValue={(scope) => setEntry({ ...entry, scope })}
        />
      </Fields>
      <Submit
        label="Add proposition"
        disabled={!lab.usable}
        onSubmit={() => changes.addProposition(entry) && setEntry({ text: "", scope: "" })}
      />
    </section>
  );
}

function Relationships({ lab, changes }: Part) {
  const { relationship, setRelationship, propositions } = changes;
  const { view } = lab;
  const options = propositions.map(({ id, text: wording }): Option => [id, wording]);
  const bind = (field: keyof RelationshipDraft) => ({
    value: relationship[field],
    onValue: (value: string) => setRelationship({ [field]: value }),
  });
  const actions = { review: changes.reviewRelationship, correct: changes.correctRelationship };
  return (
    <>
      <Note>
        A relationship never merges two propositions, never implies its reverse and never attributes
        the related proposition to anyone.
      </Note>
      {view?.relationships.length ? (
        <section aria-label="Relationships" className="grid gap-4">
          {view.relationships.map((link) => (
            <RelationshipCard key={link.id} view={view} link={link} actions={actions} />
          ))}
          <TextField
            label="Review note"
            placeholder="Optional, used when accepting or rejecting"
            {...bind("note")}
          />
        </section>
      ) : null}
      {view ? (
        <Earlier
          title="Relationship history"
          revisions={view.relationship_history.map(({ relationships, ...revision }) => ({
            ...revision,
            items: relationships,
          }))}
          render={(link: RelationshipReport) => (
            <RelationshipCard key={link.id} view={view} link={link} />
          )}
        />
      ) : null}
      <PropositionForm lab={lab} changes={changes} />
      <section aria-label="New relationship" className="grid gap-4">
        <Fields>
          <SelectField label="From proposition" {...bind("from")} options={options} />
          <SelectField label="To proposition" {...bind("to")} options={options} />
          <SelectField
            label="Relationship"
            {...bind("kind")}
            options={[
              ["implication", "Implies (from → to only)"],
              ["equivalence", "Paraphrase / contextual equivalence"],
              ["partial_overlap", "Partial overlap / related"],
            ]}
          />
          <ScoreField label="Confidence (relationship)" {...bind("confidence")} />
          <TextField label="Context in which it holds" className={wide} {...bind("context")} />
          <AreaField
            label="Source-grounded reasoning"
            rows={2}
            className={wide}
            {...bind("reasoning")}
          />
        </Fields>
        <Submit
          label="Suggest relationship"
          disabled={!lab.usable || propositions.length < 2}
          onSubmit={changes.submitRelationship}
          correcting={changes.correcting("link")}
          onCancel={changes.cancel}
        />
      </section>
    </>
  );
}

function Contexts({ lab, changes }: Part) {
  const { context, setContext, observations } = changes;
  const { view, annotations } = lab;
  const options = observations.map(observationOption);
  const actions = { review: changes.reviewContext, correct: changes.correctContext };
  const passages = new Map(
    allObservations(annotations ?? null).map((item) => [item.id, item.passage]),
  );
  const passageOf = (id: string) => passages.get(id);
  return (
    <>
      <Note>
        People who seem to disagree may mean different times, groups, places, conditions or meanings
        of a term. Accepting a suggestion adds two scoped propositions and moves the assigned
        observations onto them. The originals stay in history.
      </Note>
      {view?.context_distinctions.length ? (
        <section aria-label="Context distinctions" className="grid gap-4">
          {view.context_distinctions.map((item) => (
            <ContextCard
              key={item.id}
              view={view}
              item={item}
              passageOf={passageOf}
              actions={actions}
            />
          ))}
          <TextField
            label="Distinction note"
            placeholder="Optional, used when accepting or rejecting"
            value={context.note}
            onValue={(note) => setContext({ note })}
          />
        </section>
      ) : null}
      {view ? (
        <Earlier
          title="Context distinction history"
          revisions={view.context_distinction_history.map(
            ({ context_distinctions, ...revision }) => ({
              ...revision,
              items: context_distinctions,
            }),
          )}
          render={(item: ContextReport) => (
            <ContextCard key={item.id} view={view} item={item} passageOf={passageOf} />
          )}
        />
      ) : null}
      <Fields>
        <SelectField
          label="Context dimension"
          value={context.dimension}
          onValue={(dimension) => setContext({ dimension })}
          options={dimensions}
        />
        <ScoreField
          label="Confidence (distinction)"
          value={context.confidence}
          onValue={(confidence) => setContext({ confidence })}
        />
        <MultiSelectField
          label="Supporting passages"
          className={wide}
          value={context.support}
          onValue={(support) => setContext({ support })}
          options={options}
        />
        <AreaField
          label="Reasoning"
          placeholder="Which passages point to different contexts, and why"
          rows={2}
          className={wide}
          value={context.reasoning}
          onValue={(reasoning) => setContext({ reasoning })}
        />
        {(["first", "second"] as const).map((side) => {
          const name = side === "first" ? "First" : "Second";
          const change = (next: Partial<ScopeDraft>) =>
            setContext({ [side]: { ...context[side], ...next } });
          return (
            <div key={side} className="grid min-w-0 content-start gap-4">
              <TextField
                label={`${name} scoped wording`}
                value={context[side].text}
                onValue={(value) => change({ text: value })}
              />
              <TextField
                label={`${name} scope`}
                placeholder={scopePlaceholder}
                value={context[side].scope}
                onValue={(scope) => change({ scope })}
              />
              <MultiSelectField
                label={`Observations for the ${side} scope`}
                value={context[side].observations}
                onValue={(chosen) => change({ observations: chosen })}
                options={options}
              />
            </div>
          );
        })}
      </Fields>
      <Submit
        label="Suggest context distinction"
        disabled={!lab.usable}
        onSubmit={changes.submitContext}
        correcting={changes.correcting("context")}
        onCancel={changes.cancel}
      />
    </>
  );
}

function Earlier<T>(props: {
  title: string;
  revisions: { revision: number; reason: string; items: T[] }[];
  render(item: T): ReactNode;
}) {
  const revisions = props.revisions.filter(({ items }) => items.length);
  if (!revisions.length) return null;
  return (
    <Details summary={props.title}>
      {revisions.map(({ revision, reason, items }) => (
        <section key={revision} className="grid gap-3">
          <h4 className="font-medium">
            Revision {revision}: {reason}
          </h4>
          {items.map(props.render)}
        </section>
      ))}
    </Details>
  );
}
