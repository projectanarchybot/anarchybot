<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { list } from '../lib/format'
  import { namesOf } from '../lib/page-agents'
  import { numericDate } from '../lib/page-format'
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

  function detail({ holder, number, until, agentIds }: Certificate): string {
    const words = t.sites.certificate
    const day = numericDate(until)
    const kind = [KINDS[holder], number].filter(Boolean).join(' ')
    const names = namesOf(app.workspace?.agents ?? [], agentIds)
    const parts = [
      kind,
      until < Date.now() ? words.expired(day) : words.validUntil(day),
      names.length === 0 ? words.unused : words.usedBy(list(names)),
    ]
    return parts.filter(Boolean).join(' · ')
  }

  function lastUse({ used }: Certificate): string | undefined {
    return used && t.sites.certificate.lastUse(shortSite(used.site), numericDate(used.at))
  }
</script>

<ul class="flex flex-col gap-2">
  {#each certificates as one (one.id)}
    <li>
      <KeptRow icon="shield" tone="green" title={one.name} detail={detail(one)} last={lastUse(one)}>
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
