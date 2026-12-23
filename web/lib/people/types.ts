// The annotation file format, as Rust reads it.
export type Stance = "endorses" | "endorses_negation" | "suspends_judgment" | "no_stance";
export type Proposition = { id: string; text: string; scope: string };
export type Score = { value: number; assessedBy: string };
export type Conviction = { value: number; basis: string; assessedBy: string };
export type Person = {
  id: string;
  subjectId: string;
  scopeId: string;
  sourceRepository: string;
  displayName: string;
};
export type Observation = {
  id: string;
  propositionId?: string;
  personId: string;
  evidenceId: string;
  kind: string;
  stance: string;
  passage: string;
  span: { start: number; end: number };
  confidenceObservation?: Score;
  conviction?: Conviction;
  expressedAt?: string;
  publishedAt?: string;
  discoveredAt?: string;
};
export type Assessment = {
  propositionId?: string;
  personId: string;
  stance: string;
  confidencePerson?: Score;
  observationIds: string[];
  reviewedConflicts: boolean;
  timeScope?: string;
  rationale?: string;
  asOf?: string;
};
export type Review = { status: string; note?: string };
export type Relationship = {
  id: string;
  kind: string;
  fromPropositionId: string;
  toPropositionId: string;
  context: string;
  reasoning: string;
  confidenceRelation?: Score;
  suggestedBy: string;
  review: Review;
  supersedes?: string;
};
export type ContextDistinction = {
  id: string;
  propositionId: string;
  dimension: string;
  supportingObservationIds: string[];
  reasoning: string;
  confidenceDistinction?: Score;
  scopes: { proposition: Proposition; observationIds: string[] }[];
  suggestedBy: string;
  review: Review;
  supersedes?: string;
};

type Common = { people: Person[]; observations: Observation[]; assessments: Assessment[] };
/** Versions 1 and 2 describe one proposition. */
export type SingleDocument = Common & {
  schema: string;
  schemaVersion: 1;
  proposition: Proposition;
};
/** Version 3 holds several propositions and what relates them. */
export type Snapshot = Common & {
  propositions: Proposition[];
  relationships: Relationship[];
  contextDistinctions?: ContextDistinction[];
};
export type Supersedes = Record<string, string>;
export type Annotations =
  | SingleDocument
  | {
      schema: string;
      schemaVersion: 2;
      revisions: {
        reason: string;
        document: SingleDocument;
        reassessedPersonIds?: string[];
        supersedes?: Supersedes;
      }[];
    }
  | {
      schema: string;
      schemaVersion: 3;
      revisions: {
        reason: string;
        document: Snapshot;
        reassessed?: { propositionId: string; personId: string }[];
        supersedes?: Supersedes;
      }[];
    };

export type Investigation = { id: string; name: string; createdAt: string };
export type EvidenceRecord = {
  id: string;
  subject?: string;
  source: { repository: string; scopeId?: string; recordId: string };
};
export type StoredBatch = { importedAt: string; batch: { evidence?: EvidenceRecord[] } };
export type Project = {
  schema: string;
  schemaVersion: number;
  investigation: Investigation;
  evidenceBatches: StoredBatch[];
  annotations: Annotations | null;
};

// What Rust reports back.
export type ReportedScore = { value: number; assessedBy?: string; assessed_by?: string };
type MediaTime = { pts: number; timebase: { num: number; den: number } };
export type ObservationReport = {
  id: string;
  kind: string;
  stance: string;
  passage: string;
  span: { start: number; end: number };
  confidence_observation: ReportedScore | null;
  conviction: { value: number; basis: string; assessed_by: string } | null;
  expressed_at: string | null;
  published_at: string | null;
  discovered_at: string | null;
  evidence: {
    id: string;
    family_id: string;
    source_repository: string;
    source_scope_id: string;
    source_record_id: string;
    source_revision: string;
    producer_name: string;
    producer_revision: string;
    producer_model: string | null;
    producer_config_hash: string | null;
    policy_profile: string;
    authorized_purpose: string;
    media_span: { start: MediaTime; end: MediaTime } | null;
    scene_ids: string[];
  };
};
export type PersonReport = {
  id: string;
  display_name: string;
  scope_id: string;
  source_repository: string;
  subject_id: string;
  assessment_status: string;
  stance: string | null;
  confidence_person: ReportedScore | null;
  supporting_observation_ids: string[];
  has_conflicting_positions: boolean;
  conflicting_observation_ids: string[];
  last_documented: {
    stance: string;
    expressed_at: string[];
    observation_ids: string[];
    undated_observation_ids: string[];
  } | null;
  current_stance: {
    status: string;
    stance: string | null;
    as_of: string | null;
    rationale: string | null;
  };
  observations: ObservationReport[];
};
export type RevisionReport = {
  revision: number;
  reason: string;
  people: PersonReport[];
  supersedes: Supersedes;
};
export type PropositionReport = {
  proposition: Proposition;
  people: PersonReport[];
  history: RevisionReport[];
  supersedes: Supersedes;
  context_review: string[];
  scoped_from: string | null;
};
export type RelationshipReport = {
  id: string;
  kind: string;
  from_proposition_id: string;
  to_proposition_id: string;
  directed: boolean;
  context: string;
  reasoning: string;
  confidence_relation: ReportedScore | null;
  suggested_by: string;
  review_status: string;
  review_note: string | null;
  supersedes: string | null;
  receipt?: {
    provider: string;
    model: string;
    model_revision: string;
    runtime: string;
    selected_option: string;
    proposition_a: string;
    proposition_b: string;
    scores: Record<string, number>;
    evidence_ids: string[];
    policy_profile: string;
    prompt_sha256: string;
  } | null;
};
export type ContextReport = {
  id: string;
  proposition_id: string;
  dimension: string;
  supporting_observation_ids: string[];
  reasoning: string;
  confidence_distinction: ReportedScore | null;
  scopes: { proposition: Proposition; observation_ids: string[] }[];
  suggested_by: string;
  review_status: string;
  review_note: string | null;
  supersedes: string | null;
  accepted_in_revision: number | null;
  moved_observations: Supersedes;
};
export type InvestigationReport = {
  report: "person_belief_investigation";
  revision?: number;
  revision_reason?: string;
  propositions: PropositionReport[];
  relationships: RelationshipReport[];
  relationship_history: {
    revision: number;
    reason: string;
    relationships: RelationshipReport[];
  }[];
  context_distinctions: ContextReport[];
  context_distinction_history: {
    revision: number;
    reason: string;
    context_distinctions: ContextReport[];
  }[];
};
export type SingleReport = {
  report: "person_belief_comparison";
  revision?: number;
  revision_reason?: string;
  proposition: Proposition;
  people: PersonReport[];
  history?: RevisionReport[];
  supersedes?: Supersedes;
};
export type ComparisonReport = InvestigationReport | SingleReport;
export type ProjectReport = { batches: unknown[]; comparison: ComparisonReport | null };
