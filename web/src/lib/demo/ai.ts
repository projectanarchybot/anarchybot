/** OpenRouter, DeepSeek and MiniMax as the made-up computer answers them. */
import type { AiModel, AiQuestion, AiReport, ProviderInfo, Settings } from '../protocol'
import { replaced } from './settings'

/** A key the made-up services refuse. */
const REFUSED = 'errada'

const ADDRESSES: Record<string, Pick<ProviderInfo, 'name' | 'address' | 'models'>> = {
  openrouter: { name: 'OpenRouter', address: 'https://openrouter.ai/api/v1', models: ['openrouter/auto'] },
  deepseek: { name: 'DeepSeek', address: 'https://api.deepseek.com', models: ['deepseek-flash'] },
  minimax: { name: 'MiniMax', address: 'https://api.minimax.io/v1', models: ['MiniMax-M4'] },
}

/** As many as a real list has, so that the screen is seen with them. */
const MODELS: AiModel[] = [
  { id: 'openrouter/auto', name: 'OpenRouter: Auto' },
  { id: 'deepseek-flash', name: 'DeepSeek: Flash', input: 0.3, output: 1.2 },
  ...Array.from({ length: 300 }, (_, index): AiModel => {
    const name = `Exemplo: modelo ${index + 1}`
    return index % 10 === 0 ? { id: `exemplo/gratis-${index}`, name, input: 0, output: 0, free: true } : { id: `exemplo/modelo-${index}`, name, input: 3, output: 15 }
  }),
]

export function askedAi(settings: Settings, question: AiQuestion): { settings: Settings; report: AiReport } {
  const kept = settings.providers.find((one) => one.id === question.id)
  switch (question.type) {
    case 'enterAi':
      return { settings, report: { url: 'https://openrouter.ai/auth?callback_url=demo' } }
    case 'aiModels':
      return { settings, report: { models: MODELS } }
    case 'aiBalance':
      // MiniMax says no balance.
      return { settings, report: question.id === 'minimax' ? {} : { balance: { amount: 7.5, currency: 'USD' } } }
    case 'linkAi': {
      const { id, key, models } = question
      const service = ADDRESSES[id]
      if (!service || key === REFUSED) return { settings, report: { problem: 'key' } }
      const linked = { id, ...service, models: models ?? kept?.models ?? service.models, keyEnd: key?.slice(-4) ?? kept?.keyEnd }
      return { settings: { ...settings, providers: replaced(settings.providers, linked) }, report: {} }
    }
  }
}
