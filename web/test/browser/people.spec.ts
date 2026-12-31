import { readFileSync } from "node:fs";

import type { Page } from "@playwright/test";

import type {
  Annotations,
  InvestigationReport,
  PersonReport,
  Project,
} from "../../lib/people/types";
import { downloaded, expect, json, savedInBrowser, test, watch } from "./lab";

const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });
const comparison = (page: Page) => page.getByRole("region", { name: "Comparison", exact: true });
const status = (page: Page) => page.getByRole("status");
const person = (people: PersonReport[], id: string) => people.find((entry) => entry.id === id)!;

/** The one-proposition report of the first two annotation versions. */
type Single = InvestigationReport["propositions"][number] & {
  report: string;
  revision: number;
};
const report = async <T = Single>(page: Page) =>
  JSON.parse((await page.locator("#comparison-json").textContent())!) as T;
const investigation = (page: Page) => report<InvestigationReport>(page);
const entryOf = (view: InvestigationReport, id: string) =>
  view.propositions.find((entry) => entry.proposition.id === id)!;

async function open(page: Page) {
  await page.goto("people/");
  await expect(status(page)).toHaveText("Comparison ready.");
}

const tabs = {
  "Record attribution and compare": "Record",
  "Reassess person and compare": "Reassess",
  "Add proposition": "Relate propositions",
  "Suggest relationship": "Relate propositions",
  "Suggest context distinction": "Context mismatch",
};
/** Fills one of the four forms and sends it. Lists choose, everything else is typed. */
async function submit(
  page: Page,
  action: keyof typeof tabs,
  reason: string,
  values: Record<string, string | string[]> = {},
) {
  await page.getByRole("tab", { name: tabs[action] }).click();
  await field(page, "Revision reason").fill(reason);
  for (const [name, value] of Object.entries(values)) {
    const control = field(page, name);
    if (await control.evaluate((element) => element.tagName === "SELECT")) {
      await control.selectOption(value);
    } else await control.fill(value as string);
  }
  await button(page, action).click();
}
const accepted = (page: Page, revision: number) =>
  expect(page.locator("[data-revision]")).toHaveAttribute("data-revision", String(revision));

const passage = (text: string, start = 0) => ({
  "Source passage": text,
  "Source span start offset": String(start),
  "Source span end offset": String(start + text.length),
});
const quotation = {
  "Evidence record": "e-quote",
  "Attribution type": "quotation_or_criticism",
  "Observed stance": "no_stance",
};

test("two people hold opposing positions with three separate scores", async ({ page }) => {
  await open(page);
  const { people, ...rest } = await report(page);
  expect(people.map(({ stance }) => stance)).toEqual(["endorses", "endorses_negation"]);
  const [blogger] = people;
  expect(blogger!.confidence_person).toMatchObject({ value: 0.91, assessedBy: "scripted_example" });
  expect(blogger!.observations[1]!.confidence_observation!.value).toBe(0.98);
  expect(blogger!.observations[1]!.conviction).toMatchObject({
    value: 0.3,
    basis: "self_reported",
  });
  // Nobody's position is presented as a truth score.
  expect(rest).not.toHaveProperty("soft_truth");
  expect(rest).not.toHaveProperty("truth");

  const card = comparison(page).locator('[data-person="blogger-a"]');
  await expect(card.getByText("0.91, scripted example", { exact: true })).toBeVisible();
  await expect(card.getByText("0.98, scripted example", { exact: true })).toBeVisible();
  await expect(
    card.getByText("I think the effect may last into 2027, but I'm only about 30% sure."),
  ).toBeVisible();
  const other = comparison(page).locator('[data-person="researcher-b"]');
  await expect(
    other.getByText("Endorses not-P, expressed 2024 (b-reported)", { exact: true }),
  ).toBeVisible();
  await expect(other.getByText("Unknown, no reviewed estimate")).toBeVisible();
  expect(person(people, "researcher-b")).toMatchObject({
    current_stance: { status: "unknown" },
    last_documented: {
      stance: "endorses_negation",
      expressed_at: ["2024"],
      undated_observation_ids: ["b-inferred"],
    },
  });
});

