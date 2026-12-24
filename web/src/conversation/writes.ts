// What the box does by itself while one writes: it stays plain text, and one key takes it back.

/** A pasted text longer than this becomes a file of the message. */
const LONGEST_PASTE = 8000
/** A line of a list: how deep it is, and its dash or its number. */
const MARK = /^( *)(?:(-)|(\d{1,9})\.) /
const ADDRESS = /^https?:\/\/[^\s<>]+$/i

/** Writes in the place of a piece of the field, keeping the undo of the browser, as typing does. */
export function put(field: HTMLTextAreaElement, from: number, to: number, text: string): void {
  field.setSelectionRange(from, to)
  document.execCommand(text === '' ? 'delete' : 'insertText', false, text)
}

/** `long` takes a pasted text too big to be read in the box; without it, it is pasted as any other. */
export function writes(field: HTMLTextAreaElement, long: ((text: string) => void) | undefined): () => void {
  const events = new AbortController()
  const { signal } = events
  /** What was last done by itself, and what there would have been instead. */
  let done: { value: string; from: number; to: number; instead: string } | undefined

  function change(from: number, to: number, text: string, instead: string): void {
    put(field, from, to, text)
    done = { value: field.value, from, to: field.selectionStart, instead }
  }

  field.addEventListener(
    'beforeinput',
    (event) => {
      const { selectionStart: start, selectionEnd: end, value } = field
      if (start !== end) return
      if (event.inputType === 'deleteContentBackward' && done?.value === value && done.to === start) {
        event.preventDefault()
        put(field, done.from, done.to, done.instead)
        done = undefined
      }
      if (event.inputType !== 'insertLineBreak') return
      const line = value.lastIndexOf('\n', start - 1) + 1
      const found = MARK.exec(value.slice(line, start))
      if (!found) return
      event.preventDefault()
      const [mark, indent, dash, number] = found
      // A line with nothing but its mark ends the list.
      if (line + mark.length === start) change(line, start, '', mark)
      else change(start, start, `\n${indent}${dash ?? `${Number(number) + 1}.`} `, '\n')
    },
    { signal },
  )
  field.addEventListener(
    'paste',
    (event) => {
      const data = event.clipboardData
      // Files are taken by the conversation.
      if (!data || data.files.length > 0) return
      const text = data.getData('text/plain')
      if (long && text.length > LONGEST_PASTE) {
        event.preventDefault()
        long(text)
        return
      }
      const { selectionStart: start, selectionEnd: end, value } = field
      const words = value.slice(start, end)
      const address = text.trim()
      if (words.trim() === '' || words.includes('\n') || ADDRESS.test(words.trim()) || !ADDRESS.test(address)) return
      event.preventDefault()
      change(start, end, `[${words}](${address})`, address)
    },
    { signal },
  )
  return () => events.abort()
}
