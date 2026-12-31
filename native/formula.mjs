// Turns a formula of the words, as `read-web.mjs` gives it, into the code of a typed language. The
// language only says how each thing is written.

/** `types` knows what each name holds, since a typed language does not take a text for a yes. */
export function translate({ parameters, body }, types, dialect) {
  const held = new Map(types)
  for (const one of parameters) held.set(one.name, one.type)

  const kindOf = (node) => {
    if (['text', 'join', 'show', 'lower', 'upper', 'first', 'rest', 'joined', 'grouped'].some((key) => key in node)) return 'string'
    if ('found' in node) return 'boolean'
    if ('number' in node || 'round' in node) return 'number'
    if ('name' in node) return held.get(node.name) ?? 'string'
    if ('group' in node) return kindOf(node.group)
    if ('if' in node) return kindOf(node.then)
    if ('pick' in node || 'call' in node) return 'string'
    if (['===', '!==', '<', '>', '<=', '>='].includes(node.op)) return 'boolean'
    if (node.op === '+') return kindOf(node.left) === 'number' && kindOf(node.right) === 'number' ? 'number' : 'string'
    if (node.op === '-' || node.op === '*' || node.op === '/') return 'number'
    return kindOf(node.right)
  }

  const truth = (node) => {
    const kind = kindOf(node)
    if (kind === 'boolean') return expression(node)
    return kind === 'string' ? dialect.filled(expression(node)) : `(${expression(node)}) != 0`
  }

  const expression = (node) => {
    if ('text' in node) return dialect.text(node.text)
    if ('number' in node) return node.number
    if ('name' in node) return dialect.id(node.name)
    if ('group' in node) return `(${expression(node.group)})`
    if ('join' in node) return node.join.length === 0 ? '""' : dialect.join(node.join.map(expression))
    if ('show' in node) return dialect.show(expression(node.show))
    // Divided as the web does, not as two whole numbers.
    if (node.round?.op === '/') return dialect.divided(expression(node.round.left), expression(node.round.right))
    if ('round' in node) return dialect.round(expression(node.round))
    if ('lower' in node) return dialect.lower(expression(node.lower))
    if ('upper' in node) return dialect.upper(expression(node.upper))
    if ('first' in node) return dialect.first(expression(node.first))
    if ('rest' in node) return dialect.rest(expression(node.rest))
    if ('joined' in node) return dialect.joined(expression(node.joined), expression(node.with))
    if ('found' in node) return dialect.found(node.found.pattern, expression(node.in))
    if ('grouped' in node) return dialect.grouped(expression(node.grouped), expression(node.locale))
    if ('if' in node) return dialect.when(truth(node.if), expression(node.then), expression(node.else))
    if ('pick' in node) return dialect.pick(node.pick.map(expression).join(', '), expression(node.at))
    if ('call' in node) return `${dialect.id(node.call)}(${node.args.map(expression).join(', ')})`
    const { op, left, right } = node
    if (op === '&&' && kindOf(left) === 'string') return dialect.when(truth(left), expression(right), '""')
    if (op === '||' && kindOf(left) === 'string') return dialect.orText(expression(left), expression(right))
    const written = dialect.operators[op] ?? op
    const grouped = op === '??' || op === '&&' || op === '||'
    // What stands in for a word of a list that ran out is said, though it is a number.
    const stands = op === '??' && kindOf(right) === 'number' ? dialect.show(expression(right)) : expression(right)
    const both = `${expression(left)} ${written} ${stands}`
    return grouped ? `(${both})` : both
  }

  const statement = (one) => {
    if ('giveIf' in one) return dialect.giveIf(truth(one.giveIf), expression(one.give))
    if ('give' in one) return `return ${expression(one.give)}`
    if ('let' in one) {
      held.set(one.let, kindOf(one.value))
      return dialect.constant(dialect.id(one.let), expression(one.value))
    }
    return dialect.inner(dialect.id(one.fun), one.parameters, translate(one, held, dialect))
  }
  return body.map(statement).join('\n')
}
