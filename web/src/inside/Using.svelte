<script lang="ts">
  import { touch } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { t } from '../lib/page-texts'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { sameUse, useName } from './uses'

  /** What goes with the message being written, each with the way to take it out. */
  let { conversation }: { conversation: ConversationView } = $props()
</script>

<ul class="flex flex-wrap gap-1.5">
  {#each conversation.using as use (use.kind + use.id)}
    <li class="flex min-h-9 min-w-0 items-center gap-1.5 rounded-full bg-field pr-1 pl-3 text-13 font-medium">
      <Icon name={use.kind === 'skill' ? 'sparkle' : 'plug'} size={15} />
      <span class="truncate">{useName(use)}</span>
      <IconButton
        icon="x"
        label={t.inside.drop(useName(use))}
        size={touch.current ? 36 : 28}
        iconSize={14}
        onclick={() => (conversation.using = conversation.using.filter((other) => !sameUse(other, use)))}
      />
    </li>
  {/each}
</ul>
