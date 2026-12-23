package dev.dexile.app

import android.app.Application
import android.content.ClipData
import android.content.ClipboardManager
import android.net.Uri
import android.os.Build
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.dexile.app.net.DeviceKey
import dev.dexile.app.net.Endpoint
import dev.dexile.app.net.FastWifi
import dev.dexile.app.net.FileTransfer
import dev.dexile.app.net.FileTransfers
import dev.dexile.app.net.FoundHost
import dev.dexile.app.net.HostConnection
import dev.dexile.app.net.HostRefused
import dev.dexile.app.net.HostStore
import dev.dexile.app.net.HostUnreachable
import dev.dexile.app.net.IdentityChanged
import dev.dexile.app.net.LocalFile
import dev.dexile.app.net.TouchpadSettings
import dev.dexile.app.net.TrustedHost
import dev.dexile.app.net.discoverOnEveryNetwork
import dev.dexile.app.net.wifiNetworks
import dev.dexile.protocol.Ack
import dev.dexile.protocol.Binding
import dev.dexile.protocol.ButtonAction
import dev.dexile.protocol.Bytes32
import dev.dexile.protocol.Capabilities
import dev.dexile.protocol.ClientMessage
import dev.dexile.protocol.ClipboardHostList
import dev.dexile.protocol.ClipboardListHost
import dev.dexile.protocol.ClipboardSetHost
import dev.dexile.protocol.ClipboardStatus
import dev.dexile.protocol.ClipboardText
import dev.dexile.protocol.CloseReason
import dev.dexile.protocol.ConflictPolicy
import dev.dexile.protocol.DisplayName
import dev.dexile.protocol.ErrorCode
import dev.dexile.protocol.ErrorReply
import dev.dexile.protocol.Heartbeat
import dev.dexile.protocol.Key
import dev.dexile.protocol.KeyAction
import dev.dexile.protocol.KeyEvent
import dev.dexile.protocol.KeyboardText
import dev.dexile.protocol.Modifier
import dev.dexile.protocol.OfferedFile
import dev.dexile.protocol.PairingApprove
import dev.dexile.protocol.PairingBegin
import dev.dexile.protocol.PairingChallenge
import dev.dexile.protocol.PairingCommit
import dev.dexile.protocol.PairingComplete
import dev.dexile.protocol.PairingLink
import dev.dexile.protocol.PairingMethod
import dev.dexile.protocol.PairingNonce
import dev.dexile.protocol.PairingRevoke
import dev.dexile.protocol.PointerButton
import dev.dexile.protocol.PointerButtonEvent
import dev.dexile.protocol.PointerMove
import dev.dexile.protocol.PointerScroll
import dev.dexile.protocol.ProtocolException
import dev.dexile.protocol.SessionClose
import dev.dexile.protocol.SessionReady
import dev.dexile.protocol.SessionStart
import dev.dexile.protocol.TransferList
import dev.dexile.protocol.TransferListResult
import dev.dexile.protocol.TypeText
import dev.dexile.protocol.VersionString
import dev.dexile.protocol.commitmentMatches
import dev.dexile.protocol.confirmationCode
import dev.dexile.protocol.isLocalAddress
import dev.dexile.protocol.randomBytes32
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.Job
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.IOException
import java.security.GeneralSecurityException

sealed interface Link {
    data object Disconnected : Link

    data class Connecting(
        val name: String,
    ) : Link

    /** The user compares [code] with the computer's screen. */
    data class Comparing(
        val name: String,
        val code: String,
        val approved: Boolean = false,
    ) : Link

    data class Connected(
        val host: TrustedHost,
        val capabilities: Capabilities,
    ) : Link
}

/** Text from the computer's clipboard, newest first. */
data class PcClipboard(
    val items: List<String>,
    val omitted: Int,
    val hasHistory: Boolean,
    val receivedAt: Long,
)

