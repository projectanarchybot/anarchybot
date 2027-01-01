<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { list } from '../lib/format'
  import { longDate } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Certificate } from '../lib/protocol'
  import Confirm from '../ui/Confirm.svelte'
  import RowMenu from '../ui/RowMenu.svelte'
  import CertificateDialog from './CertificateDialog.svelte'
  import { shortSite } from './kept.svelte'
  import KeptRow from './KeptRow.svelte'

  type Props = { certificates: Certificate[]; onforget: (id: string) => void }
  let { certificates, onforget }: Props = $props()

  const app = useApp()
  let editing = $state.raw<Certificate>()
  let forgetting = $state.raw<Certificate>()

  const KINDS = { person: 'e-CPF', company: 'e-CNPJ', other: '' }

  function detail({ holder, number, until, agentIds, used }: Certificate): string {
    const words = t.sites.certificate
    const day = longDate(until)
    const kind = [KINDS[holder], number].filter(Boolean).join(' ')
    const names = list(app.agentsOf(agentIds).map((agent) => agent.name))
    const parts = [
      kind,
      until < Date.now() ? words.expired(day) : words.validUntil(day),
      agentIds.length === 0 ? words.unused : words.usedBy(names),
      used ? words.lastUse(shortSite(used.site), longDate(used.at)) : '',
    ]
    return parts.filter(Boolean).join(' · ')
  }
</script>

<ul class="flex flex-col gap-2">
  {#each certificates as one (one.id)}
    <li>
      <KeptRow icon="shield" tone="green" title={one.name} detail={detail(one)}>
        {#snippet end()}
          <RowMenu
            label={t.sites.more(one.name)}
            size={narrow.current ? 44 : 36}
            items={[
              { name: t.sites.edit, chosen: () => (editing = one) },
              { name: t.sites.forget, danger: true, chosen: () => (forgetting = one) },
            ]}
          />
        {/snippet}
      </KeptRow>
    </li>
  {/each}
</ul>

{#if editing}
  <CertificateDialog one={editing} onclose={() => (editing = undefined)} />
{/if}
{#if forgetting}
  <Confirm
    icon="trash"
    title={t.sites.certificate.forgetTitle(forgetting.name)}
    text={t.sites.certificate.forgetText}
    confirmLabel={t.sites.forget}
    onconfirm={() => {
      const id = forgetting!.id
      forgetting = undefined
      onforget(id)
    }}
    oncancel={() => (forgetting = undefined)}
  />
{/if}
