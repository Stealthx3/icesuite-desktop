// SPDX-License-Identifier: LGPL-2.1-or-later
// IceSuite Hello (Compose), from icesuite-release's samples/windows-compose (MIT). `--selftest <file>` as there;
// `--steam …` makes icesuite-desktop's Steam calls as an app does and prints the library's answer.
import androidx.compose.material.Text
import androidx.compose.ui.window.Window
import androidx.compose.ui.window.application
import io.github.stealthx3.icesuite.desktop.IceSuiteDesktop
import io.github.stealthx3.icesuite.desktop.IsdException
import java.io.File
import kotlin.system.exitProcess

const val VERSION = "0.1.0"
const val APP_ID = "org.example.IceSuiteHelloCompose"

fun steamMode(args: Array<String>): Int {
    val op = args.getOrNull(args.indexOf("--steam") + 1)
    val closed = "--steam-closed" in args
    val dir = System.getenv("ICESUITE_HELLO_STEAM_DIR")
        ?: File(System.getProperty("compose.application.resources.dir") ?: ".", "steam").path
    val config = File(dir, "steam-shortcut.json").absolutePath.replace("\\", "\\\\").replace("\"", "\\\"")
    val options = """{"app_id": "$APP_ID", "app_name": "IceSuite Hello (Compose)", "steam_config": "$config"}"""
    return try {
        IceSuiteDesktop(options).use { d ->
            val out = when (op) {
                "status" -> d.steamStatus()
                "add" -> d.steamAdd(steamClosed = closed)
                "refresh" -> d.steamRefreshArt()
                "remove" -> d.steamRemove(steamClosed = closed)
                "decline" -> { d.steamDeclineOffer(); """{"offer_declined":true}""" }
                else -> { System.err.println("usage: IceSuiteHelloCompose --steam status|add|refresh|remove|decline [--steam-closed]"); return 2 }
            }
            println(out)
            // An app would show this in a dialog; the sample prints the shared wording for it.
            if (out.contains("\"outcome\":\"steam_may_be_running\"")) System.err.println(d.message("steam.quit_first.body"))
            0
        }
    } catch (e: IsdException) {
        System.err.println("icesuite-desktop: ${e.message}")
        1
    }
}

fun main(args: Array<String>) {
    if ("--steam" in args) exitProcess(steamMode(args))
    val i = args.indexOf("--selftest")
    if (i >= 0 && i + 1 < args.size) {
        File(args[i + 1]).writeText("ok $VERSION ${System.getProperty("java.version")}\n")
        return
    }
    application {
        Window(onCloseRequest = ::exitApplication, title = "IceSuite Hello (Compose)") {
            Text("IceSuite Hello (Compose) $VERSION")
        }
    }
}
