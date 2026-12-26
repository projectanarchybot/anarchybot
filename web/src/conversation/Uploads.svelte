<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'

  type Props = { conversation: ConversationView }
  let { conversation }: Props = $props()

  const app = useApp()
</script>

{#if conversation.uploads.length > 0}
  <ul class="flex flex-col gap-1.5">
    {#each conversation.uploads as upload (upload.id)}
      <li class={['flex min-h-9 items-center gap-2 bg-field pr-1 pl-3.5 text-13', upload.refusal ? 'flex-wrap rounded-[22px]' : 'rounded-full']}>
        <Icon name="paperclip" size={16} class="text-muted" />
        <span class="min-w-0 flex-1 truncate" title={upload.name}>{upload.name}</span>
        {#if upload.refusal}
          <span class="order-last basis-full pb-2 pl-6 text-red-ink" role="alert">{upload.dropped ? t.shelf.dropped : t.refusal[upload.refusal]}</span>
          {#if upload.again}<Button look="quiet" class="h-11 px-3" onclick={upload.again}>{t.pill.retry}</Button>{/if}
          <IconButton icon="x" label={t.takeOut(upload.name)} size={28} iconSize={14} onclick={() => conversation.dropUpload(upload.id)} />
        {:else}
          <progress class="h-1.5 w-24 accent-blue" max={upload.bytes || 1} value={upload.sent} aria-label={upload.name}></progress>
          {#if upload.stoppable}
            <IconButton icon="x" label={t.shelf.stopSending(upload.name)} size={28} iconSize={14} onclick={() => app.cancelUpload(upload.id)} />
          {:else}
            <span class="w-2"></span>
          {/if}
        {/if}
      </li>
    {/each}
  </ul>
{/if}
