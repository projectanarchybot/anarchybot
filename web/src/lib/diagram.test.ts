import { describe, expect, it } from 'vitest'
import { readDiagram } from './diagram'
import { layOut } from './diagram-layout'

const measure = (text: string) => text.length * 7

const FLOW = `flowchart TD
  A[Chegou a conta] --> B{Passou do limite?}
  B -->|sim| C(Avisar a Marina)
  B -- não --> D[Guardar]`

describe('readDiagram', () => {
  it('reads boxes, shapes and what is said over an arrow', () => {
    const read = readDiagram(FLOW)
    expect(read?.kind).toBe('flow')
    if (read?.kind !== 'flow') return
    expect(read.boxes.map((box) => [box.label, box.shape])).toEqual([
      ['Chegou a conta', 'box'],
      ['Passou do limite?', 'choice'],
      ['Avisar a Marina', 'round'],
      ['Guardar', 'box'],
    ])
    expect(read.links.map((link) => link.label)).toEqual([undefined, 'sim', 'não'])
  })

  it('reads who says what to whom, and notes', () => {
    const read = readDiagram('sequenceDiagram\n participant M as Marina\n M->>Lia: pede\n Lia-->>M: responde\n Note over M,Lia: pronto')
    expect(read).toMatchObject({ kind: 'sequence', who: ['Marina', 'Lia'] })
    if (read?.kind === 'sequence') expect(read.said).toHaveLength(3)
  })

  it('reads a time line with more than one thing on a moment', () => {
    const read = readDiagram('timeline\n title A casa\n 2024 : Obra : Mudança\n 2025 : Festa')
    expect(read).toMatchObject({ kind: 'timeline', title: 'A casa', moments: [{ when: '2024', what: ['Obra', 'Mudança'] }, { when: '2025' }] })
  })

  // Half a drawing would say something the block does not.
  it.each([
    'pie title X\n "a" : 1',
    'flowchart TD\n A --> B\n subgraph um\n C --> D\n end',
    'flowchart TD\n A[aberta --> B',
    'sequenceDiagram\n loop sempre\n A->>B: oi\n end',
    'flowchart TD',
    `flowchart TD\n${Array.from({ length: 61 }, (_, at) => ` n${at} --> n${at + 1}`).join('\n')}`,
  ])('leaves what it does not read as text: %s', (text) => {
    expect(readDiagram(text)).toBeUndefined()
  })
})

describe('layOut', () => {
  it('keeps every box inside the drawing and apart from the others, a cycle included', () => {
    const drawing = layOut(readDiagram('flowchart LR\n A --> B\n B --> C\n C --> A\n A --> C\n C --> C')!, measure)
    for (const box of drawing.boxes) {
      expect(box.x).toBeGreaterThanOrEqual(0)
      expect(box.x + box.width).toBeLessThanOrEqual(drawing.width)
      expect(box.y + box.height).toBeLessThanOrEqual(drawing.height)
      for (const other of drawing.boxes) {
        if (other === box) continue
        const apart = box.x + box.width <= other.x || other.x + other.width <= box.x || box.y + box.height <= other.y || other.y + other.height <= box.y
        expect(apart).toBe(true)
      }
    }
  })
})
