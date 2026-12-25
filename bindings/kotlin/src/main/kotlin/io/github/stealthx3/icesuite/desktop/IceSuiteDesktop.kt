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

    companion object {
        /** The library's release version. */
        val version: String get() = IsdNative.INSTANCE.isd_version()

        /** The ABI version the library was built with. */
        val abiVersion: Int get() = IsdNative.INSTANCE.isd_abi_version()
    }
}
