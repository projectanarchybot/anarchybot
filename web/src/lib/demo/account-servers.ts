import type { AccountServer, AccountServers, MoveTarget, Question, ServerInvite, ServerMove } from '../protocol'

type Asked = Extract<Question, { type: 'accountServers' | 'moveTarget' | 'moveTo' | 'moveBack' | 'serverInvite' }>

const HOUR = 3_600_000
const BYTES = 1_800_000_000

/** The other servers of a made-up account, and a move to one, which goes on each time it is looked at. */
export class DemoAccountServers {
  #servers: AccountServer[]
  #move?: ServerMove
  #listed: boolean

  constructor(listed: boolean) {
    this.#listed = listed
    const server = (label: string, online: boolean): AccountServer => {
      const name = `${label.toLowerCase()}-marina.exemplo.com`
      return { name, label, address: `https://${name}`, online, seenAt: Date.now() - (online ? 0 : 2 * HOUR), version: '0.9.0' }
    }
    this.#servers = listed ? [server('Loja', true), server('Estudio', true), server('Reserva', false)] : []
  }

  respond(question: Asked): AccountServers | MoveTarget | ServerInvite {
    switch (question.type) {
      case 'accountServers':
        this.#goOn()
        return this.#told()
      case 'moveTarget': {
        // The second one is already in use.
        const empty = question.server !== this.#servers[1]?.name
        return { empty, free: 60_000_000_000, bytes: BYTES, ...(!empty && { problem: 'notEmpty' as const }) }
      }
      case 'moveTo': {
        const label = this.#servers.find((one) => one.name === question.server)?.label ?? question.server
        this.#move = { name: question.server, label, phase: 'sending', bytes: BYTES, sent: BYTES * 0.4 }
        return this.#told()
      }
      case 'moveBack':
        this.#move = undefined
        return this.#told()
      case 'serverInvite':
        return { line: 'curl -fsSL https://exemplo.com/install-server.sh | sudo sh -s -- --server --join ABCD-1234 --yes', minutes: 10 }
    }
  }

  #goOn(): void {
    const phase = this.#move?.phase
    if (this.#move && phase === 'sending') this.#move = { ...this.#move, phase: 'starting', sent: BYTES }
    else if (this.#move && phase === 'starting') this.#move = { ...this.#move, phase: 'moved' }
  }

  #told(): AccountServers {
    return { listed: this.#listed, servers: this.#servers, moving: this.#move }
  }
}
