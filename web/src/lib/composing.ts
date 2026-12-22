/** Enter sends and Shift+Enter breaks the line. On a touch keyboard Enter only breaks the line: there is a button. */
export function sendsMessage(event: KeyboardEvent): boolean {
  return event.key === 'Enter' && !event.shiftKey && !event.isComposing && !matchMedia('(pointer: coarse)').matches
}
