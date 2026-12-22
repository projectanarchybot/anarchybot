<script module lang="ts">
  import type { Role } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Icon from '../ui/Icon.svelte'

  const ROLES: Role[] = ['viewer', 'member', 'owner']
  /** The least role with each ability, as the server holds it. */
  const ABILITIES = [
    ['read', 'viewer'],
    ['talk', 'member'],
    ['answer', 'member'],
    ['agents', 'member'],
    ['accounts', 'owner'],
    ['invite', 'owner'],
  ] as const
</script>

<script lang="ts">
  import { useApp } from '../lib/app.svelte'

  let { class: extra }: { class?: string } = $props()

  const app = useApp()
  const abilities = $derived(app.simple ? { ...t.people.abilities, ...t.plain.abilities } : t.people.abilities)
</script>

<section class={['card flex-none gap-3! rounded-3xl! p-5!', extra]}>
  <h2 class="text-16 font-semibold" id="abilities">{t.people.can}</h2>
  <table class="w-full text-13" aria-labelledby="abilities">
    <thead>
      <tr class="text-muted">
        <td></td>
        {#each ROLES as role (role)}<th scope="col" class="px-1 pb-2 font-medium">{t.people.roles[role]}</th>{/each}
      </tr>
    </thead>
    <tbody>
      {#each ABILITIES as [ability, least] (ability)}
        <tr>
          <th scope="row" class="py-3 pr-2 text-left font-normal">{abilities[ability]}</th>
          {#each ROLES as role (role)}
            {const may = $derived(ROLES.indexOf(role) >= ROLES.indexOf(least))}
            <td class="text-center">
              <span class={['inline-flex align-middle', may ? 'text-green-ink' : 'text-muted']} aria-hidden="true">
                {#if may}<Icon name="check" size={16} />{:else}—{/if}
              </span>
              <span class="sr-only">{may ? t.people.yes : t.people.no}</span>
            </td>
          {/each}
        </tr>
      {/each}
    </tbody>
  </table>
</section>
