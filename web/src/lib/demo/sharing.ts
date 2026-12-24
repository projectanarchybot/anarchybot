/** What taking, receiving and learning show in the demo, as the approved drawing has it. */
import type { BotSource, BotsRead, LearnedSkill, ShownBot, ShownSkill } from '../protocol'

/** How much a bot has to take along. */
export const DOWNLOAD = { text: '{\n  "anarchyBots": 1,\n  "bots": []\n}\n', skills: 4, tasks: 3 }

export const LEARNED: LearnedSkill = {
  name: 'Conferir a conta de luz',
  about: 'Confere a conta de luz do mês.',
  steps: ['Entrar na página da luz', 'Comparar com os três últimos meses', 'Avisar se subiu mais de 10%'],
}

const skill = (name: string, about: string): ShownSkill => ({ name, about, text: `${about}\nAvise quando terminar.`, files: [] })

const DORA: ShownBot = {
  name: 'Dora',
  role: 'Casa e compras',
  shape: 'shield',
  color: 'pink',
  way: 'Fala com calma e mostra um exemplo antes de explicar.',
  skills: [
    skill('Tela nova', 'Desenha no padrão do projeto, claro e escuro.'),
    skill('Escrever documentação', 'Frases curtas, com um exemplo que funciona.'),
    skill('Escolher cores', 'Confere o contraste antes de propor.'),
    skill('Revisar uma tela', 'Aponta o que confunde e o que falta.'),
  ],
  routines: ['Olhar as telas novas', 'Resumo da semana', 'Arrumar os desenhos'].map((name, at) => ({
    name,
    when: { kind: 'clock', days: [5], at: `1${at}:00` },
    tasks: ['Diga em três linhas o que mudou.'],
  })),
  automations: [],
}

const HELPER = (name: string, role: string, routines: number): ShownBot => ({
  ...DORA,
  name,
  role,
  shape: 'arch',
  color: 'blue',
  skills: [],
  routines: DORA.routines.slice(0, routines),
})

const NOTHING = { skills: [], memories: '', ignored: [], hidden: false, long: false }

/** A folder of another program has two bots and its memory; a single file has one bot. */
export function bringing(files: BotSource[]): BotsRead {
  if (files.some((file) => file.path.includes('/'))) {
    const memories = Array.from({ length: 38 }, (_, at) => `- Lembrança ${at + 1}`).join('\n')
    return { ...NOTHING, bots: [HELPER('Ajudante da casa', 'Cuida da casa', 2), HELPER('Revisor de textos', 'Revisa o que você escreve', 0)], memories }
  }
  if (files.some((file) => /"anarchyBots"\s*:\s*(?!1\b)\d/.test(file.text))) return { ...NOTHING, problem: 'newer', bots: [] }
  const own = files.flatMap((file) => written(file.text))
  return { ...NOTHING, bots: own.length > 0 ? own : [DORA] }
}

/** The bots a file of ours names, as a ready thing is one; the other files of the demo are empty. */
function written(text: string): ShownBot[] {
  const { bots = [] } = JSON.parse(text) as { bots?: (Pick<ShownBot, 'name' | 'role' | 'shape' | 'color'> & { instructions?: string })[] }
  return bots.map(({ instructions = '', ...bot }) => ({ ...bot, way: instructions, skills: [], routines: [], automations: [] }))
}
