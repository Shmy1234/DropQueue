import { defineConfig } from "@playwright/test";
export default defineConfig({
  testMatch: "**/*.spec.ts",
  workers: 1,
  timeout: 160000,
  expect: { timeout: 15000 },
  use: {
    baseURL: "http://localhost:3278",
    channel: process.env.CI ? "chromium" : "chrome",
    reducedMotion: "reduce",
  },
  webServer: {
    command: "npm run start -- -p 3278",
    url: "http://localhost:3278",
    env: {
      BETTER_AUTH_URL: "http://localhost:3278",
      GUEST_DAILY_AI_LIMIT: "2",
      OPENAI_API_KEY: "",
      TURNSTILE_SECRET_KEY: "",
    },
    reuseExistingServer: false,
  },
});
