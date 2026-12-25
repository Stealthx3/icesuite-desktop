// SPDX-License-Identifier: LGPL-2.1-or-later
package io.github.stealthx3.icesuite.desktop

import com.sun.jna.Library
import com.sun.jna.Native
import com.sun.jna.NativeLong
import com.sun.jna.Pointer
import com.sun.jna.ptr.IntByReference

/** The C ABI, one to one (include/icesuite_desktop.h). Use [IceSuiteDesktop] instead. */
@Suppress("FunctionName")
interface IsdNative : Library {
    fun isd_abi_version(): Int
    fun isd_version(): String
    fun isd_last_error(): String
    fun isd_string_free(s: Pointer?)
    fun isd_context_new(optionsJson: String?): Pointer?
    fun isd_context_free(ctx: Pointer?)
    fun isd_context_info(ctx: Pointer?): Pointer?
    fun isd_steam_status(ctx: Pointer?): Pointer?
    fun isd_steam_add(ctx: Pointer?, requestJson: String?): Pointer?
    fun isd_steam_refresh_art(ctx: Pointer?, requestJson: String?): Pointer?
    fun isd_steam_remove(ctx: Pointer?, requestJson: String?): Pointer?
    fun isd_steam_decline_offer(ctx: Pointer?): Int
    fun isd_sandbox_permissions(ctx: Pointer?): Pointer?
    fun isd_sandbox_check(ctx: Pointer?, feature: String?): Pointer?
    fun isd_message(ctx: Pointer?, key: String?, argsJson: String?): Pointer?
    fun isd_session_kind(ctx: Pointer?): Int
    fun isd_session_fullscreen(ctx: Pointer?, appSetting: Int, override: Int): Int
    fun isd_session_override_from_args(argv: Array<String>?, argc: NativeLong): Int
    fun isd_session_info(ctx: Pointer?, appSetting: Int, override: Int): Pointer?
    fun isd_session_spawn_options(ctx: Pointer?): Pointer?
    fun isd_windows_tag_start(ctx: Pointer?, requestJson: String?): Pointer?
    fun isd_windows_tag_active(tag: Pointer?): Int
    fun isd_windows_tag_count(tag: Pointer?): Int
    fun isd_windows_tag_stop(tag: Pointer?)
    fun isd_launch_plan(ctx: Pointer?, requestJson: String?): Pointer?
    fun isd_launch_start(ctx: Pointer?, requestJson: String?): Pointer?
    fun isd_process_pid(p: Pointer?): Long
    fun isd_process_wait(p: Pointer?, timeoutMs: Int, exitCode: IntByReference?): Int
    fun isd_process_terminate(p: Pointer?): Int
    fun isd_process_free(p: Pointer?)

    companion object {
        /** Loads `libicesuite_desktop.so` from `jna.library.path` or the system's library path. */
        val INSTANCE: IsdNative by lazy {
            Native.load("icesuite_desktop", IsdNative::class.java, mapOf(Library.OPTION_STRING_ENCODING to "UTF-8"))
        }
    }
}

/** A call the library refused; the message is the library's `isd_last_error`. */
class IsdException(message: String) : RuntimeException(message)

/**
 * An app's context. Results are JSON text, as docs/API.md describes. Close it when done (or use `use {}`).
 * Safe to share between threads.
 */
class IceSuiteDesktop(optionsJson: String? = null) : AutoCloseable {
    private val lib = IsdNative.INSTANCE
    private var ctx: Pointer? = lib.isd_context_new(optionsJson) ?: throw IsdException(lib.isd_last_error())

    /** What the library is and sees: `isd`, `version`, `abi`, `app_id`, `sandbox`, `modules`. */
    fun info(): String = take(lib.isd_context_info(live()))

