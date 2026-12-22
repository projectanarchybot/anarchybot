/**
 * xterm writes its rules in `<style>` elements and the colours of some letters in `style` attributes, both of
 * which the policy of the page refuses. Rather than open the policy, what it writes is taken through the object
 * model, which the policy allows: the rules go into sheets built here, and each declaration is set as a property.
 */
let taking = 0

/** From now until the returned function is called. */
export function takeStyles(): () => void {
  if (taking++ === 0) {
    document.createElement = function (tag: string, options?: ElementCreationOptions): HTMLElement {
      if (tag === 'style') return sheet()
      const element = Document.prototype.createElement.call(document, tag, options) as HTMLElement
      if (tag === 'span') element.setAttribute = setAttribute
      return element
    } as typeof document.createElement
  }
  return () => {
    // Back to the one of every document.
    if (--taking === 0) delete (document as Partial<Document>).createElement
  }
}

/** Stands in for a `<style>`: never shown, and what is written in it goes into a sheet. */
function sheet(): HTMLElement {
  const element = Document.prototype.createElement.call(document, 'template') as HTMLElement
  const rules = new CSSStyleSheet()
  document.adoptedStyleSheets = [...document.adoptedStyleSheets, rules]
  Object.defineProperty(element, 'textContent', { set: (written: string) => rules.replaceSync(written) })
  element.remove = () => {
    document.adoptedStyleSheets = document.adoptedStyleSheets.filter((one) => one !== rules)
    Element.prototype.remove.call(element)
  }
  return element
}

function setAttribute(this: HTMLElement, name: string, value: string): void {
  if (name !== 'style') return Element.prototype.setAttribute.call(this, name, value)
  for (const declaration of value.split(';')) {
    const colon = declaration.indexOf(':')
    if (colon > 0) this.style.setProperty(declaration.slice(0, colon).trim(), declaration.slice(colon + 1).trim())
  }
}
