<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { list } from '../lib/format'
  import { longDate } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Certificate } from '../lib/protocol'
  import CertificateDialog from './CertificateDialog.svelte'
  import type { Forgetting } from './forgetting'
  import { shortSite } from './kept.svelte'
  import KeptMenu from './KeptMenu.svelte'
  import KeptRow from './KeptRow.svelte'

  type Props = { certificates: Certificate[]; onforget: (one: Forgetting) => void }
  let { certificates, onforget }: Props = $props()

  const app = useApp()
  let editing = $state.raw<Certificate>()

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
          <KeptMenu
            name={one.name}
            onedit={() => (editing = one)}
            onforget={() => onforget({ title: t.sites.certificate.forgetTitle(one.name), text: t.sites.certificate.forgetText, question: { type: 'removeCertificate', id: one.id } })}
          />
        {/snippet}
      </KeptRow>
    </li>
  {/each}
</ul>

{#if editing}
  <CertificateDialog one={editing} onclose={() => (editing = undefined)} />
{/if}
