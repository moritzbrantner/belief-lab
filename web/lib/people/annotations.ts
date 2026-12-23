import type {
  Annotations,
  Assessment,
  ContextDistinction,
  EvidenceRecord,
  Observation,
  Proposition,
  Relationship,
  SingleDocument,
  Snapshot,
  Supersedes,
} from "./types";

/**
 * Turns what an investigator enters into the next revision of the annotation file. Nothing here
 * decides whether a file is valid or what it means: Rust checks every revision before it counts.
 */

export type RecordDraft = {
  evidenceId: string;
  name: string;
  kind: string;
  stance: string;
  passage: string;
  start: string;
  end: string;
  observationScore: string;
  personScore: string;
  convictionScore: string;
  convictionBasis: string;
  expressedAt: string;
  publishedAt: string;
  discoveredAt: string;
  reviewedConflicts: boolean;
};
export type AssessmentDraft = {
  personId: string;
  scope: string;
  stance: string;
  score: string;
  support: string[];
  rationale: string;
  asOf: string;
  reviewedConflicts: boolean;
};
export type RelationshipDraft = {
  from: string;
  to: string;
  kind: string;
  context: string;
  reasoning: string;
  confidence: string;
  note: string;
};
export type ScopeDraft = { text: string; scope: string; observations: string[] };
export type ContextDraft = {
  dimension: string;
  support: string[];
  reasoning: string;
  confidence: string;
  first: ScopeDraft;
  second: ScopeDraft;
  note: string;
};

export type Edit = {
  document: SingleDocument | Snapshot;
  reassessed?: string[];
  supersedes?: Supersedes;
};

const schema = "belief_person_attributions";
const importedReason = "Imported version-1 baseline (original reason unknown)";
const analyst = "analyst";

export function parseAnnotations(text: string): Annotations | null {
  return text.trim() ? (JSON.parse(text) as Annotations) : null;
}

export function currentDocument(annotations: Annotations | null): SingleDocument | Snapshot {
  if (!annotations) {
    return { propositions: [], people: [], observations: [], assessments: [], relationships: [] };
  }
  if (annotations.schemaVersion === 1) return annotations;
  const latest = [2, 3].includes(annotations.schemaVersion) && annotations.revisions?.at(-1);
  if (!latest) throw new Error("Open valid version-1 annotations or a version-2/3 history.");
  return latest.document;
}

const allDocuments = (annotations: Annotations | null) =>
  !annotations
    ? []
    : annotations.schemaVersion === 1
      ? [annotations]
      : annotations.revisions.map((revision) => revision.document);

/** Every observation of any revision, so moved and historical ones stay readable. */
export const allObservations = (annotations: Annotations | null): Observation[] =>
  allDocuments(annotations).flatMap((document) => document.observations);

/** Items of a version-3 file belong to one proposition. Older files have only one. */
export function belongsTo(
  document: SingleDocument | Snapshot,
  item: { propositionId?: string },
  proposition: string | undefined,
) {
  return !("propositions" in document) || item.propositionId === proposition;
}

function toSnapshot(document: SingleDocument): Snapshot {
  const { id } = document.proposition;
  return {
    propositions: [document.proposition],
    people: document.people,
    observations: document.observations.map((item) => ({ ...item, propositionId: id })),
    assessments: document.assessments.map((item) => ({ ...item, propositionId: id })),
    relationships: [],
  };
}

function snapshotOf(annotations: Annotations | null): Snapshot {
  const document = structuredClone(currentDocument(annotations));
  return "propositions" in document ? document : toSnapshot(document);
}

/** A second proposition or a relationship upgrades a single-proposition history to version 3. */
function toInvestigation(previous: Annotations | null): Annotations & { schemaVersion: 3 } {
  if (previous?.schemaVersion === 3) return previous;
  const revisions = !previous
    ? []
    : previous.schemaVersion === 2
      ? previous.revisions
      : [{ reason: importedReason, document: previous }];
  return {
    schema,
    schemaVersion: 3,
    revisions: revisions.map((revision) => ({
      reason: revision.reason,
      document: toSnapshot(revision.document),
      reassessed: ("reassessedPersonIds" in revision
        ? (revision.reassessedPersonIds ?? [])
        : []
      ).map((personId) => ({ propositionId: revision.document.proposition.id, personId })),
      supersedes: ("supersedes" in revision && revision.supersedes) || {},
    })),
  };
}

