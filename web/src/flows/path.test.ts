import { expect, test } from 'vitest'
import type { FlowRun, PathStep } from '../lib/protocol'
import { layOut } from './layout'
import { addStep, addWay, choicesOf, columnsOf, removeStep, removeWay, spelled, swapSteps, written } from './path'

const step = (task: string, more: Partial<PathStep> = {}): PathStep => ({ agentId: 'nina', task, wait: false, ...more })
const line = [step('um'), step('dois'), step('três')]
const fork = spelled([step('um', { ways: [{ to: 1, if: 'a' }, { to: 2, if: 'b' }] }), step('dois', { ways: [{ to: 3 }] }), step('três'), step('fim')])
const tasks = (steps: PathStep[]) => steps.map((one) => one.task)
const targets = (steps: { ways: { to: number }[] }[]) => steps.map((one) => one.ways.map((way) => way.to))

test('a line says nothing of its ways', () => {
  expect(written(spelled(line))).toEqual(line)
})

test('ways meet after all of them', () => {
  expect(columnsOf(fork)).toEqual([0, 1, 1, 2])
  const { spots } = layOut(fork)
  expect(spots[1]!.x).toBe(spots[2]!.x)
  expect(spots[3]!.x).toBeGreaterThan(spots[2]!.x)
})

test('a step is added between one and where it led', () => {
  const added = addStep(spelled(line), 0, step('meio'))
  expect(tasks(added)).toEqual(['um', 'meio', 'dois', 'três'])
  expect(targets(added)).toEqual([[1], [2], [3], []])
})

test('a way more goes to a new step that meets the others again', () => {
  const added = addWay(spelled(line), 0, step('outro'))
  expect(tasks(added)).toEqual(['um', 'dois', 'outro', 'três'])
  expect(targets(added)).toEqual([[1, 2], [3], [3], []])
})

test('taking a step out leaves whoever led to it leading where it did', () => {
  expect(targets(removeStep(spelled(line), 1))).toEqual([[1], []])
  const removed = removeStep(fork, 1)
  expect(removed[0]!.ways).toEqual([{ to: 2, if: 'a' }, { to: 1, if: 'b' }])
  expect(targets(removed)).toEqual([[2, 1], [2], []])
})

test('a way taken out takes what only it led to', () => {
  const removed = removeWay(fork, 0, 1)
  expect(tasks(removed)).toEqual(['um', 'dois', 'fim'])
  expect(targets(removed)).toEqual([[1], [2], []])
})

test('steps change places and the ways stay', () => {
  const swapped = swapSteps(spelled(line), 0, 2)
  expect(tasks(swapped)).toEqual(['três', 'dois', 'um'])
  expect(targets(swapped)).toEqual([[1], [2], []])
})

test('the person chooses at a step of theirs, and where a bot did not say', () => {
  const run = (more: Partial<FlowRun['steps'][number]>, waiting = true): FlowRun => ({
    id: 'r',
    flowId: 'f',
    conversationId: 'c',
    name: 'f',
    state: 'running',
    step: 0,
    waiting,
    steps: [{ agentId: 'nina', task: 'um', wait: true, state: 'waiting', ways: fork[0]!.ways, ...more }],
  })
  expect(choicesOf(run({ agentId: undefined }))).toHaveLength(2)
  expect(choicesOf(run({ tookMs: 10 }))).toHaveLength(2)
  // Asked before it begins: there is nothing to choose yet.
  expect(choicesOf(run({}))).toEqual([])
  expect(choicesOf(run({ agentId: undefined }, false))).toEqual([])
})