    /**
     * Steam's state for this app: `steam`, `added`, `offer` (make the first-run offer now), `art_update`,
     * `installs`, and commands to show (`flatpak_steam_command`, `steam_access_command`). Reads only.
     */
    fun steamStatus(): String = take(lib.isd_steam_status(live()))

    /**
     * Adds the shortcut and its art. Pass [steamClosed] = true only after the user confirmed Steam is quit;
     * otherwise nothing is written and `outcome` is `steam_may_be_running`.
     */
    fun steamAdd(steamClosed: Boolean, user: String? = null): String =
        take(lib.isd_steam_add(live(), request(steamClosed, user)))

    /** Copies new art for an existing shortcut. Call it only after the user agreed. */
    fun steamRefreshArt(user: String? = null): String = take(lib.isd_steam_refresh_art(live(), request(false, user)))

    /** Removes the shortcut and its art; [steamClosed] as for [steamAdd]. */
    fun steamRemove(steamClosed: Boolean, user: String? = null): String =
        take(lib.isd_steam_remove(live(), request(steamClosed, user)))

    /** Remembers "Not now" for the first-run offer. */
    fun steamDeclineOffer() {
        if (lib.isd_steam_decline_offer(live()) != 0) throw IsdException(lib.isd_last_error())
    }

    /** Where the app runs. */
    enum class SessionKind { DESKTOP, GAME_MODE, GAMESCOPE_NESTED, STEAM_LAUNCHED }

    /** Where the app runs: Game Mode, nested Gamescope, launched by Steam, or a plain desktop. */
    fun sessionKind(): SessionKind {
        val k = lib.isd_session_kind(live())
        return SessionKind.entries.getOrNull(k) ?: throw IsdException(lib.isd_last_error())
    }

    /** Whether to open full screen: always under Gamescope, else [override] when given, else [setting]. */
    fun sessionFullscreen(setting: Boolean, override: Boolean?): Boolean =
        lib.isd_session_fullscreen(live(), if (setting) 1 else 0, tri(override)) == 1

    /** The session as JSON: `kind`, `gamescope`, `steam_launched`, `steam_app_id`, `fullscreen`. */
    fun sessionInfo(setting: Boolean = false, override: Boolean? = null): String =
        take(lib.isd_session_info(live(), if (setting) 1 else 0, tri(override)))

    /** The `flatpak-spawn --host` options for the app's display and Steam session. */
    fun sessionSpawnOptions(): List<String> = stringArray(take(lib.isd_session_spawn_options(live())), "options")

    /** Starts tagging new top-level windows for Gamescope; see [WindowTag]. */
    fun windowsTagStart(requestJson: String? = null): WindowTag =
        WindowTag(lib, lib.isd_windows_tag_start(live(), requestJson) ?: throw IsdException(lib.isd_last_error()))

    /** The command a launch would run, as JSON (`argv`, `cwd`, `via`), without running it. */
    fun launchPlan(requestJson: String): String = take(lib.isd_launch_plan(live(), requestJson))

    /** Starts a host program; `requestJson`: `{"argv": [...], "cwd": ..., "flatpak": ..., "log": ...}`. */
    fun launchStart(requestJson: String): HostProcess =
        HostProcess(lib, lib.isd_launch_start(live(), requestJson) ?: throw IsdException(lib.isd_last_error()))

    /** The permissions in force and every built-in feature's check, as JSON. */
    fun sandboxPermissions(): String = take(lib.isd_sandbox_permissions(live()))

    /**
     * One feature's check as JSON (`granted`, `missing`, `command`). [feature] is a built-in name (`steam`,
     * `host_launch`, `controllers`, …) or a JSON spec (`{"name": …, "filesystems": [...], …}`).
     */
    fun sandboxCheck(feature: String): String = take(lib.isd_sandbox_check(live(), feature))

    /** A message from the shared wording, filled in; [argsJson]: `{"app", "n", "command", "feature"}`. */
    fun message(key: String, argsJson: String? = null): String = take(lib.isd_message(live(), key, argsJson))

