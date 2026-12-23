package dev.dexile.app.net

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import dev.dexile.protocol.PublicKey
import dev.dexile.protocol.Signature
import dev.dexile.protocol.signatureFromDer
import dev.dexile.protocol.toBase64Url
import java.math.BigInteger
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.security.PrivateKey
import java.security.interfaces.ECPublicKey
import java.security.spec.ECGenParameterSpec

/** This phone's identity. The private key stays in Android Keystore. */
object DeviceKey {
    private const val STORE = "AndroidKeyStore"
    private const val ALIAS = "dexile-device"

    private val store by lazy {
        KeyStore.getInstance(STORE).apply {
            load(null)
            if (!containsAlias(ALIAS)) create()
        }
    }

    val publicKey: PublicKey
        @Synchronized get() {
            val point = (store.getCertificate(ALIAS).publicKey as ECPublicKey).w
            return PublicKey((byteArrayOf(4) + fixed(point.affineX) + fixed(point.affineY)).toBase64Url())
        }

    @Synchronized
    fun sign(message: ByteArray): Signature {
        val signer = java.security.Signature.getInstance("SHA256withECDSA")
        signer.initSign(store.getKey(ALIAS, null) as PrivateKey)
        signer.update(message)
        return signatureFromDer(signer.sign())
    }

    private fun create() {
        val spec =
            KeyGenParameterSpec
                .Builder(ALIAS, KeyProperties.PURPOSE_SIGN)
                .setAlgorithmParameterSpec(ECGenParameterSpec("secp256r1"))
                .setDigests(KeyProperties.DIGEST_SHA256)
                .build()
        KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC, STORE).run {
            initialize(spec)
            generateKeyPair()
        }
    }

    private fun fixed(number: BigInteger): ByteArray {
        val bytes = number.toByteArray().dropWhile { it == 0.toByte() }
        return ByteArray(32 - bytes.size) + bytes
    }
}
