<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { MailRule } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import IconButton from '../ui/IconButton.svelte'

  type Props = { onnew: () => void; onclose: () => void }
  let { onnew, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  let rules = $state.raw<MailRule[]>()

  app.ask({ type: 'mailRules' }).then(
    (told) => (rules = told),
    (error: unknown) => (asking.failure = why(error)),
  )

  const remove = (id: string) => void asking.inTurn(id, async () => (rules = await app.ask({ type: 'removeMailRule', id })))
</script>

<Dialog title={t.mailPage.rules} cancelLabel={t.close} {onclose} onsubmit={onclose}>
  <div class="flex flex-col gap-2">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    <ul class="flex flex-col gap-2">
      {#each rules ?? [] as rule (rule.id)}
        <li class="flex min-h-14 items-center gap-2 rounded-2xl bg-field pl-4">
          <span class="min-w-0 flex-1 py-2 [overflow-wrap:anywhere]">{t.mailPage.ruleSays(rule.sender, rule.word, rule.folder)}</span>
          <IconButton icon="trash" label={t.mailPage.removeRule(rule.folder)} size={44} onclick={() => remove(rule.id)} />
        </li>
      {/each}
    </ul>
    <Button class="h-11" onclick={onnew}>{t.mailPage.newRule}</Button>
  </div>
</Dialog>