    override fun close() {
        lib.isd_context_free(ctx)
        ctx = null
    }

    private fun live(): Pointer = ctx ?: throw IllegalStateException("closed")

    /** Copies a `char *` result and frees it; NULL becomes the library's error. */
    private fun take(p: Pointer?): String {
        if (p == null) throw IsdException(lib.isd_last_error())
        try {
            return p.getString(0, "UTF-8")
        } finally {
            lib.isd_string_free(p)
        }
    }

    private fun tri(b: Boolean?): Int = when (b) { null -> UNSET; true -> 1; false -> 0 }

    private fun request(steamClosed: Boolean, user: String?): String {
        val u = user?.let { ", \"user\": \"" + it.filter { c -> c.isDigit() } + "\"" } ?: ""
        return "{\"steam_closed\": $steamClosed$u}"
    }

    companion object {
        private const val UNSET = -1

        /** The full-screen override in an app's command line: `--fullscreen` true, `--windowed` false, else null. */
        fun overrideFromArgs(args: Array<String>): Boolean? =
            when (IsdNative.INSTANCE.isd_session_override_from_args(args, NativeLong(args.size.toLong()))) {
                1 -> true
                0 -> false
                else -> null
            }

        /** Reads the string array [key] from a result object (the library's JSON is plain and ours). */
        internal fun stringArray(json: String, key: String): List<String> {
            val start = json.indexOf("\"$key\":[").takeIf { it >= 0 } ?: return emptyList()
            val out = mutableListOf<String>()
            var i = start + key.length + 4
            val sb = StringBuilder()
            while (i < json.length && json[i] != ']') {
                if (json[i] == '"') {
                    i++
                    sb.setLength(0)
                    while (json[i] != '"') {
                        if (json[i] == '\\') {
                            i++
                            when (json[i]) {
                                'n' -> sb.append('\n'); 't' -> sb.append('\t'); 'r' -> sb.append('\r')
                                'b' -> sb.append('\b'); 'f' -> sb.append('\u000c')
                                'u' -> { sb.append(json.substring(i + 1, i + 5).toInt(16).toChar()); i += 4 }
                                else -> sb.append(json[i])
                            }
                        } else sb.append(json[i])
                        i++
                    }
                    out += sb.toString()
                }
                i++
            }
            return out
        }

        /** The library's release version. */
        val version: String get() = IsdNative.INSTANCE.isd_version()

        /** The ABI version the library was built with. */
        val abiVersion: Int get() = IsdNative.INSTANCE.isd_abi_version()
    }
}

/** Tags new top-level windows with the app's Steam app ID while open. Close it when the launch ends. */
class WindowTag internal constructor(private val lib: IsdNative, private var tag: Pointer?) : AutoCloseable {
    /** Whether it is tagging (false outside Gamescope or without an app ID). */
    val active: Boolean get() = lib.isd_windows_tag_active(tag) == 1

    /** How many windows it has tagged. */
    val count: Int get() = lib.isd_windows_tag_count(tag)

    override fun close() {
        lib.isd_windows_tag_stop(tag)
        tag = null
    }
}

/** A host program the library started. Closing the handle doesn't stop the program. */
class HostProcess internal constructor(private val lib: IsdNative, private var p: Pointer?) : AutoCloseable {
    /** The process ID (of `flatpak-spawn` inside a sandbox). */
    val pid: Long get() = lib.isd_process_pid(p)

    /** The exit status once it has exited (waiting up to [timeoutMs]), else null. */
    fun waitFor(timeoutMs: Int = 0): Int? {
        val code = IntByReference()
        return if (lib.isd_process_wait(p, timeoutMs, code) == 1) code.value else null
    }

    /** Asks the program to stop. */
    fun terminate(): Boolean = lib.isd_process_terminate(p) == 1

    override fun close() {
        lib.isd_process_free(p)
        p = null
    }
}