test("every change keeps the past, and the history moves between browsers", async ({
  page,
  browser,
  isMobile,
}) => {
  test.slow();
  await open(page);
  const first = await report(page);
  const annotations = field(page, "Person-attribution annotations");
  const before = await annotations.inputValue();
  await submit(page, "Record attribution and compare", "", {
    ...quotation,
    ...passage("A researcher was quoted, but the author did not endorse that statement."),
  });
  await expect(status(page)).toHaveAttribute("data-error", "true");
  await expect(status(page)).toContainText(/revision reason/i);
  expect(await annotations.inputValue()).toBe(before);

  // New evidence makes the earlier confidence in this person unknown.
  await submit(page, "Record attribution and compare", "Record a quotation");
  await accepted(page, 2);
  let now = await report(page);
  expect(now.people[0]!.observations).toHaveLength(3);
  expect(now.people[0]!.confidence_person).toBeNull();
  expect(now.people[0]!.observations[2]!.kind).toBe("quotation_or_criticism");
  expect(now.history).toHaveLength(1);
  expect(now.history[0]!.people).toEqual(first.people);
  await page.getByText(/^Historical revision 1: /).click();
  await expect(
    page.getByText("Investigator-supplied historical annotation snapshot", { exact: false }),
  ).toBeVisible();

  // Quoted text is kept to the byte.
  const exact = "  A source-local quotation.\n";
  await submit(page, "Record attribution and compare", "Keep whitespace", passage(exact, 17));
  await accepted(page, 3);
  now = await report(page);
  const recorded = now.people[0]!.observations.find(({ id }) => id === "manual-2");
  expect(recorded).toMatchObject({ passage: exact, span: { start: 17, end: 17 + exact.length } });
  const file = await downloaded(page, button(page, "Download editable annotations"));
  expect(file.name).toBe("person-attributions.json");
  const exported = JSON.parse(file.text) as Annotations & {
    schemaVersion: number;
    revisions: { document: { observations: { id: string; passage: string }[] } }[];
  };
  expect(exported.schemaVersion).toBe(2);
  expect(exported.revisions).toHaveLength(3);
  const current = exported.revisions.at(-1)!.document.observations;
  expect(current.map(({ id }) => id)).toContain("manual-1");
  expect(current.find(({ id }) => id === "manual-2")!.passage).toBe(exact);

  const corrected = "  Corrected quotation.\n";
  await button(page, "Correct manual-2").click();
  await expect(field(page, "Source passage")).toHaveValue(exact);
  await submit(page, "Record attribution and compare", "Correct it", passage(corrected, 17));
  await accepted(page, 4);
  now = await report(page);
  const ids = (people: PersonReport[]) => people[0]!.observations.map(({ id }) => id);
  expect(now.supersedes["manual-3"]).toBe("manual-2");
  expect(ids(now.people)).not.toContain("manual-2");
  expect(now.people[0]!.observations.at(-1)!.passage).toBe(corrected);
  expect(ids(now.history[2]!.people)).toContain("manual-2");

  await field(page, "Revision reason").fill("Withdraw it");
  await button(page, "Withdraw manual-3").click();
  await accepted(page, 5);
  now = await report(page);
  expect(ids(now.people)).not.toContain("manual-3");
  expect(ids(now.history[3]!.people)).toContain("manual-3");

  // A review that repeats the same score is still a review of its own.
  for (const [index, reason] of ["Reassess", "Review again with the same score"].entries()) {
    await submit(page, "Reassess person and compare", reason, {
      "Person to reassess": "blogger-a",
      "Assessed stance": "endorses",
      "Reviewed confidence (person)": "0.91",
      "Supporting observations": ["a-stated"],
    });
    await accepted(page, 6 + index);
  }
  now = await report(page);
  expect(now.people[0]!.confidence_person!.value).toBe(0.91);
  expect(now.history[4]!.people[0]!.confidence_person).toBeNull();
  expect(now.history[5]!.people[0]!.confidence_person!.value).toBe(0.91);
  expect(now.people[1]).toEqual(first.people[1]);
  await expect(
    comparison(page).getByText("Contributing observations: a-stated", { exact: true }).first(),
  ).toBeVisible();

  // Another browser replays the exported history, refuses broken ones and continues.
  const history = await downloaded(page, button(page, "Download editable annotations"));
  const other = await browser.newContext(isMobile ? { viewport: { width: 390, height: 844 } } : {});
  const check = watch(other);
  const second = await other.newPage();
  await second.goto(page.url());
  await expect(status(second)).toHaveText("Comparison ready.");
  await second.getByText("Evidence and annotations as JSON").click();
  const upload = field(second, "Open an annotation file");
  await upload.setInputFiles(json(history.text));
  await accepted(second, 7);
  expect(await report(second)).toEqual(now);
  const valid = await field(second, "Person-attribution annotations").inputValue();
  const wrongSource = JSON.parse(valid);
  wrongSource.revisions[0].document.people[0].sourceRepository = "wrong-source";
  const noReason = JSON.parse(valid);
  noReason.revisions[0].reason = " ";
  for (const broken of ["not JSON", wrongSource, noReason]) {
    await button(second, "Compare positions").click();
    await expect(status(second)).toHaveText("Comparison ready.");
    await upload.setInputFiles(json(broken));
    await expect(status(second)).toHaveAttribute("data-error", "true");
    expect(await field(second, "Person-attribution annotations").inputValue()).toBe(valid);
    expect(await report(second)).toEqual(now);
  }
  await submit(second, "Record attribution and compare", "Continue elsewhere", {
    ...quotation,
    ...passage("A continued annotation after transfer."),
  });
  await accepted(second, 8);
  const continued = await report(second);
  expect(continued.history).toHaveLength(7);
  const back = await downloaded(second, button(second, "Download editable annotations"));
  await page.getByText("Evidence and annotations as JSON").click();
  await field(page, "Open an annotation file").setInputFiles(json(back.text));
  await accepted(page, 8);
  expect(await report(page)).toEqual(continued);
  await check();
  await other.close();
});

