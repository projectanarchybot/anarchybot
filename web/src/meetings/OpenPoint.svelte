<!-- Something only the person can settle, with the ways a bot offered to answer it. `centered`
where it is what is being asked aloud. -->
<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import type { MeetingPoint } from '../lib/protocol'
  import Button from '../ui/Button.svelte'

  type Props = { conversation: ConversationView; point: MeetingPoint; centered?: boolean }
  let { conversation, point, centered = false }: Props = $props()

  const app = useApp()
</script>

<div class={['flex w-full flex-col gap-2', centered && 'items-center text-center']}>
  <span class={['[overflow-wrap:anywhere]', centered && 'text-[24px] leading-[34px] font-medium max-mid:text-20 max-mid:leading-7']}>{point.text}</span>
  {#if app.participates && point.options}
    <div class={['flex w-full flex-wrap gap-2.5', centered && 'justify-center']}>
      {#each point.options as option, at (at)}
        <Button look={at === 0 ? 'strong' : 'outline'} class="h-12 px-4.5 max-mid:flex-1" onclick={() => app.send(conversation, `${point.text} ${option}`)}>{option}</Button>
      {/each}
    </div>
  {/if}
</div>
