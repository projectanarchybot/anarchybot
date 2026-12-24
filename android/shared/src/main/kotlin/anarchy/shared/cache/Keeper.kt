// The server the app is in and the cookie of the entry, under a key that never leaves the Keystore of the device.
package anarchy.shared.cache

import anarchy.shared.link.Server
import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import androidx.core.content.edit
import java.security.GeneralSecurityException
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

private const val ALIAS = "anarchy-entry"
private const val KEYSTORE = "AndroidKeyStore"
private const val SCHEME = "AES/GCM/NoPadding"
private const val TAG_BITS = 128
private const val IV_BYTES = 12

class Keeper(
    context: Context,
) {
    private val kept = context.getSharedPreferences("entry", Context.MODE_PRIVATE)

    fun server(): Server? {
        val origin = kept.getString("origin", null) ?: return null
        val cookie = kept.getString("cookie", null)?.let(::open) ?: return null
        return Server(origin, cookie, kept.getString("print", null))
    }

    fun keep(server: Server) =
        kept.edit {
            putString("origin", server.origin)
            putString("cookie", seal(server.cookie))
            putString("print", server.print)
        }

    fun forget() = kept.edit { clear() }

    private fun key(): SecretKey {
        val store = KeyStore.getInstance(KEYSTORE).apply { load(null) }
        (store.getKey(ALIAS, null) as? SecretKey)?.let { return it }
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE)
        val spec =
            KeyGenParameterSpec
                .Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .build()
        generator.init(spec)
        return generator.generateKey()
    }

    private fun seal(text: String): String {
        val cipher = Cipher.getInstance(SCHEME).apply { init(Cipher.ENCRYPT_MODE, key()) }
        return Base64.encodeToString(cipher.iv + cipher.doFinal(text.encodeToByteArray()), Base64.NO_WRAP)
    }

    /** Nothing when the key is gone, as after a restore: the person comes in again. */
    private fun open(sealed: String): String? =
        try {
            val bytes = Base64.decode(sealed, Base64.NO_WRAP)
            val cipher = Cipher.getInstance(SCHEME)
            cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(TAG_BITS, bytes, 0, IV_BYTES))
            cipher.doFinal(bytes, IV_BYTES, bytes.size - IV_BYTES).decodeToString()
        } catch (_: GeneralSecurityException) {
            null
        }
}
