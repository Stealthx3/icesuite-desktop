// SPDX-License-Identifier: LGPL-2.1-or-later
// The Kotlin (JVM) binding for IceCaps (libicecaps.so.1: AudioCaps, DisplayCaps and InputCaps in one library),
// for IceBreaker 2.0. Shape proposed by the IceCaps session (25 Dec 2026) and agreed with the coordinator;
// reviewed and completed here. Written against IceCaps c563e35 (include/icecaps.h, IceCaps 0.1.0, ABI 1).
//
// Same pattern as IsdNative / IceSuiteDesktop: a JNA interface one to one with the C calls, and classes that own
// the handles and return the libraries' JSON as text (no JSON library here; IceBreaker parses with org.json).
// Scope: every icecaps_* call, and the read calls on the three parts (endpoints, devices, findings, can_play,
// can_show, best_mode, the InputCaps report). No watches yet: they deliver on library threads, and IceBreaker
// probes again on its own events.
package io.github.stealthx3.icesuite.caps

import com.sun.jna.IntegerType
import com.sun.jna.Library
import com.sun.jna.Native
import com.sun.jna.Pointer
import com.sun.jna.ptr.PointerByReference

/** C's `size_t`, the right width on every platform (64-bit Linux and, later, Windows). */
class SizeT(value: Long = 0) : IntegerType(Native.SIZE_T_SIZE, value, true) {
    override fun toByte(): Byte = toLong().toByte()
    override fun toChar(): Char = toLong().toInt().toChar()
    override fun toShort(): Short = toLong().toShort()
}

/** The C calls, one to one (include/icecaps.h and the three headers it includes). Use [IceCaps] instead. */
@Suppress("FunctionName")
interface IceCapsNative : Library {
    // icecaps_*
    fun icecaps_abi_version(): Int
    fun icecaps_version(): String
    fun icecaps_schema_version(): String
    fun icecaps_last_error(): String
    fun icecaps_string_free(s: Pointer?)
    fun icecaps_context_new(): Pointer?
    fun icecaps_context_new_fixture(dir: String?): Pointer?
    fun icecaps_context_free(ctx: Pointer?)
    fun icecaps_probe(ctx: Pointer?, scopeJson: String?, optionsJson: String?): Pointer?
    fun icecaps_snapshot_free(snap: Pointer?)
    fun icecaps_snapshot_generation(snap: Pointer?): Long
    fun icecaps_audio(snap: Pointer?): Pointer?
    fun icecaps_display(snap: Pointer?): Pointer?
    fun icecaps_input(snap: Pointer?): Pointer?
    fun icecaps_links_json(snap: Pointer?): Pointer?
    fun icecaps_snapshot_json(snap: Pointer?): Pointer?
    fun icecaps_can_play(
        snap: Pointer?, audioId: String?, displayId: String?, audioPath: String?, audioFormatJson: String?,
        displayPath: String?, contentJson: String?, reasonsJson: PointerByReference?,
    ): Int

    // AudioCaps on the audio part (the ac_snapshot is borrowed from the combined snapshot)
    fun ac_last_error(): String
    fun ac_string_free(s: Pointer?)
    fun ac_snapshot_json(snap: Pointer?): Pointer?
    fun ac_snapshot_endpoint_count(snap: Pointer?): SizeT
    fun ac_snapshot_endpoint_id(snap: Pointer?, index: SizeT): String?
    fun ac_snapshot_endpoint_json(snap: Pointer?, id: String?): Pointer?
    fun ac_snapshot_findings_json(snap: Pointer?): Pointer?
    fun ac_can_play(snap: Pointer?, id: String?, path: String?, formatJson: String?, reason: PointerByReference?): Int

