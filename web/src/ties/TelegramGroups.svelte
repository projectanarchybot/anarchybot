<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { TelegramGroup } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'

  /** The groups the Telegram bot was put in: it answers only in the ones the person lets it. */
  type Props = { bot: string }
  let { bot }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const words = $derived(t.ties.groups)

  let groups = $state.raw<TelegramGroup[]>()

  void asking.run(async () => (groups = await app.ask({ type: 'telegramGroups' })))

  const allow = (chat: string, allowed: boolean) =>
    asking.run(async () => (groups = await app.ask({ type: 'allowTelegramGroup', chat, allowed })))
</script>

<section class="flex flex-col gap-1">
  <h3 class="font-semibold">{words.title}</h3>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  <p class="text-13 text-muted">{words.help(bot)}</p>
  {#if groups?.length === 0}
    <p class="text-13 text-muted">{words.none}</p>
  {/if}
  {#each groups ?? [] as group (group.chat)}
    <SwitchLine name={group.title} disabled={!app.participates || asking.busy} get={() => group.allowed} set={(on) => void allow(group.chat, on)} />
  {/each}
</section>
