<script lang="ts">
  import MentionField from '../conversation/MentionField.svelte'
  import { useApp } from '../lib/app.svelte'
  import { NEW_CONVERSATION } from '../lib/route'
  import { t } from '../lib/page-texts'
  import IconButton from '../ui/IconButton.svelte'

  /** `who` answers unless someone else is called by name. */
  type Props = { who: string; field?: HTMLTextAreaElement }
  let { who, field = $bindable() }: Props = $props()

  const app = useApp()

  function send() {
    if (!app.startConversation([who])) field?.focus()
  }
</script>

<form
  class="flex flex-none items-end gap-2 rounded-[30px] bg-card p-2.5 outline-1 -outline-offset-1 outline-outline focus-within:outline-2 focus-within:-outline-offset-2 focus-within:outline-blue"
  onsubmit={(event) => {
    event.preventDefault()
    send()
  }}
>
  <!-- Files are attached where a conversation begins, which keeps what was written here. -->
  <IconButton icon="paperclip" label={t.attach} size={44} href={NEW_CONVERSATION} />
  <MentionField
    class="my-2.5 max-h-40 min-h-6 min-w-0 flex-1 text-16"
    rows={1}
    aria-label={t.homePage.ask}
    placeholder={t.homePage.ask}
    presentIds={[who]}
    activities={[]}
    bind:value={app.newRequest}
    bind:element={field}
    onsend={send}
  />
  <IconButton icon="arrowUp" label={t.send} look="strong" type="submit" size={44} />
</form>