    // DisplayCaps on the display part
    fun dc_last_error(): String
    fun dc_string_free(s: Pointer?)
    fun dc_snapshot_json(snap: Pointer?): Pointer?
    fun dc_snapshot_endpoint_count(snap: Pointer?): SizeT
    fun dc_snapshot_endpoint_id(snap: Pointer?, index: SizeT): String?
    fun dc_snapshot_endpoint_json(snap: Pointer?, id: String?): Pointer?
    fun dc_snapshot_findings_json(snap: Pointer?): Pointer?
    fun dc_snapshot_can_show(snap: Pointer?, id: String?, path: String?, contentJson: String?): Pointer?
    fun dc_snapshot_best_mode(snap: Pointer?, id: String?, path: String?, contentJson: String?): Pointer?

    // InputCaps on the input part
    fun inc_last_error(): String
    fun inc_string_free(s: Pointer?)
    fun inc_snapshot_json(snap: Pointer?): Pointer?
    fun inc_snapshot_device_count(snap: Pointer?): SizeT
    fun inc_snapshot_device_id(snap: Pointer?, index: SizeT): String?
    fun inc_snapshot_device_json(snap: Pointer?, id: String?): Pointer?
    fun inc_snapshot_findings_json(snap: Pointer?): Pointer?
    fun inc_snapshot_report_json(snap: Pointer?, maxBytes: SizeT): Pointer?

    companion object {
        /** Loads `libicecaps.so` (or `.so.1`) from `jna.library.path` or the system's library path. */
        val INSTANCE: IceCapsNative by lazy {
            val opts = mapOf(Library.OPTION_STRING_ENCODING to "UTF-8")
            runCatching { Native.load("icecaps", IceCapsNative::class.java, opts) }
                .getOrElse { Native.load("libicecaps.so.1", IceCapsNative::class.java, opts) }
        }
    }
}

/** A call a library refused; the message is that library's last error. */
class IceCapsException(message: String) : RuntimeException(message)

/** A yes/no/unknown answer with the libraries' explanation as JSON text (null when there is none). */
data class CanPlay(val answer: Answer, val reasonsJson: String?) {
    /** `ICECAPS_YES`, `ICECAPS_NO`, `ICECAPS_UNKNOWN`. */
    enum class Answer { YES, NO, UNKNOWN }
}

/**
 * A bundle context: the running system ([live]) or a combined fixture ([fixture]: `dir/audio`, `dir/display`,
 * `dir/input`, each one library's fixture; a missing one leaves that library out). Close it when done.
 */
class IceCaps private constructor(private var ctx: Pointer?) : AutoCloseable {
    private val lib = IceCapsNative.INSTANCE

    companion object {
        /** A context for the running system. */
        fun live(): IceCaps = IceCaps(IceCapsNative.INSTANCE.icecaps_context_new() ?: fail())

        /** A context replaying the combined fixture in [dir]. */
        fun fixture(dir: String): IceCaps = IceCaps(IceCapsNative.INSTANCE.icecaps_context_new_fixture(dir) ?: fail())

        /** IceCaps' version. */
        val version: String get() = IceCapsNative.INSTANCE.icecaps_version()

        /** The ABI version of the loaded library (1). */
        val abiVersion: Int get() = IceCapsNative.INSTANCE.icecaps_abi_version()

        /** The combined snapshot's schema id (`icecaps-snapshot-v1`). */
        val schemaVersion: String get() = IceCapsNative.INSTANCE.icecaps_schema_version()

        private fun fail(): Nothing = throw IceCapsException(IceCapsNative.INSTANCE.icecaps_last_error())
    }

    /**
     * One probe over the three libraries. [scopeJson] and [optionsJson] each have an `audio`, `display` and
     * `input` section (missing or null: that library's default; `false`: leave it out). AudioCaps' can-play and
     * DisplayCaps' can-show need the `effective` field group in their scope.
     */
    fun probe(scopeJson: String? = null, optionsJson: String? = null): IceCapsSnapshot =
        IceCapsSnapshot(lib.icecaps_probe(handle(), scopeJson, optionsJson) ?: throw IceCapsException(lib.icecaps_last_error()))

