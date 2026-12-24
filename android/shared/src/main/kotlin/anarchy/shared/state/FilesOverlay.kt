// The files with what the person moved and named, and that still waits to be sent, already in it.
package anarchy.shared.state

import anarchy.shared.contract.FileFolder
import anarchy.shared.contract.FileList

fun FileList.after(writes: List<Write>): FileList =
    writes.fold(this) { list, write ->
        val fields = write.command.fields
        val id = fields.words("id")
        when (write.command.type) {
            "moveFile" -> {
                val file = fields.words("fileId")
                list.copy(files = list.files.map { if (it.id == file) it.copy(folder = fields.words("folderId")) else it })
            }
            "removeFileFolder" -> list.copy(folders = list.folders.filterNot { it.id == id })
            "putFileFolder" -> {
                val name = fields.words("name")
                if (id == null || name == null) return@fold list
                val known = list.folders.any { it.id == id }
                val folders =
                    if (known) {
                        list.folders.map { if (it.id == id) it.copy(name = name) else it }
                    } else {
                        list.folders + FileFolder(id, name, fields.words("parent"))
                    }
                list.copy(folders = folders)
            }
            else -> list
        }
    }