/** Appends an edit. Earlier revisions are never changed. */
export function addRevision(
  previous: Annotations | null,
  { document, reassessed = [], supersedes = {} }: Edit,
  reason: string,
  proposition: string | undefined,
): Annotations {
  if (!reason.trim()) throw new Error("Enter a revision reason before changing annotations.");
  if ("propositions" in document) {
    const history = toInvestigation(previous);
    const people = reassessed.map((personId) => ({ propositionId: proposition ?? "", personId }));
    const revision = { reason, document, supersedes, reassessed: people };
    return { ...history, revisions: [...history.revisions, revision] };
  }
  if (previous?.schemaVersion === 3) throw new Error("A version-3 history needs a snapshot.");
  const revisions =
    previous?.schemaVersion === 2
      ? previous.revisions
      : previous
        ? [{ reason: importedReason, document: previous }]
        : [];
  const revision = { reason, document, reassessedPersonIds: reassessed, supersedes };
  return { schema, schemaVersion: 2, revisions: [...revisions, revision] };
}

function score(label: string, text: string) {
  if (!text.trim()) return undefined;
  const value = Number(text);
  if (!Number.isFinite(value) || value < 0 || value > 1) {
    throw new Error(`${label} must be between 0 and 1.`);
  }
  return value;
}

function freeId(prefix: string, used: Set<string>, first = 1) {
  let next = first;
  while (used.has(`${prefix}-${next}`)) next++;
  return `${prefix}-${next}`;
}

export function findPerson(
  document: SingleDocument | Snapshot,
  evidence: EvidenceRecord | undefined,
) {
  return document.people.find(
    (person) =>
      person.subjectId === evidence?.subject &&
      person.scopeId === evidence?.source.scopeId &&
      person.sourceRepository === evidence?.source.repository,
  );
}

/** Adds an observation, or replaces the one being corrected under a new id. */
export function recordObservation(
  annotations: Annotations | null,
  evidence: EvidenceRecord | undefined,
  draft: RecordDraft,
  proposition: string | undefined,
  correcting?: string,
): Edit {
  const document = structuredClone(currentDocument(annotations));
  if ("propositions" in document && !proposition) {
    throw new Error("Add a proposition before recording an observation.");
  }
  if (![document.people, document.observations, document.assessments].every(Array.isArray)) {
    throw new Error("Open a valid person-attribution document.");
  }
  if (!evidence?.subject || !evidence.source?.scopeId) {
    throw new Error("Selected evidence must identify a source-local person.");
  }
  const name = draft.name.trim();
  const { passage, kind, stance } = draft;
  const [start, end] = [Number(draft.start), Number(draft.end)];
  const offsets = Number.isSafeInteger(start) && Number.isSafeInteger(end) && 0 <= start;
  if (!name || !passage.trim() || !offsets || end <= start) {
    throw new Error("Provide a name, an exact passage, and valid source offsets.");
  }
  if (passage.length > 4096) throw new Error("Passage exceeds 4096 bytes.");
  const observed = score("Confidence (observation)", draft.observationScore);
  const personScore = score("Confidence (person)", draft.personScore);
  const conviction = score("Conviction", draft.convictionScore);
  if ((conviction === undefined) !== (draft.convictionBasis === "")) {
    throw new Error("Select a conviction basis and value together, or leave both unknown.");
  }
  const scored = observed !== undefined || conviction !== undefined;
  if (kind === "quotation_or_criticism" && (stance !== "no_stance" || scored)) {
    throw new Error(
      "A quotation/criticism is not an endorsement. Set the stance to “No stance” and leave scores unknown.",
    );
  }
  if (stance === "suspends_judgment" && (kind === "inferred_belief" || conviction !== undefined)) {
    throw new Error(
      "Explicit suspension must be expressed or reported, not inferred, and has no conviction about P.",
    );
  }
  if (observed === undefined && (conviction !== undefined || personScore !== undefined)) {
    throw new Error("A person-confidence or conviction score needs a scored observation.");
  }

  let person = findPerson(document, evidence);
  if (person) person.displayName = name;
  else {
    const taken = new Set(document.people.map(({ id }) => id));
    person = {
      id: taken.has(evidence.subject)
        ? freeId(`${evidence.subject}-source`, taken)
        : evidence.subject,
      subjectId: evidence.subject,
      scopeId: evidence.source.scopeId,
      sourceRepository: evidence.source.repository,
      displayName: name,
    };
    document.people.push(person);
  }
  const personId = person.id;
  const bound = "propositions" in document ? { propositionId: proposition } : {};
  const dates = Object.entries({
    expressedAt: draft.expressedAt.trim(),
    publishedAt: draft.publishedAt.trim(),
    discoveredAt: draft.discoveredAt.trim(),
  }).filter(([, date]) => date);
  const observation: Observation = {
    id: freeId("manual", new Set(allObservations(annotations).map(({ id }) => id))),
    personId,
    evidenceId: evidence.id,
    kind,
    stance,
    passage,
    span: { start, end },
    ...bound,
    ...Object.fromEntries(dates),
  };
  if (observed !== undefined) {
    observation.confidenceObservation = { value: observed, assessedBy: analyst };
  }
  if (conviction !== undefined) {
    observation.conviction = {
      value: conviction,
      basis: draft.convictionBasis,
      assessedBy: analyst,
    };
  }
  const supersedes: Supersedes = {};
  if (correcting !== undefined) {
    const original = document.observations.find((item) => item.id === correcting);
    if (original?.personId !== personId) {
      throw new Error("A correction must retain the same source-local person.");
    }
    document.observations = document.observations.filter((item) => item !== original);
    supersedes[observation.id] = correcting;
  }
  document.observations.push(observation);
  // An earlier confidence in this person did not consider the new evidence, so it is unknown now.
  document.assessments = document.assessments.filter(
    (item) => item.personId !== personId || !belongsTo(document, item, proposition),
  );
  if (personScore === undefined) return { document, supersedes };
  document.assessments.push({
    personId,
    stance,
    confidencePerson: { value: personScore, assessedBy: analyst },
    observationIds: [observation.id],
    reviewedConflicts: draft.reviewedConflicts,
    ...bound,
  });
  return { document, supersedes, reassessed: [personId] };
}

