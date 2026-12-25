package dev.dexile.app.net

import android.content.ContentResolver
import android.net.Uri
import android.provider.OpenableColumns
import dev.dexile.protocol.ConflictPolicy
import dev.dexile.protocol.ErrorCode
import dev.dexile.protocol.FileName
import dev.dexile.protocol.HostMessage
import dev.dexile.protocol.OfferedFile
import dev.dexile.protocol.TransferAccept
import dev.dexile.protocol.TransferCancel
import dev.dexile.protocol.TransferOffer
import dev.dexile.protocol.TransferRequest
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import okhttp3.Call
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.Request
import okhttp3.RequestBody
import okio.BufferedSink
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream

enum class TransferStatus { Waiting, Running, Done, Failed, Cancelled }

data class FileTransfer(
    val id: Long,
    val name: String,
    val size: Long,
    val toComputer: Boolean,
    val done: Long = 0,
    val bytesPerSecond: Long = 0,
    val status: TransferStatus = TransferStatus.Waiting,
    val problem: String? = null,
) {
    val isActive get() = status == TransferStatus.Waiting || status == TransferStatus.Running
}

data class LocalFile(
    val uri: Uri,
    val name: String,
    val size: Long,
)

/** Moves files one at a time over a pinned connection, without loading them into memory. */
class FileTransfers(
    private val connection: HostConnection,
    private val scope: CoroutineScope,
    private val content: ContentResolver,
    private val askConflict: suspend (name: String) -> ConflictPolicy?,
) {
    private val state = MutableStateFlow(emptyList<FileTransfer>())
    private val jobs = mutableMapOf<Long, Job>()
    private val turn = Mutex()
    private var nextId = 0L

    val transfers: StateFlow<List<FileTransfer>> = state.asStateFlow()

    /** Reads name and size from the system picker. Returns null if the size is unknown. */
    suspend fun describe(uri: Uri): LocalFile? =
        withContext(Dispatchers.IO) {
            content.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)?.use {
                if (!it.moveToFirst() || it.isNull(0) ||
                    it.isNull(1)
                ) {
                    null
                } else {
                    LocalFile(uri, it.getString(0), it.getLong(1))
                }
            }
        }

    fun upload(file: LocalFile) =
        start(FileTransfer(++nextId, file.name, file.size, toComputer = true)) { id ->
            val name =
                try {
                    FileName(file.name)
                } catch (_: IllegalArgumentException) {
                    throw IOException("The computer cannot use this file name.")
                }
            val offer = TransferOffer(name, file.size, ConflictPolicy.Fail)
            val accept =
                try {
                    connection.request<TransferAccept>(offer)
                } catch (error: HostRefused) {
                    if (error.code != ErrorCode.FileConflict) throw error
                    val choice = askConflict(file.name) ?: throw CancellationException("Skipped")
                    connection.request<TransferAccept>(offer.copy(conflict = choice))
                }
            change(id) { it.copy(name = accept.name.value) }
            val body =
                object : RequestBody() {
                    override fun contentType() = "application/octet-stream".toMediaType()

                    override fun contentLength() = file.size

                    // A ticket works once, so the request must never be repeated.
                    override fun isOneShot() = true

                    override fun writeTo(sink: BufferedSink) {
                        val input = content.openInputStream(file.uri) ?: throw IOException("The file cannot be opened.")
                        input.use { copy(id, it, sink.outputStream(), file.size) }
                    }
                }
            execute(accept, request(accept).put(body).build()) { }
        }

    fun download(
        file: OfferedFile,
        target: Uri,
    ) = start(FileTransfer(++nextId, file.name.value, file.size, toComputer = false)) { id ->
        try {
            val accept = connection.request<TransferAccept>(TransferRequest(file.fileId))
            change(id) { it.copy(size = accept.size) }
            execute(accept, request(accept).get().build()) { input ->
                val output =
                    content.openOutputStream(target, "wt") ?: throw IOException("The file cannot be saved.")
                output.use { copy(id, input, it, accept.size) }
            }
        } catch (error: Throwable) {
            // An incomplete file must not look like a complete one.
            withContext(NonCancellable + Dispatchers.IO) { delete(target) }
            throw error
        }
    }

    fun cancel(id: Long) {
        jobs[id]?.cancel()
    }

    fun clearFinished() = state.update { list -> list.filter { it.isActive } }

    private fun start(
        transfer: FileTransfer,
        work: suspend (Long) -> Unit,
    ) {
        state.update { it + transfer }
        val id = transfer.id
        jobs[id] =
            scope.launch {
                val (status, problem) =
                    try {
                        turn.withLock {
                            change(id) { it.copy(status = TransferStatus.Running) }
                            work(id)
                        }
                        TransferStatus.Done to null
                    } catch (_: CancellationException) {
                        TransferStatus.Cancelled to null
                    } catch (error: HostRefused) {
                        TransferStatus.Failed to error.message
                    } catch (_: IOException) {
                        if (isActive) {
                            TransferStatus.Failed to "The transfer was interrupted."
                        } else {
                            TransferStatus.Cancelled to null
                        }
                    } catch (_: SecurityException) {
                        TransferStatus.Failed to "Android did not allow access to this file."
                    }
                change(id) { it.copy(status = status, problem = problem, bytesPerSecond = 0) }
                jobs.remove(id)
            }
    }

    private fun request(accept: TransferAccept) =
        Request
            .Builder()
            .url("https://${connection.endpoint}/v1/transfers/${accept.transferId.value}")
            .header("Authorization", "Dexile-Ticket ${accept.ticket.value}")

    private suspend fun execute(
        accept: TransferAccept,
        request: Request,
        read: (InputStream) -> Unit,
    ) {
        val call: Call = connection.http.newCall(request)
        try {
            coroutineScope {
                // Blocking network calls ignore coroutine cancellation, so pass it on.
                val watcher =
                    launch(start = CoroutineStart.UNDISPATCHED) {
                        try {
                            awaitCancellation()
                        } finally {
                            call.cancel()
                        }
                    }
                withContext(Dispatchers.IO) {
                    call.execute().use { response ->
                        if (!response.isSuccessful) throw IOException("The computer refused the transfer.")
                        read(response.body.byteStream())
                    }
                }
                watcher.cancel()
            }
        } catch (error: Throwable) {
            call.cancel()
            withContext(NonCancellable) { tellHostToCancel(accept) }
            throw error
        }
    }

    private suspend fun tellHostToCancel(accept: TransferAccept) {
        try {
            connection.request<HostMessage>(TransferCancel(accept.transferId), timeoutMillis = 2_000)
        } catch (_: IOException) {
            // The transfer or the whole session has already ended on the host.
        }
    }

    private fun copy(
        id: Long,
        input: InputStream,
        output: OutputStream,
        size: Long,
    ) {
        val buffer = ByteArray(64 * 1024)
        val started = System.nanoTime()
        var reported = started
        var done = 0L
        while (true) {
            val count = input.read(buffer)
            if (count < 0) break
            output.write(buffer, 0, count)
            done += count
            val now = System.nanoTime()
            if (now - reported > 200_000_000 || done == size) {
                reported = now
                val speed = done * 1_000_000_000 / (now - started).coerceAtLeast(1)
                change(id) { it.copy(done = done, bytesPerSecond = speed) }
            }
        }
        output.flush()
        if (done != size) throw IOException("The file has changed or is incomplete.")
    }

    private fun delete(target: Uri) {
        try {
            android.provider.DocumentsContract.deleteDocument(content, target)
        } catch (_: Exception) {
            // Some storage providers do not support deletion. The transfer is still shown as failed.
        }
    }

    private fun change(
        id: Long,
        edit: (FileTransfer) -> FileTransfer,
    ) = state.update { list -> list.map { if (it.id == id) edit(it) else it } }
}
