/** A bot that waits for the person at a proof of being human. */
import type { Workspace } from '../protocol'

export const asProving: Pick<Workspace, 'requests'> = {
  requests: [
    {
      conversationId: 'pix',
      projectId: 'agenda',
      title: 'Pix cobrado em dobro',
      messageId: 'pix-2',
      agentId: 'nina',
      at: Date.now(),
      approval: { id: 'proof', kind: 'handover', target: 'loja-da-ana.exemplo', reason: 'Mark the box', expiresAt: Date.now() + 40 * 60_000, proof: true },
    },
  ],
}
