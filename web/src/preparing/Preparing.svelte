<script lang="ts">
  import { narrow } from '../lib/app.svelte'
  import { atTheMachine } from '../lib/computer'
  import { t } from '../lib/page-texts'
  import type { Workspace } from '../lib/protocol'
  import AccountQuestion from './AccountQuestion.svelte'
  import EnterAccount from './EnterAccount.svelte'
  import FirstBot from './FirstBot.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import { ServerState } from './server.svelte'

  /** `step` is where the preparing is: nobody looked yet, the account, and the first bot. */
  type Props = { workspace: Workspace; step: number }
  let { workspace, step }: Props = $props()

  const server = new ServerState()
  let skipped = $state(false)
  // The account comes before the questions, while there is one to enter. Only a page of the
  // computer itself may ask for it: from anywhere else it is done later, in Configurações.
  const entering = $derived(step === 0 && atTheMachine && workspace.anywhere !== undefined && !workspace.anywhere.joined && !skipped)
  // Said once: the server tells every tab where it went.
  let decided = false

  // Whoever has an account already, and a computer with all it takes, is not asked the first question.
  $effect(() => {
    if (step !== 0 || entering || decided || !server.app.settings || (server.connected && !server.computer)) return
    decided = true
    void server.go(server.connected && !server.blocked && !server.lacking ? 2 : 1)
  })
</script>

{#if entering}
  <EnterAccount onskip={() => (skipped = true)} />
{:else if step >= 2}
  <FirstBot {workspace} back={narrow.current ? undefined : () => void server.go(1)} />
{:else if step === 1 || server.looking.failure || server.moving.failure}
  <AccountQuestion {server} />
{:else}
  <!-- Until it is known whether there is a question to ask: one that would be skipped is not shown. -->
  <div class="flex h-full w-full items-center justify-center"><Spinner label={t.settingsPage.loading} /></div>
{/if}
