import { defineConfig } from '@playwright/test'

/**
 * The recorder of traces reads every element to picture the page, which draws all that a long
 * conversation leaves undrawn: seconds, in which what is measured or what only stays a moment is gone.
 */
export const withoutPictures = { mode: 'retain-on-failure', snapshots: false } as const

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
    // Each test starts a server of its own, which alone may take 14 s on a busy machine of Windows.
    // Four at once, each with its browser, held that machine for longer than a test waits.
    // Even with two, what the page asks of its own machine may take seconds there, so it is waited for longer.
    {
      name: 'real', testMatch: 'real/**/*.spec.ts',
      ...(process.platform === 'win32' ? { workers: 2, timeout: 120_000, expect: { timeout: 20_000 } } : { workers: 4, timeout: 60_000 }),
    },
    // On a machine of its own, one at a time, so that nothing competes with what is measured.
    // The same program took 30 ms on one machine of GitHub and 48 ms on another: what goes over is measured again.
    { name: 'speed', testMatch: 'speed.spec.ts', fullyParallel: false, workers: 1, retries: 1, use: { trace: withoutPictures } },
  ],
  webServer: [
    { command: 'npx vite preview --host 127.0.0.1 --port 4173 --strictPort', url: 'http://127.0.0.1:4173' },
    // The panel of the extension, as `npm run extension` leaves it.
    { command: 'npx vite preview -c vite.extension.config.ts --host 127.0.0.1 --port 4175 --strictPort', url: 'http://127.0.0.1:4175/panel.html' },
  ],
})
