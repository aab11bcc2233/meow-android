package io.github.madeye.meow.preference

import io.github.madeye.meow.Core
import java.io.File
import java.io.IOException

/**
 * Settings' "LAN sharing" switch, replayed into every engine start. On,
 * the engine additionally listens for SOCKS5/HTTP on `0.0.0.0:2080` so
 * other devices on the Wi-Fi can proxy through the phone. Default off:
 * only an explicitly saved on value opens the listener; missing,
 * unreadable or invalid state stays off, so importing a profile can
 * never share the node by itself.
 *
 * Same constraint as [BuiltinDnsStore]: the UI process writes and `:vpn`
 * reads, so it is a one-line file read fresh on every start rather than
 * SharedPreferences, which `:vpn` would only ever read once.
 */
class LanShareStore(private val file: File) {

    fun load(): Boolean =
        try {
            file.readText() == ON
        } catch (_: Exception) {
            // IOException for a missing/gone file; the wide catch keeps an
            // undeclared RuntimeException from aborting MeowInstance.start
            // in :vpn — a lost switch restores the off default.
            false
        }

    fun save(enabled: Boolean) {
        val tmp = File(file.path + ".tmp")
        try {
            tmp.writeText(if (enabled) ON else OFF)
            if (!tmp.renameTo(file)) throw IOException("cannot replace $file")
        } finally {
            tmp.delete()
        }
    }

    companion object {
        private const val ON = "on"
        private const val OFF = "off"

        val default: LanShareStore by lazy {
            LanShareStore(File(Core.deviceStorage.noBackupFilesDir, "lan_share"))
        }
    }
}
