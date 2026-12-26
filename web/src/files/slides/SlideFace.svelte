<script lang="ts">
  import { t } from '../../lib/page-texts'
  import type { Slide } from '../../lib/protocol'
  import { addressOf } from '../describe'

  /** `conversationId` is the one of the file, where its pictures may be. */
  type Props = { slide: Slide; conversationId?: string; class?: string }
  let { slide, conversationId, class: extra = '' }: Props = $props()

  const picture = $derived(slide.picture?.id ? `${addressOf({ id: slide.picture.id, conversationId: slide.picture.inConversation ? conversationId : undefined })}?side=1600` : undefined)
</script>

<!-- One slide, whose words grow with the room it is given. -->
<div class={['@container flex aspect-video overflow-hidden rounded-[18px] bg-violet-soft text-violet-ink', extra]}>
  <div class="flex size-full gap-[4cqw] p-[6cqw]">
    <div class="flex min-w-0 flex-1 flex-col gap-[2.5cqw] overflow-hidden [overflow-wrap:anywhere]">
      {#if slide.title}<p class="text-[6.8cqw] leading-[1.2] font-semibold">{slide.title}</p>{/if}
      {#each slide.lines as line, index (index)}
        <p class={['text-[4cqw] leading-[1.35]', line.item && "pl-[3cqw] -indent-[3cqw] before:content-['•_']"]}>{line.text}</p>
      {/each}
      {#if slide.picture && !picture}<p class="text-[3.4cqw] text-muted">{t.slides.missing(slide.picture.name)}</p>{/if}
    </div>
    {#if picture}<img class="h-full w-2/5 flex-none rounded-[3cqw] object-cover" src={picture} alt={slide.picture!.name} />{/if}
  </div>
</div>
