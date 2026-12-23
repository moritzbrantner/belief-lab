import { defineConfig, devices } from "@playwright/test";

const port = process.env.PORT ?? "4187";
const url = `http://localhost:${port}/belief-lab/`;

export default defineConfig({
  testDir: "test",
  testMatch: "browser/*.spec.ts",
  forbidOnly: Boolean(process.env.CI),
  use: { baseURL: url, actionTimeout: 10_000 },
  projects: [
    { name: "desktop", use: { ...devices["Desktop Chrome"] } },
    { name: "phone", use: { ...devices["Pixel 7"] } },
    // Starts target/debug/belief itself and serves the same built site.
    { name: "native", testMatch: "native/*.spec.ts", use: { ...devices["Desktop Chrome"] } },
  ],
  webServer: {
    command: "bun run preview",
    env: { PORT: port },
    url,
    reuseExistingServer: false,
  },
});
