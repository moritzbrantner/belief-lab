import { readFileSync, readdirSync } from "node:fs";

import type { Page } from "@playwright/test";

import { downloaded, expect, json, test } from "./lab";

const fixtures = "../fixtures/explain";
const report = async (page: Page) =>
  JSON.parse((await page.locator("#report").textContent()) || "null") as {
    inferences: { belief: { value: number } }[];
  } | null;
const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });

const developers = (page: Page) => page.getByText("For developers: edit the input files");

test("the first example ends in a belief that can be traced and downloaded", async ({ page }) => {
  await page.goto("./");
  const status = page.getByRole("status");
  await expect(status).toHaveText("Analysis complete.");
  await expect(page.getByRole("region", { name: "Beliefs" })).toContainText("0.95");
  const shown = await report(page);
  expect(shown!.inferences[0]!.belief.value).toBe(0.95);
  await page.getByText("Stored provenance").click();
  await expect(page.getByRole("region", { name: "Beliefs" })).toContainText(
    "sha256:demo-source-v1",
  );

  await developers(page).click();
  const file = await downloaded(page, button(page, "Download report"));
  expect(file.name).toBe("belief-report.json");
  expect(JSON.parse(file.text)).toEqual(shown);
  const evidence = await downloaded(page, page.getByRole("link", { name: "Download evidence" }));
  expect(evidence.text).toBe(readFileSync(`${fixtures}/offline-demo/evidence.json`, "utf8"));
});

test("every committed example shows the result the command line is tested with", async ({
  page,
}) => {
  for (const example of readdirSync(fixtures)) {
    const { runs } = JSON.parse(readFileSync(`${fixtures}/${example}/case.json`, "utf8")) as {
      runs: { name: string }[];
    };
    for (const { name } of runs) {
      await page.goto(`./?example=${example}&run=${name}`);
      const text = readFileSync(`${fixtures}/${example}/expected/${name}.json`, "utf8");
      const expected = JSON.parse(text);
      // The page always names the profile, and one run of the command leaves it to the default.
      if (expected.policy) {
        expected.policy.settings.BELIEF_POLICY_PROFILE = expected.policy.profile;
      }
      await expect(async () => expect(await report(page)).toEqual(expected)).toPass();
    }
  }
});

