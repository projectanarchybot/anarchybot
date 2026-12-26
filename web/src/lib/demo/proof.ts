/** A bot that waits for the person at a proof of being human. */
import type { Approval, Workspace } from '../protocol'
import { conversations } from './data'

const proof: Approval = { id: 'proof', kind: 'handover', target: 'loja-da-ana.exemplo', reason: 'Mark the box', expiresAt: Date.now() + 40 * 60_000, proof: true }

/** The conversation where its card is. */
export const provingConversations = conversations.map((one) =>
  one.id !== 'pix' ? one : { ...one, messages: one.messages.map((message) => (message.id === 'pix-2' ? { ...message, approval: proof } : message)) },
)

export const asProving: Pick<Workspace, 'requests'> = {
  requests: [
    {
      conversationId: 'pix',
      projectId: 'agenda',
      title: 'Pix cobrado em dobro',
      messageId: 'pix-2',
      agentId: 'nina',
      at: Date.now(),
      approval: proof,
    },
  ],
}
