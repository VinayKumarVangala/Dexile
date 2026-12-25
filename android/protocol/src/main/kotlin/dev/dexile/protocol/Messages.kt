package dev.dexile.protocol

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** A message payload that this app may send. */
sealed interface ClientMessage

/** A message payload that the host may send. */
sealed interface HostMessage

/** Largest value that every client can represent exactly. */
private val BYTE_COUNT = 0L..9_007_199_254_740_991L

@Serializable
enum class ClientKind {
    @SerialName("android")
    Android,

    @SerialName("web")
    Web,

    @SerialName("cli")
    Cli,
}

@Serializable
enum class HostOs {
    @SerialName("windows")
    Windows,

    @SerialName("linux")
    Linux,

    @SerialName("macos")
    Macos,
}

@Serializable
enum class CloseReason {
    @SerialName("user")
    User,

    @SerialName("replaced")
    Replaced,

    @SerialName("revoked")
    Revoked,

    @SerialName("timeout")
    Timeout,

    @SerialName("shutdown")
    Shutdown,
}

@Serializable
enum class PairingMethod {
    @SerialName("qr")
    Qr,

    @SerialName("code")
    Code,

    @SerialName("open")
    Open,
}

@Serializable
enum class PointerButton {
    @SerialName("left")
    Left,

    @SerialName("right")
    Right,

    @SerialName("middle")
    Middle,
}

@Serializable
enum class ButtonAction {
    @SerialName("press")
    Press,

    @SerialName("release")
    Release,

    @SerialName("click")
    Click,

    @SerialName("double_click")
    DoubleClick,
}

@Serializable
enum class KeyAction {
    @SerialName("tap")
    Tap,

    @SerialName("press")
    Press,

    @SerialName("release")
    Release,
}

@Serializable
enum class Modifier {
    @SerialName("ctrl")
    Ctrl,

    @SerialName("alt")
    Alt,

    @SerialName("shift")
    Shift,

    @SerialName("meta")
    Meta,
}

@Serializable
enum class ClipboardResult {
    @SerialName("written")
    Written,
}

@Serializable
enum class ConflictPolicy {
    @SerialName("fail")
    Fail,

    @SerialName("rename")
    Rename,

    @SerialName("replace")
    Replace,
}

@Serializable
enum class ErrorCode {
    @SerialName("unsupported_version")
    UnsupportedVersion,

    @SerialName("invalid_message")
    InvalidMessage,

    @SerialName("message_too_large")
    MessageTooLarge,

    @SerialName("rate_limited")
    RateLimited,

    @SerialName("not_authenticated")
    NotAuthenticated,

    @SerialName("permission_denied")
    PermissionDenied,

    @SerialName("session_expired")
    SessionExpired,

    @SerialName("session_busy")
    SessionBusy,

    @SerialName("authentication_failed")
    AuthenticationFailed,

    @SerialName("pairing_not_active")
    PairingNotActive,

    @SerialName("pairing_busy")
    PairingBusy,

    @SerialName("pairing_expired")
    PairingExpired,

    @SerialName("pairing_rejected")
    PairingRejected,

    @SerialName("unsupported_capability")
    UnsupportedCapability,

    @SerialName("input_restricted")
    InputRestricted,

    @SerialName("input_failed")
    InputFailed,

    @SerialName("clipboard_empty")
    ClipboardEmpty,

    @SerialName("clipboard_unsupported_format")
    ClipboardUnsupportedFormat,

    @SerialName("clipboard_too_large")
    ClipboardTooLarge,

    @SerialName("clipboard_unavailable")
    ClipboardUnavailable,

    @SerialName("file_not_found")
    FileNotFound,

    @SerialName("file_conflict")
    FileConflict,

    @SerialName("file_too_large")
    FileTooLarge,

    @SerialName("invalid_file_name")
    InvalidFileName,

    @SerialName("insufficient_space")
    InsufficientSpace,

    @SerialName("transfer_not_found")
    TransferNotFound,

    @SerialName("transfer_interrupted")
    TransferInterrupted,

    @SerialName("internal_error")
    InternalError,
}

