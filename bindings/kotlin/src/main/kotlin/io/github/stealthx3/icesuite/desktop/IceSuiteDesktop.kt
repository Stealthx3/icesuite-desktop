// SPDX-License-Identifier: LGPL-2.1-or-later
package io.github.stealthx3.icesuite.desktop

import com.sun.jna.Library
import com.sun.jna.Native
import com.sun.jna.Pointer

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

    private fun request(steamClosed: Boolean, user: String?): String {
        val u = user?.let { ", \"user\": \"" + it.filter { c -> c.isDigit() } + "\"" } ?: ""
        return "{\"steam_closed\": $steamClosed$u}"
    }

    companion object {
        /** The library's release version. */
        val version: String get() = IsdNative.INSTANCE.isd_version()

        /** The ABI version the library was built with. */
        val abiVersion: Int get() = IsdNative.INSTANCE.isd_abi_version()
    }
}
