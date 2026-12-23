//! Proposes person-belief attributions from a source document (belief-lab#36).
//!
//! ```text
//! producer transcript + speaker turns ─┐
//! prepared text ───────────────────────┴─> SourceDocument ─┐
//! producer claim candidates (proposition-api) ─────────────┤
//! investigation people and scoped propositions ────────────┴─> stance decisions ─> proposals
//! ```
//!
//! [`document`] joins text to speakers, [`candidates`] holds the producer claim-candidate
//! contract, and [`stance`] asks a policy-gated semantic decision engine what each verified
//! statement shows about a person's position on each scoped proposition.
//! [`propose_attributions`] is the one entry point for every source kind. A proposal is an
//! unreviewed suggestion with its decision receipt; nothing here asserts that a proposition is
//! true, and a model score is never relabelled as a confidence.
pub mod candidates;
pub mod document;
pub mod stance;

use crate::attribution::ScopedProposition;
use belief_policy::PolicyConfig;
use candidates::{Candidate, SourcePerson};
use document::SourceDocument;
use semantic_decision::{
    AuthorizedDecisionRequest, DecisionEngineError, SemanticDecisionEngine, SemanticDecisionReceipt,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use stance::{
    ProposalConfig, Proposals, SourceProvenance, StanceDecision, StanceRequest, StatementSet,
};
use std::error::Error;

/// Default [`ProposalConfig::min_option_score`]: propose a reading only when the engine all but
/// excludes the alternatives. Weaker readings are abstentions (unknown is a valid outcome).
pub const DEFAULT_MIN_OPTION_SCORE: f64 = 0.9;
/// Decisions per engine call; stored decisions are saved after each call.
pub const DEFAULT_BATCH_SIZE: usize = 64;

/// The people and scoped propositions an investigation asks about.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InvestigationSeed {
    pub people: Vec<SourcePerson>,
    pub propositions: Vec<ScopedProposition>,
}

pub struct ProposalInput<'a> {
    pub document: &'a SourceDocument,
    pub people: &'a [SourcePerson],
    pub propositions: &'a [ScopedProposition],
    pub candidates: &'a [Candidate],
    pub provenance: &'a SourceProvenance,
    pub policy: &'a PolicyConfig,
    pub config: ProposalConfig,
}

/// Everything one proposal run produced.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProposalRun {
    pub statements: StatementSet,
    /// Every decision the proposals rest on, in request order, with its receipt.
    pub decisions: Vec<StanceDecision>,
    pub proposals: Proposals,
    /// `belief_evidence_interchange` batch of the evidence the observations reference.
    pub evidence: Value,
    /// `belief_person_attributions` investigation of the unreviewed proposals.
    pub investigation: Value,
}

/// Verifies the candidates, admits them under the policy, decides every statement, holder and
/// proposition the caller has no stored decision for, and maps the readings to proposals.
///
/// `known` are decisions stored by an earlier run; `saved` receives all decisions so far after
/// each engine call. Policy refusal fails the run before the engine is asked anything.
pub fn propose_attributions(
    input: &ProposalInput<'_>,
    engine: &dyn SemanticDecisionEngine,
    engine_key: &str,
    known: &[StanceDecision],
    batch_size: usize,
    saved: impl FnMut(&[StanceDecision]) -> Result<(), Box<dyn Error>>,
) -> Result<ProposalRun, Box<dyn Error>> {
    let statements = stance::statements(input.document, input.people, input.candidates);
    let requests: Vec<StanceRequest> = stance::stance_requests(
        input.document,
        input.people,
        input.propositions,
        &statements,
        input.provenance,
        input.policy,
    )?;
    let decisions = stance::decide(
        engine,
        engine_key,
        &statements.statements,
        &requests,
        known,
        batch_size,
        saved,
    )?;
    let proposals = stance::propose(&statements.statements, &decisions, input.config);
    let (evidence, investigation) = stance::export_investigation(
        input.document,
        input.people,
        input.propositions,
        &statements.statements,
        &proposals.proposals,
        input.provenance,
        "Unreviewed attribution proposals from stance decisions",
    );
    Ok(ProposalRun {
        statements,
        decisions,
        proposals,
        evidence,
        investigation,
    })
}

/// A plain-text view of the proposals: per proposition and person, what each proposed
/// observation says, who reported it, when, and the quoted source words.
pub fn summary_text(
    run: &ProposalRun,
    people: &[SourcePerson],
    propositions: &[ScopedProposition],
) -> String {
    let name = |id: &str| {
        people
            .iter()
            .find(|person| person.id == id)
            .map_or(id, |person| person.display_name.as_str())
            .to_owned()
    };
    let mut out = format!(
        "Attribution proposals (unreviewed): {} of {} claim candidates verified, {} decisions, {} proposals, {} abstentions.\n",
        run.statements.statements.len(),
        run.statements.candidates,
        run.decisions.len(),
        run.proposals.proposals.len(),
        run.proposals.abstained.len(),
    );
    for proposition in propositions {
        out.push_str(&format!("\n{} [{}]\n", proposition.text, proposition.id));
        let mut any = false;
        for person in people {
            let observed: Vec<_> = run
                .proposals
                .proposals
                .iter()
                .filter(|proposal| {
                    proposal.proposition == proposition.id && proposal.person == person.id
                })
                .collect();
            if observed.is_empty() {
                continue;
            }
            any = true;
            out.push_str(&format!("  {}\n", person.display_name));
            for proposal in observed {
                let mut what = format!("{} ({})", proposal.stance, proposal.kind);
                if let Some(via) = &proposal.via {
                    what.push_str(&format!(", reported by {}", name(via)));
                }
                if let (Some(about), Some(stance)) =
                    (&proposal.about_person, &proposal.attributed_stance)
                {
                    what.push_str(&format!(", reports that {} {stance}", name(about)));
                }
                if proposal.hedged {
                    what.push_str(", hedged");
                }
                let time = proposal.seconds.map_or(String::new(), |seconds| {
                    let seconds = seconds.round() as u64;
                    format!(" at {}:{:02}", seconds / 60, seconds % 60)
                });
                out.push_str(&format!("    {what}{time}: \"{}\"\n", proposal.quote));
            }
        }
        if !any {
            out.push_str("  no stance evidence\n");
        }
    }
    out
}

/// An engine for replaying a stored run: it decides nothing, so a request without a stored
/// decision fails instead of silently running a model.
pub struct StoredDecisionsOnly;

impl SemanticDecisionEngine for StoredDecisionsOnly {
    fn name(&self) -> &'static str {
        "stored-decisions-only"
    }

    fn decide(
        &self,
        request: &AuthorizedDecisionRequest,
    ) -> Result<SemanticDecisionReceipt, DecisionEngineError> {
        Err(DecisionEngineError::new(format!(
            "no stored decision answers {}; run the decision engine first",
            request.request().id()
        )))
    }
}
