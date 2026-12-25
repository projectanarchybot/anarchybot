/** What the menu and the conversations of a phone both ask for after the first screen. */
import { lazy } from '../lib/lazy'

/** The movement behind each bot: nothing of the first screen waits for it. */
export const botShadow = lazy(() => import('./BotShadow.svelte'))
/** The person at the foot of the menu, with their photo and the wave that moves around it. */
export const myFace = lazy(() => import('./MyFace.svelte'))
/** The scenes of the background: no page word is in them, so nothing waits for them. */
export const backdrop = () => import('../scene/Backdrop.svelte')
// Only for who turned the advanced mode on.
export const projectMenu = lazy(() => import('../projects/ProjectMenu.svelte'))
export const spendCard = lazy(() => import('../ui/SpendCard.svelte'))