class MainViewModel(
    application: Application,
) : AndroidViewModel(application) {
    private val store = HostStore(application)
    private val clipboard = application.getSystemService(ClipboardManager::class.java)
    private val deviceName =
        DisplayName(
            Build.MODEL
                .filter { it >= ' ' }
                .take(64)
                .ifBlank { "Android phone" },
        )
    private val appVersion =
        VersionString(
            application.packageManager.getPackageInfo(application.packageName, 0).versionName ?: "0",
        )

    private val linkState = MutableStateFlow<Link>(Link.Disconnected)
    private val hostState = MutableStateFlow(store.hosts)
    private val messageState = MutableStateFlow<String?>(null)
    private val touchpadState = MutableStateFlow(store.touchpad)
    private val pcClipboardState = MutableStateFlow<PcClipboard?>(null)
    private val offeredState = MutableStateFlow<List<OfferedFile>?>(null)
    private val heldState = MutableStateFlow(false)
    private val conflictState = MutableStateFlow<Conflict?>(null)
    private val fastWifi = FastWifi(application)
    private val liveTypingState = MutableStateFlow(store.liveTyping)
    private val autoConnectState = MutableStateFlow(store.autoConnect)
    private val filesState = MutableStateFlow<FileTransfers?>(null)

    class Conflict(
        val name: String,
        val answer: CompletableDeferred<ConflictPolicy?>,
    )

    val link: StateFlow<Link> = linkState.asStateFlow()
    val hosts: StateFlow<List<TrustedHost>> = hostState.asStateFlow()

    /** A short message for the user, until it is dismissed. */
    val message: StateFlow<String?> = messageState.asStateFlow()
    val touchpad: StateFlow<TouchpadSettings> = touchpadState.asStateFlow()
    val pcClipboard: StateFlow<PcClipboard?> = pcClipboardState.asStateFlow()

    /** Files offered by the computer, or null before the first request. */
    val offered: StateFlow<List<OfferedFile>?> = offeredState.asStateFlow()

    /** Whether the left button is held for dragging. */
    val holding: StateFlow<Boolean> = heldState.asStateFlow()
    val conflict: StateFlow<Conflict?> = conflictState.asStateFlow()

    /** Computers found on the network. Searching stops while nobody is watching. */
    val found: StateFlow<List<FoundHost>> =
        discoverOnEveryNetwork(application)
            .stateIn(viewModelScope, SharingStarted.WhileSubscribed(), emptyList())

    val onWifi: StateFlow<Boolean> =
        wifiNetworks(application)
            .map { it != null }
            .stateIn(viewModelScope, SharingStarted.WhileSubscribed(), false)
    val autoConnect: StateFlow<Boolean> = autoConnectState.asStateFlow()
    val liveTyping: StateFlow<Boolean> = liveTypingState.asStateFlow()

    /** What live typing put on the computer since its cursor last moved. */
    var line by mutableStateOf("")
        private set

    @OptIn(ExperimentalCoroutinesApi::class)
    val transfers: StateFlow<List<FileTransfer>> =
        filesState
            .flatMapLatest { it?.transfers ?: flowOf(emptyList()) }
            .stateIn(viewModelScope, SharingStarted.Eagerly, emptyList())

    private var connection: HostConnection? = null
    private var work: Job? = null
    private var approval: CompletableDeferred<Unit>? = null

    /** Whether Alt is held to move through windows. */
    private var switching = false

    /** Whether a known computer may be connected without a tap. */
    private var autoReady = true

    fun dismissMessage() {
        messageState.value = null
    }

    fun show(text: String) {
        messageState.value = text
    }

    // Connecting and pairing

    fun connect(host: TrustedHost) =
        begin(host.name) {
            // The address may have changed since the last session. The key has not.
            val current = found.value.firstOrNull(host::matches)
            val endpoint = current?.endpoint ?: host.endpoint
            try {
                runSession(host.copy(address = endpoint.address, port = endpoint.port))
            } catch (error: HostRefused) {
                // The computer proved its identity, so it really has removed this phone.
                if (error.code != ErrorCode.AuthenticationFailed) throw error
                drop(host)
                if (current?.open != true) throw error
                pairOpenly(endpoint, host.name, host.fingerprint)
            } catch (error: SessionEnded) {
                if (error.reason == CloseReason.Revoked) drop(host)
                throw error
            }
        }

    fun connect(host: FoundHost) {
        val trusted = hosts.value.firstOrNull { it.matches(host) }
        when {
            trusted != null -> connect(trusted)
            host.open -> begin(host.name) { pairOpenly(host.endpoint, host.name) }
            else -> begin(host.name) { pairWithCode(host.endpoint, host.name) }
        }
    }

    /** Connects to a known computer once, unless the user ended the last session. */
    fun connectAutomatically(found: List<FoundHost>) {
        if (!autoReady || !autoConnectState.value || linkState.value != Link.Disconnected) return
        val host = hosts.value.lastOrNull { known -> found.any(known::matches) } ?: return
        autoReady = false
        connect(host)
    }

    fun setAutoConnect(on: Boolean) {
        autoConnectState.value = on
        store.autoConnect = on
    }

    fun connectManually(
        address: String,
        port: String,
    ) {
        val number = port.trim().toIntOrNull()
        val ip = address.trim()
        when {
            !isLocalAddress(ip) -> {
                show("Enter the address shown on the computer, such as 192.168.1.20.")
            }

            number == null || number !in 1..65_535 -> {
                show("Enter a port from 1 to 65535.")
            }

            else -> {
                val endpoint = Endpoint(ip, number)
                val trusted = hosts.value.firstOrNull { it.endpoint == endpoint }
                if (trusted != null) connect(trusted) else begin(ip) { pairTyped(endpoint) }
            }
        }
    }

    fun pairWithQr(text: String) {
        val link = PairingLink.parse(text)
        if (link == null) {
            show("This is not a DEXILE pairing code.")
            return
        }
        begin("computer") {
            val (connection, endpoint) = openAny(link)
            val begin = startPairing(connection, PairingMethod.Qr, link.token)
            val complete = use(connection) { it.request<PairingComplete>(begin, PAIRING_MILLIS) }
            finishPairing(link.fingerprint, complete, endpoint, "Computer")
        }
    }

    /** Tries each address of the computer. Only the one with the scanned key is accepted. */
    private suspend fun openAny(link: PairingLink): Pair<HostConnection, Endpoint> {
        var problem: IOException = HostUnreachable(null)
        for (address in link.addresses) {
            val endpoint = Endpoint(address, link.port)
            try {
                return open(endpoint, link.fingerprint) to endpoint
            } catch (error: IOException) {
                problem = error
            }
        }
        throw problem
    }

    private suspend fun pairWithCode(
        endpoint: Endpoint,
        name: String,
    ) {
        val connection = open(endpoint, expected = null)
        val fingerprint = connection.hello.hostFingerprint
        val key = DeviceKey.publicKey
        val complete =
            use(connection) {
                val begin = startPairing(it, PairingMethod.Code, token = null)
                val commitment = it.request<PairingCommit>(begin).commitment
                val nonce = randomBytes32()
                val hostNonce = it.request<PairingChallenge>(PairingNonce(nonce)).hostNonce
                if (!commitmentMatches(commitment, fingerprint, key, hostNonce)) {
                    throw IdentityChanged()
                }

                val approved = CompletableDeferred<Unit>()
                approval = approved
                linkState.value = Link.Comparing(name, confirmationCode(fingerprint, key, nonce, hostNonce))
                coroutineScope {
                    // Stop waiting if the computer closes the connection first.
                    val watcher =
                        launch {
                            failWhenClosed(it)
                        }
                    approved.await()
                    watcher.cancel()
                }
                it.request<PairingComplete>(PairingApprove, PAIRING_MILLIS)
            }
        finishPairing(fingerprint, complete, endpoint, name)
    }

    /** Pairs without a code or approval, which works only while the computer allows it. */
    private suspend fun pairOpenly(
        endpoint: Endpoint,
        name: String,
        expected: Bytes32? = null,
    ) {
        val connection = open(endpoint, expected)
        val reply =
            use(connection) {
                it.request<PairingComplete>(startPairing(it, PairingMethod.Open, token = null))
            }
        finishPairing(connection.hello.hostFingerprint, reply, endpoint, name)
    }

    /** An address that the user typed says nothing about how the computer pairs. */
    private suspend fun pairTyped(endpoint: Endpoint) {
        try {
            pairWithCode(endpoint, endpoint.address)
        } catch (error: HostRefused) {
            if (error.code != ErrorCode.PairingNotActive) throw error
            pairOpenly(endpoint, endpoint.address)
        }
    }

    private suspend fun failWhenClosed(connection: HostConnection) {
        for (event in connection.events) {
            if (event is ErrorReply) throw HostRefused(event.code, event.message)
        }
        throw HostUnreachable(null)
    }

    fun approveCode() {
        val comparing = linkState.value as? Link.Comparing ?: return
        linkState.value = comparing.copy(approved = true)
        approval?.complete(Unit)
    }

    private suspend fun startPairing(
        connection: HostConnection,
        method: PairingMethod,
        token: Bytes32?,
    ): PairingBegin {
        val key = DeviceKey.publicKey
        val binding = binding(connection)
        val signature = withContext(Dispatchers.Default) { DeviceKey.sign(binding.pairingMessage(key)) }
        return PairingBegin(method, deviceName, key, signature, token?.let { binding.tokenProof(it, key) })
    }

    private suspend fun finishPairing(
        fingerprint: Bytes32,
        reply: PairingComplete,
        endpoint: Endpoint,
        name: String,
    ) {
        val host = TrustedHost(fingerprint, reply.deviceId, name, endpoint.address, endpoint.port)
        remember(host)
        runSession(host)
    }

    private suspend fun runSession(host: TrustedHost) {
        linkState.value = Link.Connecting(host.name)
        val connection = open(host.endpoint, host.fingerprint)
        use(connection) {
            val signature =
                withContext(Dispatchers.Default) {
                    DeviceKey.sign(binding(it).sessionMessage(host.deviceId))
                }
            val ready = it.request<SessionReady>(SessionStart(host.deviceId, signature))
            val capabilities = it.events.receiveCatching().getOrNull() as? Capabilities ?: throw HostUnreachable(null)
            val named = host.copy(name = capabilities.host.name.value)
            remember(named)
            coroutineScope {
                this@MainViewModel.connection = it
                fastWifi.start()
                val content = getApplication<Application>().contentResolver
                filesState.value = FileTransfers(it, this, content, ::askConflict)
                linkState.value = Link.Connected(named, capabilities)
                autoReady = true
                val heartbeat =
                    launch {
                        while (true) {
                            try {
                                it.request<Heartbeat>(Heartbeat, ready.timeoutMs)
                            } catch (_: HostUnreachable) {
                                throw SessionEnded(null)
                            }
                            delay(ready.heartbeatIntervalMs)
                        }
                    }
                val reason = receiveEvents(it)
                heartbeat.cancel()
                throw SessionEnded(reason)
            }
        }
    }

    private suspend fun receiveEvents(connection: HostConnection): CloseReason? {
        for (event in connection.events) {
            when (event) {
                is SessionClose -> return event.reason
                is ErrorReply -> if (event.transferId == null) show(event.message)
                else -> Unit
            }
        }
        return null
    }

    private class SessionEnded(
        val reason: CloseReason?,
    ) : IOException()

    private suspend fun open(
        endpoint: Endpoint,
        expected: Bytes32?,
    ) = withContext(Dispatchers.Default) { HostConnection.open(endpoint, expected, deviceName, appVersion) }

    private suspend fun <T> use(
        connection: HostConnection,
        work: suspend (HostConnection) -> T,
    ): T =
        try {
            work(connection)
        } finally {
            connection.close()
        }

    private fun binding(connection: HostConnection) =
        Binding(connection.hello.hostFingerprint, connection.hello.challenge)

    private fun begin(
        name: String,
        block: suspend () -> Unit,
    ) {
        if (linkState.value != Link.Disconnected) return
        dismissMessage()
        linkState.value = Link.Connecting(name)
        work =
            viewModelScope.launch {
                try {
                    block()
                } catch (error: CancellationException) {
                    throw error
                } catch (error: IOException) {
                    // Reconnect only after losing the connection, not after someone ended it.
                    if (error is SessionEnded && error.reason != null) autoReady = false
                    explain(error)?.let(::show)
                } catch (error: ProtocolException) {
                    show(error.message ?: "The computer sent an invalid reply.")
                } catch (_: GeneralSecurityException) {
                    show("Android could not use this phone's security key.")
                } finally {
                    endSession()
                }
            }
    }

    private fun explain(error: IOException): String? =
        when (error) {
            is SessionEnded -> {
                when (error.reason) {
                    CloseReason.User -> "The computer ended the session."
                    CloseReason.Replaced -> null
                    CloseReason.Revoked -> "This phone was removed on the computer. Pair again to connect."
                    CloseReason.Shutdown -> "DEXILE Host was closed on the computer."
                    CloseReason.Timeout, null -> "The connection was lost."
                }
            }

            is IdentityChanged -> {
                "This computer's identity has changed, so DEXILE did not connect. If you reinstalled DEXILE Host, " +
                    "forget this computer and pair again. Otherwise another device may be pretending to be it."
            }

            is HostRefused -> {
                error.message
            }

            else -> {
                "The computer did not answer. Check that DEXILE Host is open, both devices are on the same network, " +
                    "and the firewall allows DEXILE Host."
            }
        }

    private fun endSession() {
        connection = null
        fastWifi.stop()
        approval = null
        filesState.value = null
        pcClipboardState.value = null
        offeredState.value = null
        heldState.value = false
        switching = false
        endLine()
        conflictState.value?.answer?.complete(null)
        conflictState.value = null
        linkState.value = Link.Disconnected
    }

    fun disconnect() {
        autoReady = false
        connection?.send(SessionClose(CloseReason.User))
        work?.cancel()
    }

    private fun remember(host: TrustedHost) {
        saveHosts(hosts.value.filter { it.fingerprint != host.fingerprint } + host)
    }

    private fun drop(host: TrustedHost) {
        saveHosts(hosts.value.filter { it.fingerprint != host.fingerprint })
    }

    private fun saveHosts(hosts: List<TrustedHost>) {
        store.hosts = hosts
        hostState.value = hosts
    }

    /** Forgets a computer. If it is connected, it forgets this phone too. */
    fun forget(host: TrustedHost) {
        drop(host)
        val connected = (linkState.value as? Link.Connected)?.host
        if (connected?.fingerprint == host.fingerprint) {
            request { it.request<Ack>(PairingRevoke) }.invokeOnCompletion { work?.cancel() }
        }
    }

    // Input

    fun gesture(gesture: Gesture) {
        when (gesture) {
            is Gesture.Move -> {
                connection?.sendIfIdle(PointerMove(gesture.dx.toLong(), gesture.dy.toLong()))
            }

            is Gesture.Scroll -> {
                connection?.sendIfIdle(PointerScroll(gesture.dx.toLong(), gesture.dy.toLong()))
            }

            is Gesture.Click -> {
                click(gesture.button)
            }

            // While the Hold button is on, a tap only lets go.
            Gesture.Press -> {
                if (!heldState.value) click(PointerButton.Left, ButtonAction.Press)
            }

            Gesture.Release -> {
                if (heldState.value) hold(false) else click(PointerButton.Left, ButtonAction.Release)
            }

            is Gesture.SwitchWindow -> {
                if (!switching) ask(KeyEvent(Key("alt"), KeyAction.Press, emptyList()))
                switching = true
                key("tab", if (gesture.forward) emptyList() else listOf(Modifier.Shift))
            }

            Gesture.SwitchEnd -> {
                switching = false
                ask(KeyEvent(Key("alt"), KeyAction.Release, emptyList()))
            }

            is Gesture.Swipe -> {
                swipe(gesture)
            }

            Gesture.FourFingerTap -> {
                key("a", listOf(Modifier.Meta))
            }
        }
    }

    /** The same actions as on a Windows touchpad where it has them. */
    private fun swipe(swipe: Gesture.Swipe) {
        when (swipe.direction) {
            Direction.Up -> key(if (swipe.fingers == 3) "tab" else "arrow_up", listOf(Modifier.Meta))

            Direction.Down -> key(if (swipe.fingers == 3) "d" else "arrow_down", listOf(Modifier.Meta))

            // The desktops follow the fingers.
            Direction.Left -> key("arrow_right", listOf(Modifier.Ctrl, Modifier.Meta))

            Direction.Right -> key("arrow_left", listOf(Modifier.Ctrl, Modifier.Meta))
        }
    }

    fun click(
        button: PointerButton,
        action: ButtonAction = ButtonAction.Click,
    ) {
        endLine()
        ask(PointerButtonEvent(button, action))
    }

    fun hold(on: Boolean) {
        heldState.value = on
        click(PointerButton.Left, if (on) ButtonAction.Press else ButtonAction.Release)
    }

    fun key(
        name: String,
        modifiers: List<Modifier> = emptyList(),
    ) {
        if (name == "backspace" && modifiers.isEmpty() && line.isNotEmpty()) {
            typeLive(line.substring(0, line.offsetByCodePoints(line.length, -1)))
            return
        }
        endLine()
        ask(KeyEvent(Key(name), KeyAction.Tap, modifiers))
    }

    /** Makes the end of the computer's text match [text]. Also follows corrections by the phone's keyboard. */
    fun typeLive(text: String) {
        val clean = typeable(text)
        val edit = TypingEdit.between(line, clean)
        val backspace = KeyEvent(Key("backspace"), KeyAction.Tap, emptyList())
        val messages = List(edit.backspaces) { backspace } + parts(edit.text)
        // A finished line is out of reach, because Enter may have sent it.
        line = clean.substringAfterLast('\n')
        if (messages.isEmpty()) return
        request {
            coroutineScope {
                // All are sent in order before the first reply arrives.
                for (message in messages) launch { it.request<Ack>(message) }
            }
        }
    }

    /** The computer's cursor may have moved, so later changes must not delete what is there. */
    private fun endLine() {
        line = ""
    }

    fun setLiveTyping(on: Boolean) {
        endLine()
        liveTypingState.value = on
        store.liveTyping = on
    }

    private fun typeable(text: String) =
        text.replace("\r\n", "\n").filter { it == '\n' || it == '\t' || !it.isISOControl() }

    /** Splits text into protocol-sized messages. */
    private fun parts(text: String): List<ClientMessage> {
        val parts = mutableListOf<ClientMessage>()
        var start = 0
        while (start < text.length) {
            val count = minOf(MAX_TEXT, text.codePointCount(start, text.length))
            val end = text.offsetByCodePoints(start, count)
            parts += TypeText(KeyboardText(text.substring(start, end)))
            start = end
        }
        return parts
    }

    /** Sends text. [onSent] runs only if the computer accepted all of it. */
    fun type(
        text: String,
        onSent: () -> Unit,
    ) {
        val parts = parts(typeable(text))
        if (parts.isEmpty()) return
        request {
            for (part in parts) it.request<Ack>(part)
            onSent()
        }
    }

    private fun ask(message: ClientMessage) {
        request { it.request<Ack>(message) }
    }

    /** Runs a request and shows any problem to the user. */
    private fun request(block: suspend (HostConnection) -> Unit): Job {
        val current = connection ?: return Job().apply { complete() }
        return viewModelScope.launch {
            try {
                block(current)
            } catch (error: HostRefused) {
                show(error.message ?: "The computer refused the request.")
            } catch (_: IOException) {
                // The session reports a lost connection itself.
                if (connection === current) show("The computer did not reply in time.")
            } catch (error: ProtocolException) {
                show(error.message ?: "The computer sent an invalid reply.")
            }
        }
    }

    fun setTouchpad(settings: TouchpadSettings) {
        touchpadState.value = settings
        store.touchpad = settings
    }

    // Clipboard, only ever after a tap

    fun getPcClipboard() {
        request {
            val list = it.request<ClipboardHostList>(ClipboardListHost)
            pcClipboardState.value =
                PcClipboard(
                    list.items.map { item -> item.value },
                    list.omitted.toInt(),
                    list.history,
                    System.currentTimeMillis(),
                )
        }
    }

    fun clearPcClipboard() {
        pcClipboardState.value = null
    }

    fun copyToPhone(text: String) {
        clipboard.setPrimaryClip(ClipData.newPlainText("DEXILE", text))
        // Android 13 and later show their own confirmation.
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) show("Copied to the phone clipboard.")
    }

    fun sendPhoneClipboard() {
        val clip = clipboard.primaryClip
        val text =
            clip
                ?.takeIf { it.itemCount > 0 }
                ?.getItemAt(0)
                ?.text
                ?.toString()
        if (text.isNullOrEmpty()) {
            show("The phone clipboard does not contain text.")
            return
        }
        val value =
            try {
                ClipboardText(text)
            } catch (_: IllegalArgumentException) {
                show("The clipboard text is too large to send.")
                return
            }
        request {
            it.request<ClipboardStatus>(ClipboardSetHost(value))
            show("Sent to the PC clipboard.")
        }
    }

    // Files

    fun refreshFiles() {
        request { offeredState.value = it.request<TransferListResult>(TransferList).files }
    }

    fun upload(uris: List<Uri>) {
        val files = filesState.value ?: return
        val limit = (linkState.value as? Link.Connected)?.capabilities?.limits?.maxFileBytes ?: return
        viewModelScope.launch {
            for (uri in uris) {
                val file: LocalFile? = files.describe(uri)
                when {
                    file == null -> show("Android did not give the size of a file, so it was not sent.")
                    file.size > limit -> show("${file.name} is larger than the computer allows.")
                    else -> files.upload(file)
                }
            }
        }
    }

    fun download(
        file: OfferedFile,
        target: Uri,
    ) {
        filesState.value?.download(file, target)
    }

    fun cancelTransfer(id: Long) {
        filesState.value?.cancel(id)
    }

    fun clearFinishedTransfers() {
        filesState.value?.clearFinished()
    }

    private suspend fun askConflict(name: String): ConflictPolicy? {
        val answer = CompletableDeferred<ConflictPolicy?>()
        conflictState.value = Conflict(name, answer)
        try {
            return answer.await()
        } finally {
            conflictState.value = null
        }
    }

    override fun onCleared() {
        connection?.close()
    }

    private companion object {
        /** Long enough for the user to compare codes, matching the host's limit. */
        const val PAIRING_MILLIS = 125_000L
        const val MAX_TEXT = 4_096
    }
}
