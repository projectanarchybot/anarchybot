<script lang="ts">
  import PairDialog from '../anywhere/PairDialog.svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { seenAt } from '../lib/page-format'
  import type { Session, Settings } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Confirm from '../ui/Confirm.svelte'
  import RemoveButton from '../ui/RemoveButton.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import Tag from '../ui/Tag.svelte'
  import ItemRow from './ItemRow.svelte'
  import SettingsCard from './SettingsCard.svelte'
  import TerminalSwitch from './TerminalSwitch.svelte'

  type Props = { sessions: Session[]; terminal: Settings['terminal']; linkCards: boolean; wanted: boolean }
  let { sessions, terminal, linkCards, wanted }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  let confirming = $state(false)
  let pairing = $state(false)
  /** Shown once, and gone with the screen. */
  let code = $state<string>()

  async function newCode() {
    confirming = false
    await asking.run(async () => (code = await app.ask({ type: 'newCode' })))
  }
</script>

<SettingsCard group="acesso" {wanted}>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  <ul class="flex flex-col gap-2">
    {#each sessions as session (session.id)}
      {const whose = $derived(app.otherPerson(session.by))}
      {const name = $derived(session.extension ? t.access.extensionOf(session.name) : session.name)}
      <ItemRow
        title={whose ? `${whose}, ${name}` : name}
        detail={session.current ? t.access.now : seenAt(session.at, now())}
      >
        {#snippet end()}
          {#if session.current}
            <Tag tone="blue">{t.you}</Tag>
          {:else}
            <RemoveButton
              label={t.access.end}
              title={t.access.endTitle(name)}
              text={session.anywhere ? t.places.comeBack : t.access.endText}
              onremove={() => void asking.inTurn(session.id, () => app.change({ type: 'endSession', id: session.id }))}
            />
          {/if}
        {/snippet}
      </ItemRow>
    {/each}
  </ul>
  {#if app.owns}
    <div role="status">
      {#if code}
        <p class="text-13 text-muted">{t.access.newCode}</p>
        <p class="text-28 font-semibold tracking-widest tabular-nums">{code}</p>
      {/if}
    </div>
    <SwitchLine
      name={t.conversing.cards}
      help={t.conversing.cardsNote}
      largerHelp
      get={() => linkCards}
      set={(on) => void asking.inTurn(on, () => app.change({ type: 'setLinkCards', on }))}
    />
    {#if app.advanced}<TerminalSwitch {terminal} />{/if}
    <!-- With an account, another device comes in by signing in on it. -->
    {#if !app.workspace?.anywhere}
      <Button class="h-10 w-full px-4.5 max-mid:h-11" onclick={() => (pairing = true)}>{t.places.pair}</Button>
    {/if}
    <Button class="h-10 w-full px-4.5 max-mid:h-11" onclick={() => (confirming = true)}>{t.access.changeCode}</Button>
  {/if}
</SettingsCard>

{#if pairing}
  <PairDialog onclose={() => (pairing = false)} />
{/if}

{#if confirming}
  <Confirm
    icon="trash"
    title={t.access.changeCodeTitle}
    text={t.access.changeCodeText}
    confirmLabel={t.access.changeCode}
    onconfirm={() => void newCode()}
    oncancel={() => (confirming = false)}
  />
{/if}
