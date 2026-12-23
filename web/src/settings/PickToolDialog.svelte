<script lang="ts">
  import { narrow } from '../lib/app.svelte'
  import { fileSize } from '../lib/page-format'
  import type { ToolOffer } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import GrabHandle from '../ui/GrabHandle.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import Modal from '../ui/Modal.svelte'
  import Tag from '../ui/Tag.svelte'
  import { more } from '../ui/moreIcons'
  import Row from '../things/Row.svelte'

  type Props = {
    offers: ToolOffer[]
    /** The person may add one of their own. */
    ownAllowed: boolean
    oninstall: (offer: ToolOffer) => void
    onown: () => void
    onclose: () => void
  }
  let { offers, ownAllowed, oninstall, onown, onclose }: Props = $props()

  const words = $derived(t.otherTools)
  const titleId = $props.id()
  let sought = $state('')
  const found = $derived(offers.filter(({ name }) => name.toLocaleLowerCase().includes(sought.trim().toLocaleLowerCase())))
</script>

<Modal labelledby={titleId} width={420} {onclose}>
  {#if narrow.current}<GrabHandle />{/if}
  <div class="flex min-h-0 flex-col gap-4 p-6 max-mid:px-5">
    <h2 class="text-20 font-semibold" id={titleId}>{words.add}</h2>
    <div class="relative flex-none">
      <Icon name="search" class="pointer-events-none absolute top-3.5 left-4 text-muted" />
      <input class="control h-12 pl-11 max-mid:text-16" type="search" aria-label={words.search} placeholder={words.search} bind:value={sought} />
    </div>
    <ul class="flex min-h-0 flex-col gap-2.5 overflow-y-auto">
      {#each found as offer (offer.id)}
        <li>
          <Row view={{ lead: { icon: 'squareTerminal', tone: 'violet' }, title: offer.name, sub: offer.lacksNode ? words.needsNode : words.free(fileSize(offer.bytes)) }}>
            {#snippet end()}
              {#if offer.lacksNode}
                <Tag tone="orange">{words.noNode}</Tag>
              {:else}
                <Button class="h-11 px-4" onclick={() => oninstall(offer)}>{words.install}</Button>
              {/if}
            {/snippet}
          </Row>
        </li>
      {:else}
        {#if sought.trim() !== ''}<li class="text-13 text-muted">{words.noMatch}</li>{/if}
      {/each}
      {#if ownAllowed}
        <li>
          <button type="button" class="flex min-h-15 w-full items-center gap-3 rounded-[18px] bg-field px-3.5 text-left" onclick={onown}>
            <IconTile icon={more.code} tone="field" />
            <span class="flex min-w-0 flex-1 flex-col">
              <span class="truncate text-15 font-semibold max-mid:text-16">{words.own}</span>
              <span class="truncate text-13 text-muted">{words.ownNote}</span>
            </span>
            <Icon name={more.chevronRight} class="text-muted" />
          </button>
        </li>
      {/if}
    </ul>
    <div class="flex flex-none justify-end pt-1">
      <Button look="quiet" onclick={onclose}>{t.close}</Button>
    </div>
  </div>
</Modal>
