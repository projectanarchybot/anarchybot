<script module lang="ts">
  /** What the list shows: the inbox, what the server of the mail marks or keeps apart, or a folder of the person. */
  export type Place = 'inbox' | 'starred' | 'sent' | 'drafts' | `folder:${string}`

  export function placeName(place: Place): string {
    if (place.startsWith('folder:')) return place.slice('folder:'.length)
    return t.mailPage[place as Exclude<Place, `folder:${string}`>]
  }
</script>

<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { MailFolders } from '../lib/protocol'
  import Button from '../ui/Button.svelte'
  import { hangFrom } from '../ui/hang'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import RowMenu from '../ui/RowMenu.svelte'

  type Props = {
    place: Place
    /** What the button says while the inbox is shown. */
    name: string
    /** Messages being written, that have not been sent. */
    drafts: number
    /** All accounts are listed: only then does the button open the folders, else it goes back to all. */
    all: boolean
    onall: () => void
    onchoose: (place: Place) => void
    onrules: () => void
  }
  let { place, name, drafts, all, onall, onchoose, onrules }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  let folders = $state.raw<MailFolders>()

  /** Counted when the list of folders is opened, so the page does not wait for the server of the mail. */
  const count = () => void asking.run(async () => (folders = await app.ask({ type: 'mailFolders' })))

  const counted = (n: number | undefined) => (n ? String(n) : undefined)
  const row = (at: Place, detail?: number) => ({
    key: at,
    name: placeName(at),
    detail: counted(detail),
    checked: at === place,
    chosen: () => onchoose(at),
  })

  const items = $derived([
    { ...row('inbox', folders?.unread), icon: more.inbox, color: 'blue' as const },
    { ...row('starred', folders?.starred), icon: more.bookmark, color: 'yellow' as const },
    { ...row('sent'), icon: 'send' as const, color: 'green' as const },
    { ...row('drafts', drafts), icon: 'pencil' as const, color: 'violet' as const },
    ...(folders?.folders ?? []).map((one) => ({ ...row(`folder:${one.name}`, one.count), icon: 'folder' as const, color: 'orange' as const })),
    ...(app.participates ? [{ name: t.mailPage.rules, icon: more.funnel, chosen: onrules }] : []),
  ])
</script>

<!-- A box of its own keeps the button whole in the row that scrolls. -->
<span class="flex flex-none">
  <RowMenu label={t.mailPage.folders} {items} width={288} place={hangFrom} onopen={count}>
    {#snippet trigger(id)}
      <Button
        look={all ? 'strong' : 'outline'}
        class="flex h-10 flex-none items-center gap-1.5 px-4 max-mid:h-11"
        popovertarget={all ? id : undefined}
        aria-pressed={all ? undefined : false}
        onclick={(event: MouseEvent) => {
          if (all) return
          // The press that goes back to all does not also open the folders.
          event.preventDefault()
          onall()
        }}
      >
        <span class="max-w-48 truncate">{place === 'inbox' ? name : placeName(place)}</span>
        {#if all}<Icon name="chevronDown" size={16} />{/if}
      </Button>
    {/snippet}
    {#snippet above()}
      {#if asking.failure}<p class="px-3.5 pb-2 text-13 text-red-ink" role="alert">{asking.failure}</p>{/if}
    {/snippet}
  </RowMenu>
</span>
