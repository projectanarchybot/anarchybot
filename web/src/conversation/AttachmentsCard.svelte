<script lang="ts">
  import { fileSize } from '../lib/format'
  import type { Attachment } from '../lib/protocol'
  import { t } from '../lib/texts'
  import Icon from '../ui/Icon.svelte'

  type Props = { attachments: Attachment[]; onadd: () => void }
  let { attachments, onadd }: Props = $props()
</script>

<section class="flex min-h-[70px] flex-col gap-3 rounded-[20px] border border-line bg-panel p-4.5">
  <header class="flex flex-none items-center">
    <h2 class="flex-1 text-15 font-semibold">{t.attachments}</h2>
    <button
      type="button"
      class="flex size-8 items-center justify-center rounded-full bg-field"
      aria-label={t.attach}
      title={t.attach}
      onclick={onadd}
    >
      <Icon name="plus" size={16} />
    </button>
  </header>
  {#if attachments.length > 0}
    <ul class="flex flex-col gap-3 overflow-y-auto">
      {#each attachments as attachment (attachment.id)}
        {@const picture = attachment.kind === 'image'}
        <li class="flex items-center gap-2.5">
          <span
            class={[
              'flex size-9 flex-none items-center justify-center rounded-xl',
              picture ? 'bg-blue-soft text-blue-ink' : 'bg-violet-soft text-violet-ink',
            ]}
          >
            <Icon name={picture ? 'image' : 'fileText'} size={17} />
          </span>
          <span class="min-w-0 flex-1 truncate" title={attachment.name}>{attachment.name}</span>
          <span class="text-13 text-muted tabular-nums">{fileSize(attachment.bytes)}</span>
        </li>
      {/each}
    </ul>
  {/if}
</section>
