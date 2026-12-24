// The files of the person and of the bots, as the page of files reads them (crates/server/src/shelf.rs).
package anarchy.shared.contract

import kotlinx.serialization.Serializable

@Serializable
data class ChangedBy(
    val person: String? = null,
    val agent: String? = null,
)

@Serializable
data class FileEntry(
    val id: String,
    /** As it was given, with its ending. */
    val name: String,
    val extension: String = "",
    val kind: String = "",
    val bytes: Long = 0,
    /** When it was last changed, or given. */
    val at: Long = 0,
    val pages: Int? = null,
    /** Absent for a document. */
    val conversationId: String? = null,
    /** The bot that made or changed it, or the one of its conversation. */
    val agentId: String? = null,
    val made: Boolean = false,
    val changedBy: ChangedBy? = null,
    val folder: String? = null,
)

@Serializable
data class FileFolder(
    val id: String,
    val name: String,
    val parent: String? = null,
    val count: Int = 0,
)

/** `total` counts every file the person sees, whatever was asked. */
@Serializable
data class FileList(
    val folders: List<FileFolder> = emptyList(),
    val total: Int = 0,
    val files: List<FileEntry> = emptyList(),
)

@Serializable
data class ShelfChange(
    val seq: Long,
    val at: Long = 0,
    val person: String? = null,
    val agent: String? = null,
    val cell: String? = null,
    val before: String = "",
    val after: String = "",
)