test("withholding judgment and guessing today's position stay separate", async ({ page }) => {
  await open(page);
  const suspension = {
    "Evidence record": "e-blog",
    "Attribution type": "inferred_belief",
    "Observed stance": "suspends_judgment",
    ...passage("I honestly don't know yet whether it lasts."),
    "Expressed on": "2026-09",
  };
  await submit(page, "Record attribution and compare", "A later statement", suspension);
  await expect(status(page)).toContainText("not inferred");
  await submit(page, "Record attribution and compare", "A later statement", {
    ...suspension,
    "Attribution type": "explicit_endorsement",
  });
  await accepted(page, 2);
  expect(person((await report(page)).people, "blogger-a")).toMatchObject({
    assessment_status: "unassessed",
    stance: null,
    has_conflicting_positions: false,
    last_documented: { stance: "suspends_judgment" },
  });
  await expect(
    comparison(page).getByText(/^Explicitly suspends judgment, expressed 2026-09/),
  ).toBeVisible();

  await submit(page, "Reassess person and compare", "Estimate today's position", {
    "Person to reassess": "researcher-b",
    Assessment: "current",
    "Assessed stance": "endorses_negation",
    "Supporting observations": ["b-reported"],
    "Estimate as of": "2026-10",
  });
  await expect(status(page)).toContainText("rationale");
  await submit(page, "Reassess person and compare", "Estimate today's position", {
    "Rationale for a current-stance estimate": "Only a 2024 interview; no newer statement.",
  });
  await accepted(page, 3);
  expect(person((await report(page)).people, "researcher-b")).toMatchObject({
    current_stance: { status: "estimated", as_of: "2026-10" },
    stance: "endorses_negation",
    confidence_person: { value: 0.73 },
    last_documented: { expressed_at: ["2024"] },
  });
  await expect(
    comparison(page).getByText(
      "Endorses not-P as of 2026-10. Only a 2024 interview; no newer statement.",
    ),
  ).toBeVisible();
});

