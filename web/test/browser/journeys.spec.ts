import type { Page } from "@playwright/test";
import { transition } from "xstate";

import { type Event, type State, addressOf, addresses, machine, observed } from "../journeys/model";
import { name, planJourneys, start } from "../journeys/plan";
import { expect, savedInBrowser, test } from "./lab";

const { journeys } = planJourneys();
const labels = {
  en: {
    example: "Example",
    preset: "Variant of the example",
    language: "Language",
    policy: "Observe only",
    reset: "Reset to the example",
  },
  de: {
    example: "Beispiel",
    preset: "Variante des Beispiels",
    language: "Sprache",
    policy: "Nur beobachten",
    reset: "Auf das Beispiel zurücksetzen",
  },
};

async function act(page: Page, event: Event, state: State) {
  const text = labels[state.context.language];
  const main = page.getByRole("main");
  switch (event.type) {
    case "OPEN": {
      const menu = page.getByRole("button", { name: "Menu" });
      if (await menu.isVisible()) await menu.click();
      return page.getByRole("link", { name: event.link, exact: true }).first().click();
    }
    case "EXAMPLE":
      return main
        .getByRole("combobox", { name: text.example, exact: true })
        .selectOption(event.value);
    case "PRESET":
      return main.getByRole("combobox", { name: text.preset }).selectOption(event.value);
    case "MODEL":
      return main.getByRole("button", { name: event.button, exact: true }).click();
    case "POLICY":
      return main.getByRole("radio", { name: text.policy }).click();
    case "RESET":
      return main.getByRole("button", { name: text.reset }).click();
    case "LANGUAGE":
      return main.getByRole("combobox", { name: text.language }).selectOption(event.value);
    case "BACK":
      return page.goBack();
    case "FORWARD":
      return page.goForward();
    case "RELOAD":
      return page.reload();
    case "ADD PROPOSITION":
      await page.getByRole("tab", { name: "Relate propositions" }).click();
      await page.getByLabel("Revision reason").fill("Add a second proposition");
      await page.getByLabel("New proposition text").fill("Effects last through 2026");
      await page.getByLabel("New proposition scope").fill("The same adults");
      await page.getByRole("button", { name: "Add proposition" }).click();
      return savedInBrowser(page, "Effects last through 2026");
  }
}

async function expectState(page: Page, state: State) {
  const { language, propositions } = state.context;
  const address = addressOf(state);
  const shown = state.context.observing ? observed : addresses[address]!;
  await expect(page).toHaveURL((url) => url.pathname + url.search === `/belief-lab${address}`);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(shown.heading[language]);
  if (shown.pressed) {
    await expect(page.getByRole("main").locator('[aria-pressed="true"]')).toHaveText(shown.pressed);
  }
  for (const [region, text] of shown.texts ?? []) {
    await expect(page.getByRole("region", { name: region[language], exact: true })).toContainText(
      typeof text === "string" ? text : text[language],
    );
  }
  if (address === "/people/") {
    await expect(page.getByLabel("Active proposition").locator("option")).toHaveCount(propositions);
  }
}

test.describe.configure({ mode: "parallel" });

for (const [index, journey] of journeys.entries()) {
  test(`journey ${index + 1} of ${journeys.length}`, async ({ page }) => {
    await page.goto("./");
    let state: State = start;
    await expectState(page, state);
    for (const event of journey) {
      await test.step(name(event), async () => {
        await act(page, event, state);
        state = transition(machine, state, event)[0];
        await expectState(page, state);
      });
    }
  });
}

test("a broken link shows the default instead of failing", async ({ page }) => {
  await page.goto("./?example=nope&run=nope");
  await expect(page.getByRole("region", { name: "Beliefs" })).toContainText("0.95");
  await page.goto("benchmarks/?model=nope");
  await expect(page.locator('main [aria-pressed="true"]')).toHaveText("Qwen3.5-9B");
});
