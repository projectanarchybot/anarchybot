/** Plays the part of the server for the notes of a meeting: what is heard always makes the same record. */
import type { Meeting, MeetingQuestion, NotingQuestion } from '../protocol'
import { planned, point } from './meetings'

export class DemoNoting {
  #record: Meeting | undefined

  start({ conversationId, title }: Extract<NotingQuestion, { type: 'notingStart' }>): string {
    this.#record = {
      ...planned,
      id: 'anotada',
      conversationId,
      title,
      chair: 'rui',
      noted: true,
      every: 'once',
      at: '',
      bots: [],
      topics: [],
      previous: false,
      startedAt: Date.now(),
    }
    return this.#record.id
  }

  /** Whether a question is about the record made here. */
  has(question: MeetingQuestion): boolean {
    return 'id' in question && question.id === this.#record?.id
  }

  ask(question: MeetingQuestion | NotingQuestion): Meeting {
    const record = this.#record!
    if (question.type === 'notingFinish') {
      this.#record = {
        ...record,
        state: 'ended',
        endedAt: Date.now(),
        summary: 'Combinamos o passeio de sábado e quem leva o quê.',
        points: [point('saida', 'decided', 'Sair às 8 da manhã', ''), point('lanche', 'task', 'Marina: levar o lanche', '')],
      }
    } else if (question.type === 'meetingKeep' || question.type === 'meetingConfirm') {
      this.#record = {
        ...record,
        points: record.points.map((one) =>
          question.type === 'meetingKeep'
            ? one.id === question.point
              ? { ...one, kept: question.kept }
              : one
            : { ...one, confirmed: one.confirmed || (one.kind === 'task' && one.kept) },
        ),
      }
    }
    return this.#record!
  }
}
