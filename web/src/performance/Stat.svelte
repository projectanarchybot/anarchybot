<script lang="ts">
  type Props = { label: string; value: string; note?: string; tone?: 'green' | 'orange' }
  let { label, value, note, tone }: Props = $props()
</script>

<div class="flex min-w-0 flex-col gap-1.5 rounded-3xl border border-line bg-card p-4.5">
  <p class="text-13 text-muted">{label}</p>
  <p class="truncate text-[calc(34px*var(--letters,1))] leading-10 font-semibold tabular-nums">{value}</p>
  {#if note}
    <p class={['truncate text-13', tone === 'green' ? 'font-medium text-green-ink' : tone === 'orange' ? 'font-medium text-orange-ink' : 'text-muted']}>
      {note}
    </p>
  {/if}
</div>
