import { readFile } from "node:fs/promises";

import {
  type BrowserContext,
  type Locator,
  type Page,
  expect,
  test as base,
} from "@playwright/test";

/** Collects every error a page reports, and checks at the end that nothing sticks out sideways. */
export function watch(context: BrowserContext) {
  const problems: string[] = [];
  context.on("weberror", (error) => problems.push(error.error().message));
  context.on("console", (message) => {
    // The workbench answers 422 when it refuses a request, and Chromium logs that.
    const refused = message.text().includes("status of 422");
    if (message.type() === "error" && !refused) problems.push(message.text());
  });
  return async () => {
    expect(problems).toEqual([]);
    for (const page of context.pages()) {
      const overflow = await page.evaluate(
        () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
      );
      expect(overflow, page.url().split("#")[0]).toBeLessThanOrEqual(0);
    }
  };
}

export const test = base.extend<{ watched: void }>({
  watched: [
    async ({ context }, use) => {
      const check = watch(context);
      await use();
      await check();
    },
    { auto: true },
  ],
});

export { expect };

export const json = (value: unknown, name = "file.json") => ({
  name,
  mimeType: "application/json",
  buffer: Buffer.from(typeof value === "string" ? value : JSON.stringify(value)),
});

export async function downloaded(page: Page, trigger: Locator) {
  const [download] = await Promise.all([page.waitForEvent("download"), trigger.click()]);
  return {
    name: download.suggestedFilename(),
    text: await readFile(await download.path(), "utf8"),
  };
}

/** Waits until this browser has stored an investigation that contains the text. */
export async function savedInBrowser(page: Page, text: string) {
  const stored = () =>
    page.evaluate(
      () =>
        new Promise<string>((resolve, reject) => {
          const request = indexedDB.open("belief-lab", 1);
          request.addEventListener("error", () => reject(request.error));
          request.addEventListener("success", () => {
            const all = request.result
              .transaction("investigations")
              .objectStore("investigations")
              .getAll();
            all.addEventListener("error", () => reject(all.error));
            all.addEventListener("success", () => {
              request.result.close();
              resolve(JSON.stringify(all.result));
            });
          });
        }),
    );
  await expect.poll(stored).toContain(text);
}
