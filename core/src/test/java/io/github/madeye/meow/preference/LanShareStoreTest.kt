package io.github.madeye.meow.preference

import java.io.File
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class LanShareStoreTest {

    @get:Rule
    val tmp = TemporaryFolder()

    private fun storeFile(): File = File(tmp.root, "lan_share")

    @Test
    fun `nothing saved means sharing is off`() {
        assertFalse(LanShareStore(storeFile()).load())
    }

    @Test
    fun `a save is visible to a separate instance`() {
        // Stands in for the UI process writing and `:vpn` reading.
        LanShareStore(storeFile()).save(true)

        assertTrue(LanShareStore(storeFile()).load())
    }

    @Test
    fun `switching back off is saved too`() {
        val store = LanShareStore(storeFile())
        store.save(true)
        store.save(false)

        assertFalse(store.load())
        assertFalse(LanShareStore(storeFile()).load())
        assertFalse(File(tmp.root, "lan_share.tmp").exists())
    }

    @Test
    fun `an invalid value means sharing is off`() {
        storeFile().writeText("yes")

        assertFalse(LanShareStore(storeFile()).load())
    }

    @Test
    fun `an empty file means sharing is off`() {
        storeFile().writeText("")

        assertFalse(LanShareStore(storeFile()).load())
    }

    @Test
    fun `an unreadable path means sharing is off`() {
        // A directory reliably fails readText even when tests run as root.
        assertTrue(storeFile().mkdir())

        assertFalse(LanShareStore(storeFile()).load())
    }

    @Test
    fun `removing a saved preference restores off`() {
        LanShareStore(storeFile()).save(true)
        assertTrue(storeFile().delete())

        assertFalse(LanShareStore(storeFile()).load())
    }
}