test("related propositions keep their own observations", async ({ page, browser }) => {
  test.slow();
  await open(page);
  await submit(page, "Add proposition", "Add the 2026 proposition", {
    "New proposition text": "The intervention's effects last through 2026",
    "New proposition scope": "Adults who received intervention X in 2026",
  });
  await accepted(page, 2);
  let view = await investigation(page);
  expect(view.report).toBe("person_belief_investigation");
  expect(view.propositions).toHaveLength(2);
  const annotations = field(page, "Person-attribution annotations");
  expect(JSON.parse(await annotations.inputValue()).schemaVersion).toBe(3);

  await submit(page, "Suggest relationship", "P implies Q", {
    "From proposition": "effects-2027",
    Relationship: "implication",
    "To proposition": "proposition-2",
    "Context in which it holds": 'Same adults; "through" means continuously',
    "Source-grounded reasoning": "Lasting through 2027 includes lasting through 2026.",
  });
  await accepted(page, 3);
  await field(page, "Review note").fill("Scopes match");
  await field(page, "Revision reason").fill("Accept the implication");
  await button(page, "Accept link-1").click();
  await accepted(page, 4);
  view = await investigation(page);
  expect(view.relationships).toHaveLength(1);
  expect(view.relationships[0]).toMatchObject({
    review_status: "accepted",
    from_proposition_id: "effects-2027",
    directed: true,
  });
  // An accepted implication gives nobody a position on the second proposition.
  for (const entry of entryOf(view, "proposition-2").people) {
    expect(entry).toMatchObject({ assessment_status: "no_stance_evidence", observations: [] });
  }
  await expect(
    page
      .getByRole("region", { name: "Relationships", exact: true })
      .getByText(
        "Suggested relationship: implies (this direction only, the reverse is not implied), accepted",
      ),
  ).toBeVisible();

  await button(page, "Correct link-1").click();
  await submit(page, "Suggest relationship", "Only a partial overlap", {
    Relationship: "partial_overlap",
  });
  await accepted(page, 5);
  view = await investigation(page);
  expect(view.relationships[0]).toMatchObject({ supersedes: "link-1", directed: false });
  expect(
    view.relationship_history.flatMap(({ relationships }) => relationships.map(({ id }) => id)),
  ).toContain("link-1");

  await field(page, "Active proposition").selectOption("proposition-2");
  await submit(page, "Record attribution and compare", "Record it for the second proposition", {
    "Evidence record": "e-report",
    "Attribution type": "reported_position",
    "Observed stance": "endorses",
    ...passage("Researcher B agreed the effect holds through 2026."),
    "Expressed on": "2024",
  });
  await accepted(page, 6);
  view = await investigation(page);
  const second = person(entryOf(view, "proposition-2").people, "researcher-b");
  expect(second.observations).toHaveLength(1);
  expect(second.assessment_status).toBe("unassessed");
  const main = person(entryOf(view, "effects-2027").people, "researcher-b");
  expect(main.stance).toBe("endorses_negation");
  expect(main.observations.some((item) => item.passage.includes("2026"))).toBe(false);

  const file = await downloaded(page, button(page, "Download editable annotations"));
  const context = await browser.newContext();
  const copy = await context.newPage();
  await copy.goto(page.url());
  await expect(status(copy)).toHaveText("Comparison ready.");
  await copy.getByText("Evidence and annotations as JSON").click();
  await field(copy, "Open an annotation file").setInputFiles(json(file.text));
  await accepted(copy, 6);
  expect(await investigation(copy)).toEqual(view);
  await context.close();
});

