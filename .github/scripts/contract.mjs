// The guard of the contract between the apps and the server. Its shape is read from the types of
// web/src/lib/protocol.ts, never written a second time: what an app of a contract still taken may
// send and needs to receive has to stay so. Adding is free; removing, renaming, changing a type or
// making something required is not, until the least contract taken moves past the ones that had it.

import { createRequire } from 'node:module'

const web = createRequire(new URL('../../web/package.json', import.meta.url))

/** What goes each way on each socket of the server: said by the app, heard by it. */
const CHANNELS = {
  tab: ['TabFrame', 'ServerFrame'],
  browser: ['BrowserCommand', 'BrowserTold'],
  extension: ['ExtensionSaid', 'ExtensionTold'],
}
const KEYWORDS = {
  TSStringKeyword: 'string',
  TSNumberKeyword: 'number',
  TSBooleanKeyword: 'boolean',
  TSNullKeyword: 'null',
  TSUndefinedKeyword: 'undefined',
  TSUnknownKeyword: 'unknown',
  TSAnyKeyword: 'unknown',
  TSObjectKeyword: 'unknown',
  TSNeverKeyword: 'never',
}
const MONTHS_TAKEN = 6

let parser
function parsed(source) {
  parser ??= web('acorn').Parser.extend(web('@sveltejs/acorn-typescript').tsPlugin())
  return parser.parse(source, { sourceType: 'module', ecmaVersion: 'latest', locations: true }).body
}

/** The declarations of one module, by name, and where each name it imports comes from. */
function moduleOf(source) {
  const declared = new Map()
  const imported = new Map()
  for (const statement of parsed(source)) {
    if (statement.type === 'ImportDeclaration' && statement.source.value.startsWith('./')) {
      for (const one of statement.specifiers) imported.set(one.local.name, statement.source.value.slice(2))
      continue
    }
    const declaration = statement.type === 'ExportNamedDeclaration' ? statement.declaration : statement
    for (const one of declaration?.type === 'VariableDeclaration' ? declaration.declarations : [declaration]) {
      if (one?.id?.name) declared.set(one.id.name, one)
    }
  }
  return { declared, imported }
}

/**
 * The shape of what goes on each channel, with the types it names beside it. `read` gives the
 * source of a module by its name.
 */