    private fun handle(): Pointer = ctx ?: throw IllegalStateException("closed")

    override fun close() {
        lib.icecaps_context_free(ctx)
        ctx = null
    }
}

/** A combined snapshot, immutable. Results are the libraries' JSON as text (`icecaps-snapshot-v1`). */
class IceCapsSnapshot internal constructor(private var snap: Pointer?) : AutoCloseable {
    private val lib = IceCapsNative.INSTANCE

    /** The bundle's generation: 1 for a context's first successful probe. */
    val generation: Long get() = lib.icecaps_snapshot_generation(handle())

    /** The whole combined snapshot. */
    fun json(): String = take(lib.icecaps_snapshot_json(handle()), lib::icecaps_string_free, lib.icecaps_last_error())

    /** The links between the three views: `same_device`, `av_sync`, `audio_follows_picture`, `setup`. */
    fun linksJson(): String = take(lib.icecaps_links_json(handle()), lib::icecaps_string_free, lib.icecaps_last_error())

    /** Picture and sound together (`icecaps_can_play`); a null [displayId] means the display linked to [audioId]. */
    fun canPlay(
        audioId: String, displayId: String?, audioPath: String, audioFormatJson: String,
        displayPath: String?, contentJson: String,
    ): CanPlay {
        val r = PointerByReference()
        val n = lib.icecaps_can_play(handle(), audioId, displayId, audioPath, audioFormatJson, displayPath, contentJson, r)
        if (n == -2) throw IceCapsException(lib.icecaps_last_error())
        return CanPlay(answer(n), r.value?.let { take(it, lib::icecaps_string_free, "") })
    }

    // ---- AudioCaps

    /** Whether AudioCaps is in this snapshot. */
    val hasAudio: Boolean get() = lib.icecaps_audio(handle()) != null

    /** AudioCaps' snapshot JSON, or null when it was left out. */
    fun audioJson(): String? = lib.icecaps_audio(handle())?.let { take(lib.ac_snapshot_json(it), lib::ac_string_free, lib.ac_last_error()) }

    /** AudioCaps' endpoint IDs, in its order. */
    fun audioEndpointIds(): List<String> {
        val a = audio()
        return (0 until lib.ac_snapshot_endpoint_count(a).toLong()).mapNotNull { lib.ac_snapshot_endpoint_id(a, SizeT(it)) }
    }

    /** One AudioCaps endpoint as JSON. */
    fun audioEndpointJson(id: String): String = audio().let { take(lib.ac_snapshot_endpoint_json(it, id), lib::ac_string_free, lib.ac_last_error()) }

    /** AudioCaps' findings as JSON. */
    fun audioFindingsJson(): String = audio().let { take(lib.ac_snapshot_findings_json(it), lib::ac_string_free, lib.ac_last_error()) }

    /** AudioCaps: can [audioId] play [formatJson] through [path] (`alsa_direct`, `pulse_audio`, `pipe_wire`, `jack`)? */
    fun canPlayAudio(audioId: String, path: String, formatJson: String): CanPlay {
        val r = PointerByReference()
        val n = lib.ac_can_play(audio(), audioId, path, formatJson, r)
        if (n == -2) throw IceCapsException(lib.ac_last_error())
        return CanPlay(answer(n), r.value?.let { take(it, lib::ac_string_free, "") })
    }

    // ---- DisplayCaps

    /** Whether DisplayCaps is in this snapshot. */
    val hasDisplay: Boolean get() = lib.icecaps_display(handle()) != null

    /** DisplayCaps' snapshot JSON, or null when it was left out. */
    fun displayJson(): String? = lib.icecaps_display(handle())?.let { take(lib.dc_snapshot_json(it), lib::dc_string_free, lib.dc_last_error()) }