test("a context mismatch changes nothing until it is accepted", async ({ page }) => {
  await open(page);
  const { people: before } = await report(page);
  const idOf = (who: string, stance: string) =>
    person(before, who).observations.find((item) => item.stance === stance)!;
  const blogger = idOf("blogger-a", "endorses");
  const researcher = idOf("researcher-b", "endorses_negation");
  await submit(page, "Suggest context distinction", "They may mean different things", {
    "Context dimension": "term_meaning",
    "Supporting passages": [blogger.id, researcher.id],
    Reasoning: "One counts any measurable effect, the other a clinically meaningful one.",
    "First scoped wording": "A measurable effect lasts through 2027",
    "First scope": "Adults who received intervention X in 2026; any measurable effect",
    "Observations for the first scope": [blogger.id],
    "Second scoped wording": "A clinically meaningful effect lasts through 2027",
    "Second scope": "Adults who received intervention X in 2026; clinically meaningful effect",
    "Observations for the second scope": [researcher.id],
  });
  await accepted(page, 2);
  let view = await investigation(page);
  let main = entryOf(view, "effects-2027");
  expect(main.context_review).toEqual(["context-1"]);
  expect(main.people).toEqual(before);
  expect(view.propositions).toHaveLength(1);

  await page.getByRole("tab", { name: "Record" }).click();
  await comparison(page).getByRole("button", { name: "context-1", exact: true }).click();
  await field(page, "Distinction note").fill("Different meanings of a lasting effect");
  await field(page, "Revision reason").fill("Accept the distinction");
  await button(page, "Accept context-1").click();
  await accepted(page, 3);
  view = await investigation(page);
  main = entryOf(view, "effects-2027");
  const ids = (people: PersonReport[]) =>
    people.flatMap(({ observations }) => observations.map(({ id }) => id));
  const [distinction] = view.context_distinctions;
  expect(distinction!.review_status).toBe("accepted");
  expect(Object.values(distinction!.moved_observations).toSorted()).toEqual(
    [blogger.id, researcher.id].toSorted(),
  );
  expect(main.context_review).toEqual([]);
  expect(ids(main.people)).not.toContain(blogger.id);
  expect(ids(main.people)).not.toContain(researcher.id);
  expect(ids(main.history.at(-1)!.people)).toContain(blogger.id);
  const scoped = entryOf(view, "context-1-scope-1");
  expect(scoped.scoped_from).toBe("context-1");
  expect(person(scoped.people, "blogger-a").observations[0]!.passage).toBe(blogger.passage);

  await field(page, "Active proposition").selectOption("context-1-scope-1");
  await expect(
    comparison(page).getByText("by accepted context distinction context-1", { exact: false }),
  ).toBeVisible();
});

test("text typed into the editors is refused when Rust refuses it", async ({ page }) => {
  await open(page);
  await page.getByText("Evidence and annotations as JSON").click();
  const annotations = field(page, "Person-attribution annotations");
  const edited = JSON.parse(await annotations.inputValue());
  edited.assessments[0].confidencePerson.semantics = "soft_truth";
  for (const text of [JSON.stringify(edited), "not JSON"]) {
    await annotations.fill(text);
    await button(page, "Compare positions").click();
    await expect(status(page)).toHaveAttribute("data-error", "true");
    await expect(annotations).toHaveValue(text);
    await expect(page.locator("#comparison-json")).toBeEmpty();
  }
});

test("a save the browser aborts is reported instead of looking saved", async ({ page }) => {
  await open(page);
  await savedInBrowser(page, "Two-person example");
  // A really aborted write. A full disk ends one the same way.
  await page.evaluate(() => {
    const put = IDBObjectStore.prototype.put;
    IDBObjectStore.prototype.put = function (
      this: IDBObjectStore,
      ...item: Parameters<typeof put>
    ) {
      const request = put.apply(this, item);
      this.transaction.abort();
      return request;
    };
  });
  await button(page, "Compare positions").click();
  await expect(status(page)).toHaveText(
    "Saved state may be stale: The browser stopped saving without giving a reason.",
  );
  await expect(status(page)).toHaveAttribute("data-error", "true");
});

test("investigations stay separate, survive a restart and can be deleted", async ({
  page,
  context,
}) => {
  await open(page);
  const saved = field(page, "Saved investigation");
  const example = await saved.inputValue();
  await submit(page, "Add proposition", "Only here", {
    "New proposition text": "A-only proposition",
    "New proposition scope": "Investigation A",
  });
  await accepted(page, 2);
  await savedInBrowser(page, "A-only proposition");

  await page.getByText("Manage investigations").click();
  await field(page, "New investigation name").fill("Research B");
  await button(page, "Start new investigation").click();
  await expect(saved).toHaveValue(/^research-b-/);
  await expect(status(page)).toContainText("Add a producer evidence batch");
  await expect(field(page, "Person-attribution annotations")).toHaveValue("");
  await expect(field(page, "Imported evidence batches")).toHaveValue("[]");
  await savedInBrowser(page, "Research B");
  await page.close();

  // The investigation changed last opens again.
  const next = await context.newPage();
  await next.goto("people/");
  const reopened = field(next, "Saved investigation");
  await expect(reopened).toHaveValue(/^research-b-/);
  await reopened.selectOption(example);
  await expect(status(next)).toHaveText("Comparison ready.");
  expect((await investigation(next)).propositions).toHaveLength(2);

  await next.getByText("Manage investigations").click();
  const asked: string[] = [];
  next.once("dialog", (dialog) => {
    asked.push(dialog.message());
    void dialog.dismiss();
  });
  await button(next, "Delete investigation").click();
  await expect(reopened).toHaveValue(example);
  next.once("dialog", (dialog) => void dialog.accept());
  await button(next, "Delete investigation").click();
  await expect(reopened).toHaveValue(/^research-b-/);
  expect(asked[0]).toContain("Export it first to keep a copy.");
  await expect(reopened.locator("option")).toHaveCount(1);
});

