<script lang="ts">
  import type { ConversationView } from '../lib/conversation.svelte'
  import { t } from '../lib/texts'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'

  type Props = { conversation: ConversationView }
  let { conversation }: Props = $props()
</script>

{#if conversation.uploads.length > 0}
  <ul class="flex flex-col gap-1.5">
    {#each conversation.uploads as upload (upload.id)}
      <li class="flex min-h-9 items-center gap-2 rounded-full bg-field pr-1 pl-3.5 text-13">
        <Icon name="paperclip" size={16} class="text-muted" />
        <span class="min-w-0 flex-1 truncate" title={upload.name}>{upload.name}</span>
        {#if upload.refusal}
          <span class="text-red-ink" role="alert">{t.uploadRefused[upload.refusal]}</span>
          <IconButton icon="x" label={t.takeOut(upload.name)} size={28} iconSize={14} onclick={() => conversation.dropUpload(upload.id)} />
        {:else}
          <progress class="h-1.5 w-24 accent-blue" max={upload.bytes || 1} value={upload.sent} aria-label={upload.name}></progress>
          <span class="w-2"></span>
        {/if}
      </li>
    {/each}
  </ul>
{/if}
