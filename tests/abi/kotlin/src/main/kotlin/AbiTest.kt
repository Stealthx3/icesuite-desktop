// SPDX-License-Identifier: LGPL-2.1-or-later
// P0 gate, Kotlin side: the same calls and output lines as tests/abi/abi_test.cpp, through the binding.
import io.github.stealthx3.icesuite.desktop.IceSuiteDesktop
import io.github.stealthx3.icesuite.desktop.IsdException
import io.github.stealthx3.icesuite.desktop.IsdNative
import kotlin.system.exitProcess

const val OPTIONS = """{"app_id": "io.github.stealthx3.example", "env": {}, "flatpak_info": "/nonexistent/flatpak-info"}"""

fun main() {
    println("version ${IceSuiteDesktop.version}")
    println("abi ${IceSuiteDesktop.abiVersion}")
    val info = IceSuiteDesktop(OPTIONS).use { it.info() }
    println("info $info")
    try {
        IceSuiteDesktop("""{"app_idd": 1}""").close()
        println("bad options accepted: ")
    } catch (e: IsdException) {
        println("bad options refused: ${e.message}")
    }
    val lib = IsdNative.INSTANCE
    val none = lib.isd_context_info(null)
    println("null context ${if (none == null) "refused" else "accepted"}: ${lib.isd_last_error()}")
    lib.isd_string_free(none)
    // P1: the steam calls on a fake Steam root (scripts/gate-abi.sh sets ISD_ABI_STEAM_OPTIONS).
    System.getenv("ISD_ABI_STEAM_OPTIONS")?.let { opts ->
        IceSuiteDesktop(opts).use { d ->
            println("status ${d.steamStatus()}")
            println("add-unconfirmed ${d.steamAdd(steamClosed = false)}")
            println("add ${d.steamAdd(steamClosed = true)}")
            println("status-added ${d.steamStatus()}")
            println("refresh ${d.steamRefreshArt()}")
            println("remove ${d.steamRemove(steamClosed = true)}")
            d.steamDeclineOffer()
            println("decline 0")
            println("status-declined ${d.steamStatus()}")
        }
    }
    exitProcess(0)
}
