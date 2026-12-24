// Reads the circles of a mark drawn as an svg, for the builds that draw it again.

/** The circles of a mark drawn as an svg. */
export function circles(svg: string) {
  return [...svg.matchAll(/<circle([^>]*)\/>/g)].map(([, attributes = '']) => {
    const get = (name: string) => new RegExp(`\\b${name}="([^"]*)"`).exec(attributes)?.[1]
    return {
      x: Number(get('cx')),
      y: Number(get('cy')),
      r: Number(get('r')),
      stroke: get('stroke') ? Number(get('stroke-width')) : 0,
      color: get('class')?.replace('fill-', '') ?? get('fill') ?? 'ink',
      strokeColor: get('stroke'),
    }
  })
}
