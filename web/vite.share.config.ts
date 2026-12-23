import { svelte } from '@sveltejs/vite-plugin-svelte'
import tailwindcss from '@tailwindcss/vite'
import { defineConfig } from 'vite'
import { compressed } from './vite.config'

/**
 * The screen of a public link, built after the program and apart from it: nothing it shares with
 * the program may change what the program loads first.
 */
export default defineConfig({
  plugins: [svelte(), tailwindcss(), compressed],
  // What is in `public` is already there, put by the build of the program.
  publicDir: false,
  build: {
    target: 'baseline-widely-available',
    reportCompressedSize: false,
    emptyOutDir: false,
    assetsDir: 'assets/share',
    rolldownOptions: { input: 'share.html' },
  },
})
