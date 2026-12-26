import { type ChildProcess, spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtemp, readFile, readdir, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";

import type { Page } from "@playwright/test";

import { downloaded, expect, test } from "../browser/lab";

const root = path.resolve("..");
const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });

let data: string;
let workbench: ChildProcess;
/** Carries the session token, which ends with the process after each test. */
let session: string;

test.beforeEach(async () => {
  // Saved investigations go to a temporary directory, never to the user's own.
  data = await mkdtemp(path.join(tmpdir(), "belief-lab-native-"));
  workbench = spawn(path.join(root, "target/debug/belief"), ["workbench", "--data-dir", data], {
    cwd: root,
    stdio: ["ignore", "pipe", "ignore"],
  });
  const [line] = (await once(workbench.stdout!, "data")) as [Buffer];
  session = line.toString().split("\n")[0]!;
});

test.afterEach(async () => {
  workbench.kill("SIGTERM");
  await once(workbench, "exit");
  await rm(data, { recursive: true, force: true });
});

const result = async (page: Page) => JSON.parse((await page.locator("#json").textContent())!);

test("the local page runs a request, shows a refusal and accepts a file", async ({ page }) => {
  await page.goto(session);
  const status = page.getByRole("status");
  await expect(status).toContainText("Ready to analyze.");
  await field(page, "Model").selectOption("fixture");
  await button(page, "Run analysis").click();
  await expect(status).toHaveText("Analysis complete.");
  await expect(page.getByText("Scripted result. No model ran.", { exact: true })).toBeVisible();
  const answer = await result(page);
  expect(answer.belief.value).toBe(0.95);
  expect(answer.decision.provider).toBe("fixture");
  const file = await downloaded(page, button(page, "Download result"));
  expect(JSON.parse(file.text)).toEqual(answer);

  await page.getByText("For developers: edit the request").click();
  const request = JSON.parse(await field(page, "Decision request JSON").inputValue());
  request.policy.BELIEF_POLICY_PROFILE = "observe_only";
  await field(page, "Decision request JSON").fill(JSON.stringify(request));
  await button(page, "Run analysis").click();
  await expect(status).toContainText("Request failed");
  expect((await result(page)).error.code).toBe("policy_denied");

  await field(page, "Request file").setInputFiles(`${root}/examples/decisions/fixture.json`);
  await expect(status).toContainText("Ready to analyze.");
  await button(page, "Run analysis").click();
  await expect(status).toHaveText("Analysis complete.");
});

test("a real model answers the example", async ({ page }) => {
  test.skip(!process.env.BELIEF_REAL_MODEL, "Set BELIEF_REAL_MODEL to download and run a model.");
  test.setTimeout(600_000);
  await page.goto(session);
  await field(page, "Model").selectOption("phone");
  await button(page, "Run analysis").click();
  await expect(button(page, "Run analysis")).toBeDisabled();
  await expect(page.getByRole("status")).toHaveText("Analysis complete.", { timeout: 590_000 });
  expect(await result(page)).toMatchObject({
    decision: { provider: "semif", model: "Qwen/Qwen3-0.6B", selectedOption: "supports" },
    belief: { semantics: "soft_truth" },
  });
});

test("investigations are saved as files, and only with the session", async ({ page, context }) => {
  await page.goto(session);
  await expect(page.getByRole("status")).toContainText("Ready to analyze.");
  await page.getByRole("link", { name: "People", exact: true }).first().click();
  const status = page.getByRole("status");
  await expect(status).toHaveText("Comparison ready.");
  await page.getByText("Manage investigations").click();
  await expect(page.getByText("Saved on this computer by the local workbench.")).toBeVisible();
  const [saved] = await readdir(data);
  const stored = JSON.parse(await readFile(path.join(data, saved!), "utf8"));
  expect(stored.investigation.name).toBe("Two-person example");
  await field(page, "New investigation name").fill("Native research");
  await button(page, "Start new investigation").click();
  await expect(field(page, "Saved investigation")).toHaveValue(/^native-research-/);
  await expect.poll(() => readdir(data)).toHaveLength(2);
  await page.reload();
  await expect(field(page, "Saved investigation")).toHaveValue(/^native-research-/);
  await expect(field(page, "Saved investigation").locator("option")).toHaveCount(2);

  const stranger = await context.newPage();
  const base = session.split("/local/")[0];
  await stranger.goto(`${base}/local/`);
  await expect(stranger.getByRole("status")).toContainText("Open the full session URL");
  await expect(button(stranger, "Run analysis")).toBeDisabled();
  await stranger.goto(`${base}/people/`);
  await expect(stranger.getByRole("status")).toHaveText("Comparison ready.");
  await stranger.getByText("Manage investigations").click();
  await expect(stranger.getByText("Saved in this browser", { exact: false })).toBeVisible();
  expect(await readdir(data)).toHaveLength(2);
});
