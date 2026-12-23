<!-- What the person does to a meeting going on in writing: give the word to the next, or end it. -->
<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { Meeting } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'

  type Props = { meeting: Meeting }
  let { meeting }: Props = $props()

  const app = useApp()
  let failure = $state<string>()

  function tell(type: 'meetingPass' | 'meetingEnd') {
    failure = undefined
    app.ask({ type, id: meeting.id }).catch((error: unknown) => (failure = why(error)))
  }
</script>

{#if app.participates}
  <div class="flex gap-2">
    <Button class="h-11 flex-1 px-4" onclick={() => tell('meetingPass')}>{t.meetings.pass}</Button>
    <Button look="danger" class="h-11 flex-1 px-4" onclick={() => tell('meetingEnd')}>{t.meetings.finish}</Button>
  </div>
  {#if failure}<Alert>{failure}</Alert>{/if}
{/if}