export function shapeOf(read, channels = CHANNELS) {
  const modules = new Map()
  const moduleNamed = (name) => modules.get(name) ?? modules.set(name, moduleOf(read(name))).get(name)
  const types = {}

  function declarationOf(name, from) {
    const module = moduleNamed(from)
    const here = module.declared.get(name)
    if (here) return { declaration: here, from }
    const there = module.imported.get(name)
    if (!there) throw new Error(`${from}.ts: the type ${name} is not one the guard can read`)
    return declarationOf(name, there)
  }

  function named(name, from) {
    if (!(name in types)) {
      // Taken before it is read, for a type that names itself.
      types[name] = null
      const found = declarationOf(name, from)
      types[name] = declared(found.declaration, found.from)
    }
    return { ref: name }
  }

  function declared(declaration, from) {
    if (declaration.typeParameters) throw new Error(`${declaration.id.name}: a type with parameters cannot be sent`)
    if (declaration.type === 'TSTypeAliasDeclaration') return shape(declaration.typeAnnotation, from)
    if (declaration.type === 'TSInterfaceDeclaration') {
      const own = fields(declaration.body.body, from)
      const under = (declaration.extends ?? []).map((one) => named(one.expression.name, from))
      return under.length ? { all: [...under, own] } : own
    }
    // A list of words `as const`, which a type takes its values from.
    const value = declaration.init?.expression ?? declaration.init
    if (value?.type !== 'ArrayExpression') throw new Error(`${declaration.id.name}: not a list of words`)
    return { list: { any: value.elements.map((element) => ({ lit: element.value })) } }
  }

  function fields(members, from) {
    const all = members.map((member) => {
      if (member.type !== 'TSPropertySignature') throw new Error(`${from}.ts:${member.loc.start.line}: only fields can be sent`)
      const name = member.key.name ?? member.key.value
      return [name, [shape(member.typeAnnotation.typeAnnotation, from), member.optional ? 1 : 0]]
    })
    return { fields: Object.fromEntries(all) }
  }

  function reference(node, from) {
    const name = node.typeName.name
    const given = (node.typeArguments?.params ?? []).map((one) => shape(one, from))
    if (name === 'Array' || name === 'ReadonlyArray') return { list: given[0] }
    if (name === 'Readonly') return given[0]
    if (name === 'Partial') return { partial: given[0] }
    if (name === 'NonNullable') return { present: given[0] }
    if (name === 'Record') return { record: given }
    if (name === 'Pick') return { pick: given }
    if (name === 'Omit') return { omit: given }
    if (given.length) throw new Error(`${name}: a type with parameters cannot be sent`)
    return named(name, from)
  }

  function shape(node, from) {
    if (node.type in KEYWORDS) return KEYWORDS[node.type]
    switch (node.type) {
      case 'TSTypeReference':
        return reference(node, from)
      case 'TSUnionType':
        return { any: node.types.map((one) => shape(one, from)) }
      case 'TSIntersectionType':
        return { all: node.types.map((one) => shape(one, from)) }
      case 'TSArrayType':
        return { list: shape(node.elementType, from) }
      case 'TSTupleType':
        return { tuple: node.elementTypes.map((one) => shape(one.type === 'TSNamedTupleMember' ? one.elementType : one, from)) }
      case 'TSLiteralType':
        return { lit: node.literal.value ?? -node.literal.argument.value }
      case 'TSTypeLiteral':
        return fields(node.members, from)
      case 'TSParenthesizedType':
        return shape(node.typeAnnotation, from)
      case 'TSTypeQuery':
        return named(node.exprName.name, from)
      case 'TSIndexedAccessType':
        return { at: [shape(node.objectType, from), shape(node.indexType, from)] }
      case 'TSTypeOperator':
        if (node.operator === 'readonly') return shape(node.typeAnnotation, from)
        if (node.operator === 'keyof') return { keys: shape(node.typeAnnotation, from) }
    }
    throw new Error(`${from}.ts:${node.loc.start.line}: ${node.type} is not something the guard can read`)
  }

  const roots = Object.entries(channels).map(([channel, [said, heard]]) => [
    channel,
    { send: named(said, 'protocol'), receive: named(heard, 'protocol') },
  ])
  return { channels: Object.fromEntries(roots), types }
}

const literal = (variant) => 'lit' in variant
const object = (fields) => ({ kind: 'object', fields })

/** A shape as the plain cases it may be: atoms, literals, objects, lists. */
function cases(shape, types) {
  if (typeof shape === 'string') return shape === 'never' || shape === 'undefined' ? [] : [{ kind: shape }]
  if ('lit' in shape) return [{ kind: typeof shape.lit, lit: shape.lit }]
  if ('ref' in shape) return cases(types[shape.ref], types)
  if ('any' in shape) return shape.any.flatMap((one) => cases(one, types))
  if ('all' in shape) return shape.all.map((one) => cases(one, types)).reduce(both)
  if ('fields' in shape) return [object(shape.fields)]
  if ('list' in shape) return [{ kind: 'list', item: shape.list }]
  if ('map' in shape) return [{ kind: 'map', item: shape.map }]
  if ('present' in shape) return cases(shape.present, types).filter((one) => one.kind !== 'null')
  if ('tuple' in shape) return [{ kind: 'tuple', items: shape.tuple }]
  const changed = (inner, change) =>
    cases(inner, types).map((one) => (one.kind === 'object' ? object(change(Object.entries(one.fields))) : one))
  if ('partial' in shape) return changed(shape.partial, (fields) => Object.fromEntries(fields.map(([name, [type]]) => [name, [type, 1]])))
  for (const [operation, kept] of [['pick', true], ['omit', false]]) {
    if (!(operation in shape)) continue
    const [inner, keys] = shape[operation]
    const names = new Set(words(keys, types))
    return changed(inner, (fields) => Object.fromEntries(fields.filter(([name]) => names.has(name) === kept)))
  }
  if ('record' in shape) {
    const [keys, value] = shape.record
    if (cases(keys, types).every(literal)) return [object(Object.fromEntries(words(keys, types).map((name) => [name, [value, 0]])))]
    return [{ kind: 'map', item: value }]
  }
  if ('keys' in shape) {
    const names = cases(shape.keys, types).flatMap((one) => Object.keys(one.fields))
    return [...new Set(names)].map((name) => ({ kind: 'string', lit: name }))
  }
  const [inner, index] = shape.at
  const whole = cases(inner, types)
  if (index === 'number') return whole.flatMap((one) => (one.item ? [one.item] : one.items).flatMap((item) => cases(item, types)))
  return words(index, types).flatMap((name) => whole.flatMap((one) => (one.fields[name] ? cases(one.fields[name][0], types) : [])))
}

