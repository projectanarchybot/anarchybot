<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { fileSize } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Adjustment, AgentColor } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import type { IconSource } from '../ui/icons'
  import { more } from '../ui/moreIcons'

  /** What the bot prepared for the server, which one touch of who may do it carries out. */
  let { card }: { card: Adjustment } = $props()

  const app = useApp()
  const words = $derived(t.care.card)
  let failure = $state<string>()
  let sending = $state(false)

  type Said = { icon: IconSource; color: AgentColor; title: string; detail: string; yes: string }

  const said = $derived.by((): Said => {
    const name = card.name ?? ''
    // A machine is called by the first part of its name: the whole of it is an address.
    const [machine = name] = name.split('.')
    const of = (icon: IconSource, color: AgentColor, title: string, detail: string, yes: string): Said => ({ icon, color, title, detail, yes })
    switch (card.setting.slice(card.setting.indexOf(':') + 1)) {
      case 'update':
        return of(more.refresh, 'blue', words.update(name), words.updateDetail, t.general.update)
      case 'copy_now':
        return of(more.archive, 'green', words.copy, words.copyDetail, t.care.server.copyNow)
      case 'restart':
        return of(more.refresh, 'orange', words.restart, words.restartDetail, t.general.restart)
      case 'free_space':
        return of(more.server, 'blue', words.free(fileSize(Number(name))), words.freeDetail, t.care.server.clean)
      case 'repair':
        return of(more.wrench, 'violet', words.repair, words.repairDetail, t.care.fixing.title)
      case 'install': {
        const [key = '', bytes = '0'] = name.split('|')
        return of(more.package, 'blue', words.programs[key] ?? key, words.installDetail(fileSize(Number(bytes))), words.install)
      }
      case 'vps_restart':
        return of(more.server, 'orange', words.machineRestart(machine), words.machineRestartDetail, t.general.restart)
      default:
        return of(more.server, 'orange', words.machineCopy(machine), words.machineCopyDetail, words.machineCopyYes)
    }
  })

  const waits = $derived(card.after === undefined || card.after === 'failed')
  const ended = $derived(card.after === undefined ? undefined : words.ended[card.after])

  function answer(yes: boolean) {
    if (sending) return
    failure = undefined
    sending = true
    app
      .ask({ type: 'answerCard', id: card.id, yes })
      .catch((error: unknown) => (failure = why(error)))
      .finally(() => (sending = false))
  }
</script>

<section class="flex max-w-105 flex-col gap-3.5 rounded-[22px] border border-line bg-card p-4" aria-label={said.title}>
  <div class="flex items-center gap-3">
    <Icon name={said.icon} color={said.color} size={36} />
    <span class="flex min-w-0 flex-1 flex-col">
      <span class="font-semibold [overflow-wrap:anywhere]">{said.title}</span>
      <span class="text-13 text-muted">{said.detail}</span>
    </span>
  </div>
  {#if ended}<p class="text-13 text-muted" role="status">{ended}</p>{/if}
  {#if waits && app.owns}
    <div class="flex items-center gap-2">
      <Button look="strong" class="h-11 flex-1 px-5" aria-busy={sending} onclick={() => answer(true)}>{said.yes}</Button>
      <Button look="quiet" class="h-11 flex-1 px-3" onclick={() => answer(false)}>{t.care.restart.notNow}</Button>
    </div>
  {/if}
  {#if failure}<Alert>{failure}</Alert>{/if}
</section>
