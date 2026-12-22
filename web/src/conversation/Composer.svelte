<script lang="ts">
  import { narrow } from '../lib/app.svelte'
  import { sendsMessage } from '../lib/composing'
  import { t } from '../lib/texts'
  import Icon from '../ui/Icon.svelte'

  type Props = {
    draft: string
    field?: HTMLTextAreaElement
    onsend: (text: string) => void
    onattach: () => void
  }
  let { draft = $bindable(), field = $bindable(), onsend, onattach }: Props = $props()

  function send() {
    const text = draft.trim()
    if (text !== '') {
      onsend(text)
      draft = ''
    }
    field?.focus()
  }
</script>

<form
  class="flex min-h-15 items-end gap-2.5 rounded-[30px] bg-card p-2.5 shadow-[0_6px_20px_#0000000f] outline-1 -outline-offset-1 outline-outline focus-within:outline-2 focus-within:-outline-offset-2 focus-within:outline-blue max-mid:gap-1.5 max-mid:bg-panel max-mid:p-2"
  onsubmit={(event) => {
    event.preventDefault()
    send()
  }}
>
  <button type="button" class="round" aria-label={t.attach} title={t.attach} onclick={onattach}><Icon name="paperclip" /></button>
  <textarea
    class="my-[8.5px] field-sizing-content max-h-40 min-h-[23px] min-w-0 flex-1 resize-none text-15 outline-none placeholder:text-muted max-mid:my-[11px] max-mid:text-16"
    rows="1"
    aria-label={t.writeToTeamShort}
    placeholder={narrow.current ? t.writeToTeamShort : t.writeToTeam}
    bind:value={draft}
    bind:this={field}
    onkeydown={(event) => {
      if (!sendsMessage(event)) return
      event.preventDefault()
      send()
    }}
  ></textarea>
  <button type="submit" class="round bg-strong text-on-strong" aria-label={t.send} title={t.send}><Icon name="arrowUp" /></button>
</form>

<style>
  .round {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: center;
    width: 40px;
    height: 40px;
    border-radius: 50%;
  }

  @media (width < 820px) {
    .round {
      width: 44px;
      height: 44px;
    }
  }
</style>