const words = (shape, types) => cases(shape, types).map((one) => one.lit)

/** What is in two shapes at once. */
function both(first, second) {
  return first.flatMap((one) =>
    second.flatMap((other) => {
      if (one.kind === 'unknown') return [other]
      if (other.kind === 'unknown') return [one]
      if (one.kind !== other.kind) return []
      if (one.kind !== 'object') return literal(one) && literal(other) && one.lit !== other.lit ? [] : [literal(one) ? one : other]
      const fields = { ...one.fields }
      for (const [name, [type, optional]] of Object.entries(other.fields)) {
        const [before, was] = fields[name] ?? []
        fields[name] = before === undefined ? [type, optional] : [{ all: [before, type] }, was && optional]
      }
      return [object(fields)]
    }),
  )
}

/** The words the field `name` of an object may be, when it may only be words. */
function wordsOf(variant, name, types) {
  const field = variant.fields[name]
  if (!field) return undefined
  const all = cases(field[0], types)
  return all.length && all.every(literal) ? all.map((one) => one.lit) : undefined
}

/** One case for each `type` a message may be, so that each is compared with its own. */
function byType(all, types) {
  return all.flatMap((one) => {
    const named = one.kind === 'object' && wordsOf(one, 'type', types)
    if (!named) return [one]
    return named.map((type) => object({ ...one.fields, type: [{ lit: type }, one.fields.type[1]] }))
  })
}

/** Whether two objects may be the same message: they share a word in each field that only has words. */
function alike(old, now, oldTypes, nowTypes) {
  return Object.keys(old.fields).every((name) => {
    const before = wordsOf(old, name, oldTypes)
    if (!before) return true
    const after = now.fields[name] && cases(now.fields[name][0], nowTypes)
    return !!after?.some((one) => (literal(one) ? before.includes(one.lit) : one.kind === typeof before[0]))
  })
}

const label = (variant, types) => (variant.kind === 'object' && wordsOf(variant, 'type', types)?.[0]) || ''

/**
 * What of the `old` shapes the `now` ones no longer keep. `send` is what old apps say, which the
 * server still has to take; `receive` is what they hear, which they still have to understand.
 */
