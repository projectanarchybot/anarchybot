<script lang="ts">
  import { narrow } from '../lib/app.svelte'
  import { t } from '../lib/texts'
  import IconButton from '../ui/IconButton.svelte'
  import MessageField from '../ui/MessageField.svelte'

  type Props = {
    draft: string
    field?: HTMLTextAreaElement
    onsend: (text: string) => void
    onattach: () => void
  }
  let { draft = $bindable(), field = $bindable(), onsend, onattach }: Props = $props()

  const size = $derived(narrow.current ? 44 : 40)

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
  <IconButton icon="paperclip" label={t.attach} {size} onclick={onattach} />
  <MessageField
    class="my-[8.5px] max-h-40 min-h-[23px] min-w-0 flex-1 text-15 max-mid:my-[11px] max-mid:text-16"
    rows={1}
    aria-label={t.writeToTeamShort}
    placeholder={narrow.current ? t.writeToTeamShort : t.writeToTeam}
    bind:value={draft}
    bind:element={field}
    onsend={send}
  />
  <IconButton icon="arrowUp" label={t.send} look="strong" type="submit" {size} />
</form>
