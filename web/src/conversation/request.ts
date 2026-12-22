/** The card of the request a message carries, while it is on the page. */
export function requestCard(messageId: string): HTMLElement | undefined {
  return document.getElementById(`message-${messageId}`)?.querySelector<HTMLElement>('section') ?? undefined
}