@Serializable
data class Hello(
    @SerialName("supported_versions") val supportedVersions: List<StrictLong>,
    @SerialName("client_kind") val clientKind: ClientKind,
    @SerialName("client_name") val clientName: DisplayName,
    @SerialName("client_version") val clientVersion: VersionString,
) : ClientMessage {
    init {
        require(supportedVersions.size in 1..16 && supportedVersions.all { it in 1..65_535 }) { "Value out of range" }
        require(supportedVersions.distinct().size == supportedVersions.size) { "Value out of range" }
    }
}

@Serializable
data class HelloAck(
    val version: StrictLong,
    @SerialName("host_fingerprint") val hostFingerprint: Bytes32,
    val challenge: Bytes32,
) : HostMessage {
    init {
        require(version == PROTOCOL_VERSION) { "Value out of range" }
    }
}

@Serializable
data class SessionStart(
    @SerialName("device_id") val deviceId: OpaqueId,
    val signature: Signature,
) : ClientMessage

@Serializable
data class SessionReady(
    @SerialName("session_id") val sessionId: OpaqueId,
    @SerialName("heartbeat_interval_ms") val heartbeatIntervalMs: StrictLong,
    @SerialName("timeout_ms") val timeoutMs: StrictLong,
) : HostMessage {
    init {
        require(heartbeatIntervalMs in 500..60_000 && timeoutMs in 1_000..180_000) { "Value out of range" }
    }
}

@Serializable
data class Capabilities(
    @SerialName("protocol_version") val protocolVersion: StrictLong,
    val host: HostInfo,
    val flags: CapabilityFlags,
    val limits: Limits,
) : HostMessage {
    init {
        require(protocolVersion == PROTOCOL_VERSION) { "Value out of range" }
    }
}

@Serializable
data class HostInfo(
    val name: DisplayName,
    val os: HostOs,
    val version: VersionString,
)

@Serializable
data class CapabilityFlags(
    @SerialName("input.pointer_move") val inputPointerMove: StrictBoolean,
    @SerialName("input.pointer_buttons") val inputPointerButtons: StrictBoolean,
    @SerialName("input.scroll") val inputScroll: StrictBoolean,
    @SerialName("input.text") val inputText: StrictBoolean,
    @SerialName("input.special_keys") val inputSpecialKeys: StrictBoolean,
    @SerialName("clipboard.read_text") val clipboardReadText: StrictBoolean,
    @SerialName("clipboard.write_text") val clipboardWriteText: StrictBoolean,
    @SerialName("files.upload") val filesUpload: StrictBoolean,
    @SerialName("files.download") val filesDownload: StrictBoolean,
    @SerialName("files.cancel") val filesCancel: StrictBoolean,
    @SerialName("presentation.controls") val presentationControls: StrictBoolean,
    @SerialName("media.controls") val mediaControls: StrictBoolean,
)

@Serializable
data class Limits(
    @SerialName("max_text_chars") val maxTextChars: StrictLong,
    @SerialName("max_clipboard_bytes") val maxClipboardBytes: StrictLong,
    @SerialName("max_file_bytes") val maxFileBytes: StrictLong,
) {
    init {
        require(maxTextChars in 1..4_096 && maxClipboardBytes in 1..262_144) { "Value out of range" }
        require(maxFileBytes in BYTE_COUNT) { "Value out of range" }
    }
}

@Serializable
data object Heartbeat : ClientMessage, HostMessage

@Serializable
data class SessionClose(
    val reason: CloseReason,
) : ClientMessage,
    HostMessage

@Serializable
data object Ack : HostMessage

@Serializable
data class PairingBegin(
    val method: PairingMethod,
    @SerialName("device_name") val deviceName: DisplayName,
    @SerialName("device_public_key") val devicePublicKey: PublicKey,
    val signature: Signature,
    @SerialName("token_proof") val tokenProof: Bytes32? = null,
) : ClientMessage {
    init {
        require((method == PairingMethod.Qr) == (tokenProof != null)) { "Value out of range" }
    }
}

@Serializable
data class PairingCommit(
    val commitment: Bytes32,
) : HostMessage

@Serializable
data class PairingNonce(
    @SerialName("client_nonce") val clientNonce: Bytes32,
) : ClientMessage

@Serializable
data class PairingChallenge(
    @SerialName("host_nonce") val hostNonce: Bytes32,
) : HostMessage

