/** A conversation with what a bot prepares for the server, each card at one moment of its life. */
import type { Adjustment, Conversation, Message } from '../protocol'
import { at } from './data'

const card = (id: string, what: string, name?: string, after?: string): Adjustment => ({ id, setting: `server:${what}`, name, after, undone: false })

const said = (id: string, minute: number, text: string, adjustment: Adjustment): Message => ({ id, agentId: 'nina', at: at(9, minute), text, adjustments: [adjustment] })

export const servingConversation: Conversation = {
  id: 'servidor',
  title: 'O servidor',
  agentIds: ['nina'],
  hasOlder: false,
  activities: [],
  messages: [
    { id: 'servir-1', at: at(9, 0), text: 'atualiza o servidor' },
    said('servir-2', 0, 'A ação está preparada. Confirme no cartão.', card('servir-atualizar', 'update', '1.4.1')),
    { id: 'servir-3', at: at(9, 1), text: 'preciso converter um vídeo' },
    said('servir-4', 1, 'Para isso falta um programa.', card('servir-instalar', 'install', 'video|78000000')),
    { id: 'servir-5', at: at(9, 2), text: 'faz uma cópia' },
    said('servir-6', 2, 'Cópia solicitada.', card('servir-copia', 'copy_now', undefined, 'done')),
    { id: 'servir-7', at: at(9, 3), text: 'reinicia a máquina' },
    said('servir-8', 3, 'A ação está preparada.', card('servir-maquina', 'vps_restart', 'casa.exemplo')),
  ],
}
