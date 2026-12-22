<script lang="ts">
  import type { Snippet } from 'svelte'
  import { parsePage } from '../lib/markdown'
  import { t } from '../lib/page-texts'
  import Markdown from './Markdown.svelte'
  import Segmented from './Segmented.svelte'

  type Props = {
    value: string
    label: string
    placeholder: string
    /** How it starts. */
    preview?: boolean
    /** What a `[[title]]` becomes in the preview. */
    wiki?: Snippet<[string]>
  }
  let { value = $bindable(), label, placeholder, preview = false, wiki }: Props = $props()

  // svelte-ignore state_referenced_locally
  let mode = $state<'write' | 'preview'>(preview ? 'preview' : 'write')
</script>

<Segmented
  label={t.markdownField.mode}
  options={[
    { value: 'write', label: t.markdownField.write },
    { value: 'preview', label: t.markdownField.preview },
  ]}
  bind:value={mode}
/>
{#if mode === 'write'}
  <textarea class="control min-h-72 flex-1 resize-none py-3 max-mid:text-16" aria-label={label} {placeholder} bind:value></textarea>
{:else}
  <div class="min-h-72 flex-1"><Markdown blocks={parsePage(value)} {wiki} /></div>
{/if}
