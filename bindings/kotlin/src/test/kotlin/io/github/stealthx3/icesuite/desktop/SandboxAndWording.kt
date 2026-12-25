// SPDX-License-Identifier: LGPL-2.1-or-later
package io.github.stealthx3.icesuite.desktop

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** P3 through the binding: IceBreaker's emulator-folder case as a spec, and the shared wording. */
class SandboxAndWording {
    private fun withInfo(info: String, block: (IceSuiteDesktop) -> Unit) {
        val f = File.createTempFile("flatpak-info", ".ini").apply { writeText(info); deleteOnExit() }
        IceSuiteDesktop("""{"env": {}, "home": "/tmp/fake-home/tester", "flatpak_info": "${f.path}", "app_name": "IceBreaker"}""").use(block)
    }

    private fun missing(json: String): List<String> =
        Regex("\"missing\":\\[([^\\]]*)\\]").find(json)?.groupValues?.get(1)
            ?.split(",")?.map { it.trim().trim('"') }?.filter { it.isNotEmpty() }.orEmpty()

    @Test
    fun aRevokedEmulatorFolderShowsItsFlagAndCommand() {
        val info = "[Application]\nname=io.github.stealthx3.icebreaker-client\n[Context]\nfilesystems=~/Emulation;~/.var/app/org.libretro.RetroArch;\n"
        withInfo(info) { d ->
            val r = d.sandboxCheck("""{"name": "emulator_folders", "filesystems": ["~/Emulation", "~/.var/app/org.libretro.RetroArch", "~/.var/app/net.pcsx2.PCSX2"]}""")
            assertEquals(listOf("--filesystem=~/.var/app/net.pcsx2.PCSX2"), missing(r))
            assertTrue(r.contains("\"command\":\"flatpak override --user --filesystem=~/.var/app/net.pcsx2.PCSX2 io.github.stealthx3.icebreaker-client\""), r)
            assertTrue(d.sandboxPermissions().contains("\"sandboxed\":true"))
        }
    }

    @Test
    fun theSharedWordingFillsInTheApp() {
        withInfo("") { d ->
            assertEquals("Add IceBreaker to Steam?", d.message("steam.offer.title"))
            assertEquals(
                "Added to Steam for 2 accounts. Start Steam to see it, with its own artwork, in your library and in the IceSuite collection.",
                d.message("steam.result.added", """{"n": 2}""")
            )
        }
    }
}