test("a broken setting or file is refused and can be corrected", async ({ page }) => {
  await page.goto("./");
  const status = page.getByRole("status");
  const settings = field(page, "Additional BELIEF_* settings (JSON object)");
  const analyze = button(page, "Analyze evidence");
  await expect(status).toHaveText("Analysis complete.");
  await developers(page).click();

  await settings.fill('{"BELIEF_UNKNOWN":"true"}');
  await analyze.click();
  await expect(status).toHaveText("Input rejected");
  await settings.fill('{"BELIEF_POLICY_PROFILE":"observe_only"}');
  await analyze.click();
  await expect(status).toHaveText("Choose the profile using the policy selector.");
  await settings.fill("[]");
  await analyze.click();
  await expect(status).toHaveText("Policy settings must be a JSON object.");

  await settings.fill("{}");
  await field(page, "Evidence JSON").fill("{");
  await expect(page.locator("#report")).toBeEmpty();
  await analyze.click();
  await expect(status).toHaveText("Input rejected");
  await field(page, "Open an evidence file").setInputFiles(
    `${fixtures}/correlated-evidence/evidence.json`,
  );
  await field(page, "Open a judgment file").setInputFiles(
    `${fixtures}/correlated-evidence/judgments.json`,
  );
  await expect(field(page, "Evidence JSON")).toHaveValue(/^\{\s/);
  await expect(field(page, "Judgment script JSON (optional)")).toHaveValue(
    readFileSync(`${fixtures}/correlated-evidence/judgments.json`, "utf8"),
  );
  await expect(status).toHaveText("The input has changed. Analyze it to see the result.");
  await analyze.click();
  await expect(status).toHaveText("Analysis complete.");
  await expect(page.getByRole("region", { name: "Beliefs" })).toContainText(
    "Not counted: a stronger judgment",
  );

  await page.getByRole("radio", { name: "Observe only" }).click();
  await expect(page.getByRole("region", { name: "Beliefs" })).toContainText("Not tried");
  await button(page, "Reset to the example").click();
  await expect(page.getByRole("region", { name: "Beliefs" })).toContainText("0.95");
});

test("switching evidence or the policy changes the result at once", async ({ page }) => {
  await page.goto("./?example=multimodal-gates");
  const beliefs = page.getByRole("region", { name: "Beliefs" });
  const evidence = page.getByRole("region", { name: "Evidence" });
  await expect(evidence).toContainText("The policy rejected 2 of 4 records.");
  await expect(beliefs).not.toContainText("Belief derived");

  // Nothing about the rejected faces and voices is left, so the rest can be judged.
  await button(page, "Continue without the rejected evidence").click();
  await expect(evidence.getByRole("switch", { name: "Use Face reference" })).not.toBeChecked();
  await expect(beliefs).toContainText("Not asked");
  await expect(beliefs).toContainText("This would combine 2 separate sources");

  await page.getByRole("radio", { name: "Text, face and voice research" }).click();
  await page.getByRole("switch", { name: "Combine sources" }).click();
  await expect(beliefs).toContainText("Belief derived");
  await beliefs.getByRole("button", { name: "Transcript 2" }).click();
  await expect(evidence.getByRole("article").filter({ hasText: "Transcript 2" })).toBeFocused();
  await evidence.getByRole("switch", { name: "Use Transcript 2" }).click();
  await expect(beliefs).toContainText("Every judgment about this");
});

test("sensitive conclusions stay refused under every policy and switch", async ({ page }) => {
  await page.goto("./?example=sensitive-and-identity");
  const beliefs = page.getByRole("region", { name: "Beliefs" });
  const refused = async () => {
    await expect(beliefs.getByText("Refused", { exact: true })).toHaveCount(2);
    await expect(beliefs.getByText("no setting can switch it on")).toHaveCount(2);
  };
  await refused();
  for (const policy of ["Text research", "Text, face and voice research"]) {
    await page.getByRole("radio", { name: policy, exact: true }).click();
    await refused();
  }
  for (const gate of ["Accept face", "Combine sources", "Link people"]) {
    await page.getByRole("switch", { name: gate }).click();
    await refused();
  }
});

test("a rejected file leads to the line that is wrong", async ({ page }) => {
  await page.goto("./?example=rejected-input&run=judgments_missing_evidence");
  await page
    .getByRole("button", { name: /^Show line/ })
    .first()
    .click();
  const judgments = field(page, "Judgment script JSON (optional)");
  await expect(judgments).toBeFocused();
  const selected = await judgments.evaluate((element: HTMLTextAreaElement) =>
    element.value.slice(element.selectionStart, element.selectionEnd),
  );
  expect(selected).toContain('"evidence:missing:1"');
});

test("a pipeline that did not load can be tried again", async ({ page }) => {
  let failed = false;
  await page.route("**/*.wasm", (route) => {
    if (failed) return route.continue();
    failed = true;
    return route.fulfill({ status: 200, contentType: "application/wasm", body: "broken" });
  });
  await page.goto("./");
  await expect(page.getByRole("status")).toContainText("The lab could not load.");
  await button(page, "Try again").click();
  await expect(page.getByRole("status")).toHaveText("Analysis complete.");
});

test("two files opened at once are both used", async ({ page }) => {
  // Reading takes long enough that the second file is chosen before the first one arrives.
  await page.addInitScript(() => {
    const read = File.prototype.text;
    File.prototype.text = async function () {
      await new Promise((resolve) => setTimeout(resolve, 500));
      return read.call(this);
    };
  });
  await page.goto("./");
  await expect(page.getByRole("status")).toHaveText("Analysis complete.");
  const folder = `${fixtures}/correlated-evidence`;
  await field(page, "Open an evidence file").setInputFiles(`${folder}/evidence.json`);
  await field(page, "Open a judgment file").setInputFiles(`${folder}/judgments.json`);
  for (const [name, file] of [
    ["Evidence JSON", "evidence.json"],
    ["Judgment script JSON (optional)", "judgments.json"],
  ] as const) {
    await expect(field(page, name)).toHaveValue(readFileSync(`${folder}/${file}`, "utf8"));
  }
});

test("a result saved by the command line can be opened", async ({ page }) => {
  await page.goto("./");
  await expect(page.getByRole("status")).toHaveText("Analysis complete.");
  const input = field(page, "Model result JSON");
  await input.setInputFiles(json({ schema: "something_else" }));
  await expect(page.locator("#model-result")).toHaveText("Expected belief_semantic_result@1.");
  await input.setInputFiles(json({ schema: "belief_semantic_result", schemaVersion: 1 }));
  await expect(page.locator("#model-result")).toContainText('"schemaVersion": 1');
});

test("the language stays when moving between the translated pages", async ({ page }) => {
  await page.goto("./");
  await field(page, "Language").selectOption("es");
  await expect(button(page, "Volver al ejemplo")).toBeVisible();
  await page.getByRole("link", { name: "Abrir la página de modelos locales" }).click();
  await expect(button(page, "Ejecutar análisis")).toBeDisabled();
  await expect(page.locator("html")).toHaveAttribute("lang", "es");
  await page.reload();
  await expect(field(page, "Idioma")).toHaveValue("es");
});

test("without a session the local page prepares a request but cannot run it", async ({ page }) => {
  await page.goto("local/");
  const status = page.getByRole("status");
  await expect(status).toContainText("Open the full session URL");
  await expect(button(page, "Run analysis")).toBeDisabled();
  await field(page, "Model").selectOption("desktop");
  await page.getByText("For developers: edit the request").click();
  await expect(field(page, "Decision request JSON")).toHaveValue(/"tier": "desktop"/);
  await field(page, "Decision request JSON").fill("{}");
  await expect(status).toContainText("belief_semantic_request@1");
});

test("the old address of the people page still opens it", async ({ page }) => {
  await page.goto("people.html?from=bookmark#place");
  await expect(page).toHaveURL(/\/belief-lab\/people\/\?from=bookmark#place$/);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Who believes what?");
});

test("the page links to the other labs", async ({ page }) => {
  await page.goto("./");
  await page.getByRole("button", { name: "Labs" }).click();
  await expect(
    page.getByRole("dialog", { name: "Labs" }).getByRole("link", { name: /Cloth Lab/ }),
  ).toHaveAttribute("href", "https://moritzbrantner.github.io/cloth-lab/");
});

const early = [
  ["./", "combobox", "Example", "A preference from a video", "?example=semantic-research"],
  ["benchmarks/", "button", "Qwen3.5-4B", "", "?model=qwen3.5-4b"],
] as const;
for (const [address, role, name, option, query] of early) {
  test(`a choice made before the scripts arrive is kept: ${name}`, async ({ page }) => {
    // As on a slow connection, the page is only its HTML until its scripts are let through.
    let deliver = () => {};
    const late = new Promise<void>((resolve) => (deliver = resolve));
    await page.route(/\.js$/, async (route) => {
      await late;
      await route.continue();
    });
    await page.goto(address, { waitUntil: "commit" });
    const control = page.getByRole("main").getByRole(role, { name, exact: true });
    // The visitor chooses at once. The control may make them wait for the scripts, but not forget.
    const chosen = option ? control.selectOption(option) : control.click();
    await Promise.race([chosen, expect(control).toBeDisabled()]);
    deliver();
    await chosen;
    await expect(page).toHaveURL((url) => url.search === query);
    await (option
      ? expect(control).toHaveValue(query.split("=")[1]!)
      : expect(control).toHaveAttribute("aria-pressed", "true"));
  });
}

test("charts are drawn and agree with their tables", async ({ page }) => {
  await page.goto("benchmarks/");
  await expect(page.locator("main polyline")).toHaveCount(7);
  for (const line of await page.locator("main polyline").all()) {
    await expect(line).not.toHaveCSS("stroke", "none");
  }
  const attribution = page.getByRole("region", { name: "Attribution" });
  const last = attribution.getByRole("row").last().getByRole("cell");
  await attribution.getByRole("slider").press("End");
  const legend = attribution.locator("figcaption");
  const [threshold, found, partial, , wrong] = await last.allInnerTexts();
  await expect(legend).toContainText(`Threshold ${threshold}`);
  for (const [name, value] of [
    ["Found", found],
    ["Found in part", partial],
    ["False", wrong],
  ]) {
    await expect(legend).toContainText(`${name} ${value}`);
  }

  const history = page.getByRole("region", { name: "History" });
  const bytes = history.locator("figure").first();
  await bytes.getByRole("slider").press("End");
  const largest = history.getByRole("row").filter({ has: page.getByText("80", { exact: true }) });
  await expect(largest).toHaveCount(2);
  for (const row of await largest.all()) {
    const cells = await row.getByRole("cell").allInnerTexts();
    await expect(bytes.locator("figcaption")).toContainText(cells[3]!);
  }
});