@Serializable
data object PairingApprove : ClientMessage

@Serializable
data class PairingComplete(
    @SerialName("device_id") val deviceId: OpaqueId,
) : HostMessage

@Serializable
data object PairingRevoke : ClientMessage

@Serializable
data class PointerMove(
    val dx: StrictLong,
    val dy: StrictLong,
) : ClientMessage {
    init {
        require(dx in -4_096..4_096 && dy in -4_096..4_096) { "Value out of range" }
    }
}

@Serializable
data class PointerButtonEvent(
    val button: PointerButton,
    val action: ButtonAction,
) : ClientMessage

@Serializable
data class PointerScroll(
    val dx: StrictLong,
    val dy: StrictLong,
) : ClientMessage {
    init {
        require(dx in -1_200..1_200 && dy in -1_200..1_200) { "Value out of range" }
    }
}

@Serializable
data class TypeText(
    val text: KeyboardText,
) : ClientMessage

@Serializable
data class KeyEvent(
    val key: Key,
    val action: KeyAction,
    val modifiers: List<Modifier>,
) : ClientMessage {
    init {
        require(modifiers.distinct().size == modifiers.size) { "Value out of range" }
    }
}

@Serializable
data object ClipboardGetHost : ClientMessage

@Serializable
data class ClipboardHostResult(
    val text: ClipboardText,
) : HostMessage

@Serializable
data object ClipboardListHost : ClientMessage

@Serializable
data class ClipboardHostList(
    val items: List<ClipboardText>,
    val omitted: StrictLong,
    val history: StrictBoolean,
) : HostMessage {
    init {
        require(items.size in 1..50 && omitted in 0..1_000) { "Value out of range" }
        require(items.sumOf { it.value.encodeToByteArray().size } <= ClipboardText.MAX_BYTES) { "Value out of range" }
    }
}

@Serializable
data class ClipboardSetHost(
    val text: ClipboardText,
) : ClientMessage

@Serializable
data class ClipboardStatus(
    val result: ClipboardResult,
) : HostMessage

@Serializable
data object TransferList : ClientMessage

@Serializable
data class OfferedFile(
    @SerialName("file_id") val fileId: OpaqueId,
    val name: FileName,
    val size: StrictLong,
) {
    init {
        require(size in BYTE_COUNT) { "Value out of range" }
    }
}

@Serializable
data class TransferListResult(
    val files: List<OfferedFile>,
) : HostMessage {
    init {
        require(files.size <= 1_000) { "Value out of range" }
    }
}

@Serializable
data class TransferOffer(
    val name: FileName,
    val size: StrictLong,
    val conflict: ConflictPolicy,
) : ClientMessage {
    init {
        require(size in BYTE_COUNT) { "Value out of range" }
    }
}

@Serializable
data class TransferRequest(
    @SerialName("file_id") val fileId: OpaqueId,
) : ClientMessage

@Serializable
data class TransferAccept(
    @SerialName("transfer_id") val transferId: OpaqueId,
    val ticket: Bytes32,
    val name: FileName,
    val size: StrictLong,
) : HostMessage {
    init {
        require(size in BYTE_COUNT) { "Value out of range" }
    }
}

@Serializable
data class TransferProgress(
    @SerialName("transfer_id") val transferId: OpaqueId,
    val bytes: StrictLong,
) : HostMessage {
    init {
        require(bytes in BYTE_COUNT) { "Value out of range" }
    }
}

@Serializable
data class TransferCancel(
    @SerialName("transfer_id") val transferId: OpaqueId,
) : ClientMessage

@Serializable
data class TransferCancelled(
    @SerialName("transfer_id") val transferId: OpaqueId,
) : HostMessage

@Serializable
data class TransferComplete(
    @SerialName("transfer_id") val transferId: OpaqueId,
    val bytes: StrictLong,
) : HostMessage {
    init {
        require(bytes in BYTE_COUNT) { "Value out of range" }
    }
}

@Serializable
data class ErrorReply(
    val code: ErrorCode,
    val message: String,
    val retryable: StrictBoolean,
    @SerialName("transfer_id") val transferId: OpaqueId? = null,
) : HostMessage {
    init {
        require(message.codePointCount(0, message.length) in 1..512) { "Value out of range" }
    }
}