    /** DisplayCaps' endpoint IDs, in its order. */
    fun displayEndpointIds(): List<String> {
        val d = display()
        return (0 until lib.dc_snapshot_endpoint_count(d).toLong()).mapNotNull { lib.dc_snapshot_endpoint_id(d, SizeT(it)) }
    }

    /** One DisplayCaps endpoint as JSON. */
    fun displayEndpointJson(id: String): String = display().let { take(lib.dc_snapshot_endpoint_json(it, id), lib::dc_string_free, lib.dc_last_error()) }

    /** DisplayCaps' findings as JSON. */
    fun displayFindingsJson(): String = display().let { take(lib.dc_snapshot_findings_json(it), lib::dc_string_free, lib.dc_last_error()) }

    /** DisplayCaps: can [displayId] show [contentJson] (through [path], or the best one)? Its JSON answer. */
    fun canShow(displayId: String, contentJson: String, path: String? = null): String =
        display().let { take(lib.dc_snapshot_can_show(it, displayId, path, contentJson), lib::dc_string_free, lib.dc_last_error()) }

    /** DisplayCaps' best mode for [contentJson] on [displayId] (a `Recommendation`). Nothing is applied. */
    fun bestMode(displayId: String, contentJson: String, path: String? = null): String =
        display().let { take(lib.dc_snapshot_best_mode(it, displayId, path, contentJson), lib::dc_string_free, lib.dc_last_error()) }

    // ---- InputCaps

    /** Whether InputCaps is in this snapshot. */
    val hasInput: Boolean get() = lib.icecaps_input(handle()) != null

    /** InputCaps' snapshot JSON, or null when it was left out. */
    fun inputJson(): String? = lib.icecaps_input(handle())?.let { take(lib.inc_snapshot_json(it), lib::inc_string_free, lib.inc_last_error()) }

    /** InputCaps' device IDs, in its order. */
    fun inputDeviceIds(): List<String> {
        val i = input()
        return (0 until lib.inc_snapshot_device_count(i).toLong()).mapNotNull { lib.inc_snapshot_device_id(i, SizeT(it)) }
    }

    /** One InputCaps device as JSON. */
    fun inputDeviceJson(id: String): String = input().let { take(lib.inc_snapshot_device_json(it, id), lib::inc_string_free, lib.inc_last_error()) }

    /** InputCaps' findings as JSON. */
    fun inputFindingsJson(): String = input().let { take(lib.inc_snapshot_findings_json(it), lib::inc_string_free, lib.inc_last_error()) }

    /** InputCaps' report attachment (always redacted), at most [maxBytes] long. */
    fun inputReportJson(maxBytes: Long = 65536): String =
        input().let { take(lib.inc_snapshot_report_json(it, SizeT(maxBytes)), lib::inc_string_free, lib.inc_last_error()) }

    // ---- handles

    private fun audio(): Pointer = lib.icecaps_audio(handle()) ?: throw IceCapsException("AudioCaps was left out of this snapshot")
    private fun display(): Pointer = lib.icecaps_display(handle()) ?: throw IceCapsException("DisplayCaps was left out of this snapshot")
    private fun input(): Pointer = lib.icecaps_input(handle()) ?: throw IceCapsException("InputCaps was left out of this snapshot")

    private fun answer(n: Int) = when (n) {
        1 -> CanPlay.Answer.YES
        0 -> CanPlay.Answer.NO
        else -> CanPlay.Answer.UNKNOWN
    }

    private fun handle(): Pointer = snap ?: throw IllegalStateException("closed")

    /** Copies an owned string and frees it with its library's free; NULL is that library's error. */
    private fun take(p: Pointer?, free: (Pointer?) -> Unit, error: String): String {
        if (p == null) throw IceCapsException(error.ifEmpty { "no answer" })
        return try {
            p.getString(0, "UTF-8")
        } finally {
            free(p)
        }
    }

    override fun close() {
        lib.icecaps_snapshot_free(snap)
        snap = null
    }
}