export function withdrawObservation(annotations: Annotations | null, id: string): Edit {
  const document = structuredClone(currentDocument(annotations));
  const withdrawn = document.observations.find((item) => item.id === id);
  if (!withdrawn) throw new Error("Observation is no longer current.");
  document.observations = document.observations.filter((item) => item !== withdrawn);
  document.assessments = document.assessments.filter(
    (item) =>
      item.personId !== withdrawn.personId || item.propositionId !== withdrawn.propositionId,
  );
  return { document };
}

export function reassess(
  annotations: Annotations | null,
  draft: AssessmentDraft,
  proposition: string | undefined,
): Edit {
  const document = structuredClone(currentDocument(annotations));
  const { personId } = draft;
  const current = draft.scope === "current";
  const assessment: Assessment = {
    personId,
    stance: draft.stance,
    observationIds: draft.support,
    reviewedConflicts: draft.reviewedConflicts,
  };
  const value = score("Reviewed confidence (person)", draft.score);
  if (value !== undefined) assessment.confidencePerson = { value, assessedBy: analyst };
  if ("propositions" in document) assessment.propositionId = proposition;
  if (current) {
    assessment.timeScope = "current";
    assessment.rationale = draft.rationale;
    if (draft.asOf.trim()) assessment.asOf = draft.asOf.trim();
  }
  document.assessments = document.assessments.filter(
    (item) =>
      item.personId !== personId ||
      !belongsTo(document, item, proposition) ||
      (item.timeScope === "current") !== current,
  );
  // "No reviewed stance" removes the assessment.
  if (assessment.stance !== "no_stance") document.assessments.push(assessment);
  return { document, reassessed: [personId] };
}

export function addProposition(
  annotations: Annotations | null,
  { text, scope }: Omit<Proposition, "id">,
): Edit {
  if (!text.trim() || !scope.trim()) {
    throw new Error("A new proposition needs its exact wording and scope.");
  }
  const document = snapshotOf(annotations);
  const used = new Set(document.propositions.map(({ id }) => id));
  const id = freeId("proposition", used, used.size + 1);
  document.propositions.push({ id, text: text.trim(), scope: scope.trim() });
  return { document };
}

const usedIds = (annotations: Annotations | null, field: "relationships" | "contextDistinctions") =>
  new Set(
    allDocuments(annotations).flatMap((document) =>
      "propositions" in document ? (document[field] ?? []).map(({ id }) => id) : [],
    ),
  );