test("a project moves to another device, works offline and cannot be tampered with", async ({
  page,
  browser,
}) => {
  test.slow();
  await open(page);
  await page.getByText("Manage investigations").click();
  await submit(page, "Add proposition", "A second proposition", {
    "New proposition text": "A-only proposition",
    "New proposition scope": "Investigation A",
  });
  await accepted(page, 2);
  const id = await field(page, "Saved investigation").inputValue();
  const exported = await downloaded(page, button(page, "Export project"));
  expect(exported.name).toBe(`${id}.belief-project.json`);
  const project = JSON.parse(exported.text) as Project;
  expect(project.investigation.id).toBe(id);
  expect(project.evidenceBatches).toHaveLength(1);

  const device = await browser.newContext();
  const check = watch(device);
  const away = await device.newPage();
  await away.goto(page.url(), { waitUntil: "networkidle" });
  await expect(status(away)).toHaveText("Comparison ready.");
  await device.setOffline(true);
  await away.getByText("Manage investigations").click();
  await away.getByText("Evidence and annotations as JSON").click();
  await field(away, "Import project").setInputFiles(json(exported.text));
  await expect(field(away, "Saved investigation")).toHaveValue(id);
  expect(await investigation(away)).toEqual(await investigation(page));

  const batch = JSON.parse(
    readFileSync("../examples/person-attributions/evidence.json", "utf8"),
  ) as { evidence: { source: object }[] };
  const interview = batch.evidence[2]!;
  const tick = (pts: number) => ({ pts, timebase: { num: 1, den: 1000 } });
  await field(away, "Add a producer evidence batch").setInputFiles(
    json({
      ...batch,
      schemaVersion: 2,
      revision: "sha256:follow-up-interview-v1",
      evidence: [
        {
          ...interview,
          id: "e-follow-up",
          source: { ...interview.source, recordId: "paragraph-9" },
          mediaSpan: { start: tick(1500), end: tick(4200) },
          sceneIds: ["scene:3"],
        },
      ],
    }),
  );
  await expect(field(away, "Evidence record").locator("option")).toHaveCount(
    batch.evidence.length + 1,
  );
  await submit(away, "Record attribution and compare", "Continue offline", {
    "Evidence record": "e-follow-up",
    "Attribution type": "explicit_endorsement",
    "Observed stance": "endorses_negation",
    ...passage("I still doubt the 2027 claim."),
    "Expressed on": "2026-09",
  });
  await accepted(away, 3);
  const continued = await investigation(away);
  const researcher = person(entryOf(continued, "effects-2027").people, "researcher-b");
  expect(researcher.observations.map(({ evidence }) => evidence.id)).toContain("e-follow-up");
  expect(researcher.last_documented!.expressed_at).toEqual(["2026-09"]);
  const card = comparison(away).locator('[data-person="researcher-b"]').first();
  await card.getByText("Source and provenance").last().click();
  await expect(card.getByText("1.5 s to 4.2 s", { exact: true })).toBeVisible();
  await expect(card.getByText("scene:3", { exact: true })).toBeVisible();
  const second = await downloaded(away, button(away, "Export project"));
  await device.setOffline(false);
  await check();
  await device.close();

  // Back on the first device the same investigation exists, so the visitor decides.
  page.once("dialog", (dialog) => void dialog.dismiss());
  await field(page, "Import project").setInputFiles(json(second.text));
  await accepted(page, 3);
  await expect(field(page, "Saved investigation").locator("option:checked")).toContainText(
    "(imported copy)",
  );
  expect(await investigation(page)).toEqual(continued);

  const tampered = JSON.parse(second.text);
  tampered.annotations.revisions[0].document.observations[0].passage = "Rewritten history";
  await field(page, "Import project").setInputFiles(json(tampered));
  await expect(status(page)).toHaveAttribute("data-error", "true");
  expect(await investigation(page)).toEqual(continued);
});
