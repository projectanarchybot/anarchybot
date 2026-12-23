import { defineConfig } from '@playwright/test'

export default defineConfig({
  testDir: 'tests',
  fullyParallel: true,
  forbidOnly: true,
  workers: 4,
  timeout: 20_000,
  reporter: [['list']],
  use: {
    baseURL: 'http://127.0.0.1:4173',
    channel: 'chrome',
    locale: 'pt-BR',
    timezoneId: 'America/Sao_Paulo',
    viewport: { width: 1440, height: 900 },
    trace: 'retain-on-failure',
    // A microphone that beeps, given without asking, for the tests of the voice.
    launchOptions: { args: ['--use-fake-device-for-media-stream', '--use-fake-ui-for-media-stream'] },
  },
  projects: [
    { name: 'screen', testIgnore: ['speed.spec.ts', 'real/**'] },
    // The real server, with the fake tools. It needs the programs built by cargo.
    { name: 'real', testMatch: 'real/**/*.spec.ts' },
    // On a machine of its own, one at a time, so that nothing competes with what is measured.
    { name: 'speed', testMatch: 'speed.spec.ts', fullyParallel: false, workers: 1 },
  ],
  webServer: { command: 'npx vite preview --host 127.0.0.1 --port 4173 --strictPort', url: 'http://127.0.0.1:4173' },
})
