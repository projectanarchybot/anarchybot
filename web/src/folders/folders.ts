import type { ConversationFolder, Workspace } from '../lib/protocol'

/** The folders of a project: of the tab's, unless another is asked for. */
export const foldersOf = ({ folders, project }: Workspace, projectId = project?.id): ConversationFolder[] =>
  (folders ?? []).filter((folder) => folder.projectId === projectId)

/** The conversations in a folder, or without one the loose ones. */
export const keptIn = ({ conversations }: Workspace, folderId?: string) =>
  conversations.filter((conversation) => conversation.folderId === folderId)
