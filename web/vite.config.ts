import { readFileSync } from 'node:fs'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import tailwindcss from '@tailwindcss/vite'
import { defineConfig } from 'vitest/config'

// The server sends the same rules. Tested here so that nothing on the page ever needs an exception.
const contentSecurityPolicy = readFileSync(new URL('./content-security-policy.txt', import.meta.url), 'utf8').trim()

export default defineConfig({
  plugins: [svelte(), tailwindcss()],
  build: { target: 'baseline-widely-available', reportCompressedSize: false },
  preview: { headers: { 'Content-Security-Policy': contentSecurityPolicy } },
  test: { include: ['src/**/*.test.ts'], environment: 'node' },
})