export function broken(old, now) {
  const seen = new Set()

  function compare(before, after, way, path) {
    const key = `${way} ${JSON.stringify([before, after])}`
    if (seen.has(key)) return []
    // Taken as kept while it is looked at, for a type that holds itself.
    seen.add(key)
    const found = differences(before, after, way, path)
    if (found.length) seen.delete(key)
    return found
  }

  function differences(before, after, way, path) {
    const olds = byType(cases(before, old.types), old.types)
    const news = byType(cases(after, now.types), now.types)
    const anything = (all) => all.some((one) => one.kind === 'unknown')
    const found = []
    if (way === 'receive' && !anything(olds)) {
      for (const one of news) {
        const kept = olds.some((other) => other.kind === one.kind && (literal(one) || !literal(other)))
        if (!kept) found.push(`${path}: now it may be ${literal(one) ? JSON.stringify(one.lit) : `any ${one.kind}`}`)
      }
    }
    for (const one of olds) {
      // What is heard may come to be narrower; what is said may not.
      if (way === 'send' && anything(news)) continue
      const same = news.filter((other) => other.kind === one.kind)
      if (one.kind === 'unknown') {
        if (way === 'send') found.push(`${path}: not everything is taken any more`)
      } else if (literal(one)) {
        if (!same.some((other) => !literal(other) || other.lit === one.lit)) found.push(`${path}: ${JSON.stringify(one.lit)} is gone`)
      } else if (one.kind === 'object') {
        found.push(...objectKept(one, same, way, path))
      } else {
        const plain = same.filter((other) => !literal(other))
        const tries = plain.map((other) => inside(one, other, way, path))
        if (!plain.length) found.push(`${path}: a ${one.kind} is gone`)
        else found.push(...best(tries))
      }
    }
    if (way === 'receive') {
      for (const one of news.filter((other) => other.kind === 'object')) {
        const known = olds.filter((other) => other.kind === 'object' && alike(other, one, old.types, now.types))
        if (known.length) found.push(...best(known.map((other) => fieldsKept(other, one, way, named(path, other)))))
      }
    }
    return [...new Set(found)]
  }

  const named = (path, variant) => [path, label(variant, old.types)].filter(Boolean).join('.')
  const best = (tries) => tries.reduce((least, one) => (one.length < least.length ? one : least), tries[0] ?? [])

  function inside(one, other, way, path) {
    if (one.items) {
      if (one.items.length !== other.items.length) return [`${path}: it has another length`]
      return one.items.flatMap((item, at) => compare(item, other.items[at], way, `${path}[${at}]`))
    }
    return one.item === undefined ? [] : compare(one.item, other.item, way, `${path}[]`)
  }

  function objectKept(one, news, way, path) {
    const at = named(path, one)
    const candidates = news.filter((other) => alike(one, other, old.types, now.types))
    if (!candidates.length) return [`${at}: it is gone`]
    // Of what is heard, each new shape is looked at against the old ones it may be.
    if (way === 'receive') return []
    return best(candidates.map((other) => fieldsKept(one, other, way, at)))
  }

  function fieldsKept(one, other, way, path) {
    const found = []
    for (const [name, [type, optional]] of Object.entries(one.fields)) {
      const at = `${path}.${name}`
      if (!(name in other.fields)) {
        found.push(`${at}: it is gone`)
        continue
      }
      const [next, may] = other.fields[name]
      if (way === 'send' && optional && !may) found.push(`${at}: it became required`)
      if (way === 'receive' && !optional && may) found.push(`${at}: it may now be left out`)
      found.push(...compare(type, next, way, at))
    }
    if (way === 'send') {
      for (const [name, [, may]] of Object.entries(other.fields)) {
        if (!may && !(name in one.fields)) found.push(`${path}.${name}: it is new and required`)
      }
    }
    return found
  }

  return Object.entries(old.channels).flatMap(([channel, ways]) => {
    const current = now.channels[channel]
    if (!current) return [`${channel}: the channel is gone`]
    return ['send', 'receive'].flatMap((way) => compare(ways[way], current[way], way, `${channel} ${way}`))
  })
}

/** The number a constant of this name has in a source, of TypeScript or of Rust. */
export const constant = (source, name) => Number(new RegExp(`const ${name}(?:: u32)? = (\\d+)`).exec(source)?.[1])

/** The lines of `published/versions`: every version that went out, with its day and contract. */
export function versionsOf(list) {
  const lines = list.split('\n').filter((line) => line.trim() && !line.startsWith('#'))
  return lines.map((line) => {
    const [version, date, contract] = line.trim().split(/\s+/)
    return { version, date, contract: Number(contract) }
  })
}

/**
 * What is wrong with the contract of these sources, given what went out. `shapes` gives the shape
 * that was published of a contract.
 */
export function problems({ read, server, versions, shapes, today }) {
  const protocol = read('protocol')
  const speaks = constant(protocol, 'CONTRACT')
  const least = constant(protocol, 'LEAST_CONTRACT')
  const found = []
  if (speaks !== constant(server, 'SPEAKS') || least !== constant(server, 'LEAST')) {
    found.push('the numbers of the contract of the screen and of the server differ')
  }
  if (!(least >= 1 && least <= speaks)) found.push('the least contract taken is not one that was spoken')
  if (versions.some((one) => one.contract > speaks)) found.push('the contract went back to a lower number')

  const published = [...new Set(versions.map((one) => one.contract))]
  const old = new Date(today)
  old.setMonth(old.getMonth() - MONTHS_TAKEN)
  for (const contract of published.filter((one) => one < least)) {
    const last = versions.filter((one) => one.contract === contract).at(-1)
    if (new Date(last.date) > old) {
      found.push(`contract ${contract} was still published on ${last.date}: it is taken for ${MONTHS_TAKEN} months`)
    }
  }
  const taken = published.filter((one) => one >= least)
  if (taken.length) {
    const current = shapeOf(read)
    for (const contract of taken) {
      found.push(...broken(shapes(contract), current).map((one) => `contract ${contract}, ${one}`))
    }
  }
  return found
}