export function suggestRelationship(
  annotations: Annotations | null,
  draft: RelationshipDraft,
  correcting?: string,
): Edit {
  const document = snapshotOf(annotations);
  const link: Relationship = {
    id: freeId("link", usedIds(annotations, "relationships")),
    kind: draft.kind,
    fromPropositionId: draft.from,
    toPropositionId: draft.to,
    context: draft.context,
    reasoning: draft.reasoning,
    suggestedBy: analyst,
    review: { status: "suggested" },
  };
  const confidence = score("Confidence (relationship)", draft.confidence);
  if (confidence !== undefined) {
    link.confidenceRelation = { value: confidence, assessedBy: analyst };
  }
  if (correcting !== undefined) {
    link.supersedes = correcting;
    document.relationships = document.relationships.filter(({ id }) => id !== correcting);
  }
  document.relationships.push(link);
  return { document };
}

const reviewOf = (status: string, note: string) =>
  note.trim() ? { status, note: note.trim() } : { status };

export function reviewRelationship(
  annotations: Annotations | null,
  id: string,
  status: string,
  note: string,
): Edit {
  const document = snapshotOf(annotations);
  const link = document.relationships.find((item) => item.id === id);
  if (!link) throw new Error("Relationship is no longer current.");
  link.review = reviewOf(status, note);
  return { document };
}

export function findRelationship(annotations: Annotations | null, id: string) {
  return snapshotOf(annotations).relationships.find((item) => item.id === id);
}

export function suggestContext(
  annotations: Annotations | null,
  draft: ContextDraft,
  proposition: string | undefined,
  correcting?: string,
): Edit {
  const document = snapshotOf(annotations);
  const id = freeId("context", usedIds(annotations, "contextDistinctions"));
  const scopes = [draft.first, draft.second].map((side, index) => ({
    proposition: {
      id: `${id}-scope-${index + 1}`,
      text: side.text.trim(),
      scope: side.scope.trim(),
    },
    observationIds: side.observations,
  }));
  if (scopes.some((scope) => !scope.proposition.text || !scope.proposition.scope)) {
    throw new Error("Each scoped proposition needs its wording and scope.");
  }
  const item: ContextDistinction = {
    id,
    propositionId: proposition ?? document.propositions[0]?.id ?? "",
    dimension: draft.dimension,
    supportingObservationIds: draft.support,
    reasoning: draft.reasoning,
    scopes,
    suggestedBy: analyst,
    review: { status: "suggested" },
  };
  const confidence = score("Confidence (distinction)", draft.confidence);
  if (confidence !== undefined) {
    item.confidenceDistinction = { value: confidence, assessedBy: analyst };
  }
  if (correcting !== undefined) item.supersedes = correcting;
  document.contextDistinctions = [
    ...(document.contextDistinctions ?? []).filter((entry) => entry.id !== correcting),
    item,
  ];
  return { document };
}

/** Accepting adds the scoped propositions and moves each assigned observation as a correction. */
export function reviewContext(
  annotations: Annotations | null,
  id: string,
  status: string,
  note: string,
): Edit {
  const document = snapshotOf(annotations);
  const item = document.contextDistinctions?.find((entry) => entry.id === id);
  if (!item) throw new Error("Context distinction is no longer current.");
  item.review = reviewOf(status, note);
  if (status !== "accepted") return { document };

  const supersedes: Supersedes = {};
  const used = new Set(allObservations(annotations).map((observation) => observation.id));
  const moved = new Set<string>();
  for (const scope of item.scopes) {
    document.propositions.push(scope.proposition);
    for (const old of scope.observationIds) {
      const original = document.observations.find(
        (entry) => entry.id === old && entry.propositionId === item.propositionId,
      );
      if (!original) {
        throw new Error(
          `Observation ${old} is no longer on this proposition; correct the context distinction first.`,
        );
      }
      const next = freeId("manual", used);
      used.add(next);
      document.observations = document.observations.filter((entry) => entry !== original);
      document.observations.push({ ...original, id: next, propositionId: scope.proposition.id });
      supersedes[next] = old;
      moved.add(original.personId);
    }
  }
  // Assessments that rested on moved observations no longer apply. History keeps them.
  document.assessments = document.assessments.filter(
    (entry) => entry.propositionId !== item.propositionId || !moved.has(entry.personId),
  );
  return { document, supersedes };
}

export function findContext(annotations: Annotations | null, id: string) {
  return snapshotOf(annotations).contextDistinctions?.find((item) => item.id === id);
}
