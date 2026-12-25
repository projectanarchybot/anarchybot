<script lang="ts">
  import { outside } from '../lib/outside.svelte'
  import { t } from '../lib/page-texts'
  import type { MailMessage } from '../lib/protocol'
  import Button from '../ui/Button.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import Attached from './Attached.svelte'

  /** The words of a message, its files, and on asking the message as it was made. */
  let { message }: { message: MailMessage } = $props()

  let view = $state<'plain' | 'original'>('plain')
  let asked = $state(false)

  const pictures = $derived(asked || outside.loads)
  const address = $derived(
    `/mail-original?${new URLSearchParams({ id: message.id, label: t.mailPage.noImage, ...(pictures ? { pictures: '1' } : {}) })}`,
  )
</script>

{#if message.original}
  <Segmented
    label={t.mailPage.view}
    options={[
      { value: 'plain', label: t.mailPage.plain },
      { value: 'original', label: t.mailPage.original },
    ]}
    bind:value={view}
    fill
  />
{/if}
{#if view === 'original'}
  <!-- From outside: no script, no form, no window, and nothing of ours inside it. -->
  <iframe class="h-[50vh] w-full flex-none rounded-[18px] border border-line bg-white" sandbox="" title={t.mailPage.originalTitle} src={address}></iframe>
  {#if !pictures}
    <div class="flex items-center gap-3">
      <p class="min-w-0 flex-1 text-13 text-muted">{t.mailPage.imagesTell}</p>
      <Button class="h-11 px-4" onclick={() => (asked = true)}>{t.mailPage.loadImages}</Button>
    </div>
  {/if}
{:else}
  <p class="text-15 leading-6 break-words whitespace-pre-wrap max-mid:text-16">{message.text}</p>
  {#if message.cut}<p class="text-13 text-muted">{t.mailPage.cut}</p>{/if}
{/if}
{#if message.files.length > 0}<Attached {message} />{/if}
