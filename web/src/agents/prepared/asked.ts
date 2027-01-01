/** What a window that asks something of a bot, in a project, is opened with. */
export type AskedOfBot = { agentId: string; name: string; projectId: string; onclose: () => void }
