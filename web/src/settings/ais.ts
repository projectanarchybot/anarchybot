/** OpenRouter and DeepSeek, which the screens know by name: nobody types their address. */
export const AIS = [
  { id: 'openrouter', name: 'OpenRouter', keys: 'https://openrouter.ai/settings/keys', yes: true },
  { id: 'deepseek', name: 'DeepSeek', keys: 'https://platform.deepseek.com/api_keys', yes: false },
] as const

export type Ai = (typeof AIS)[number]

export const isAi = (id: string): boolean => AIS.some((one) => one.id === id)
