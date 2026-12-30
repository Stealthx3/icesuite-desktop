// SPDX-License-Identifier: LGPL-2.1-or-later
package io.github.stealthx3.icesuite.caps

import com.sun.jna.NativeLibrary
import org.json.JSONArray
import org.json.JSONObject
import org.junit.jupiter.api.Assumptions.assumeTrue
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

/**
 * The IceCaps binding against IceCaps' combined scenario fixtures (tests/fixtures/icecaps-c563e35, vendored from
 * IceCaps c563e35) and libicecaps built from that commit. `ICECAPS_FIXTURES` names the folder, and
 * `jna.library.path` holds libicecaps.so; without them (a run with no IceCaps build) the tests are skipped.
 */
class IceCapsBindingTest {
    private val root: File? = System.getenv("ICECAPS_FIXTURES")?.let(::File)?.takeIf { it.isDirectory }

    // IceCaps' own scenario test probes its fixtures with these options
    private val options = """{"audio":{"deadline_ms":0},"display":{"deadline_ms":0},"input":{"deadline_ms":0}}"""

    private fun scenario(name: String): File {
        assumeTrue(root != null, "ICECAPS_FIXTURES not set: no IceCaps build to test against")
        return File(root, name)
    }

    /** kind, confidence, sorted members, result: what IceCaps' gate compares (tests/scenarios.rs). */
    private fun key(l: JSONObject): String {
        val members = (l.optJSONArray("members") ?: JSONArray()).let { a ->
            (0 until a.length()).map { i ->
                when (val m = a.get(i)) {
                    is JSONObject -> "${m.getString("part")}:${m.getString("id")}"
                    else -> m.toString() // already "part:id"
                }
            }.sorted()
        }
        val result = l.opt("result")?.takeIf { it != JSONObject.NULL }?.let { JSONObject(it.toString()).toMap() }
        return listOf(l.getString("kind"), l.getString("confidence"), members, result).toString()
    }

    private fun checkScenario(name: String) {
        val dir = scenario(name)
        val expected = JSONObject(File(dir.parentFile, "$name.expected.json").readText()).getJSONArray("links")
        IceCaps.fixture(dir.path).use { caps ->
            caps.probe(optionsJson = options).use { s ->
                val got = JSONArray(s.linksJson())
                assertEquals(
                    (0 until expected.length()).map { key(expected.getJSONObject(it)) }.sorted(),
                    (0 until got.length()).map { key(got.getJSONObject(it)) }.sorted(),
                    "$name: links (kind, confidence, members, result)",
                )
            }
        }
    }

    @Test fun deckIsADeck() = checkScenario("deck")
    @Test fun deskIsADesk() = checkScenario("desk")
    @Test fun livingRoomIsALivingRoom() = checkScenario("living-room")

    @Test
    fun versionsAndGenerations() {
        val dir = scenario("desk")
        assertEquals(1, IceCaps.abiVersion)
        assertEquals("icecaps-snapshot-v1", IceCaps.schemaVersion)
        assertTrue(IceCaps.version.isNotEmpty())
        IceCaps.fixture(dir.path).use { caps ->
            assertEquals(1L, caps.probe(optionsJson = options).use { it.generation })
            assertEquals(2L, caps.probe(optionsJson = options).use { it.generation })
        }
    }

    @Test
    fun thePartsReadThroughTheBinding() {
        IceCaps.fixture(scenario("living-room").path).use { caps ->
            caps.probe(optionsJson = options).use { s ->
                assertTrue(s.hasAudio && s.hasDisplay && s.hasInput)
                assertTrue(s.json().contains("icecaps-snapshot-v1"), "the combined snapshot names its schema")
                for (id in s.audioEndpointIds()) assertTrue(s.audioEndpointJson(id).contains(id), "audio endpoint $id")
                for (id in s.displayEndpointIds()) assertTrue(s.displayEndpointJson(id).contains(id), "display endpoint $id")
                for (id in s.inputDeviceIds()) assertTrue(s.inputDeviceJson(id).contains(id), "input device $id")
                assertTrue(s.displayEndpointIds().isNotEmpty() && s.inputDeviceIds().isNotEmpty())
                JSONObject(s.audioJson()!!); JSONObject(s.displayJson()!!); JSONObject(s.inputJson()!!)
                listOf(s.audioFindingsJson(), s.displayFindingsJson(), s.inputFindingsJson()).forEach { JSONArray(it) }
                assertTrue(s.inputReportJson(1 shl 20).isNotEmpty())
                val display = s.displayEndpointIds().first()
                // DisplayCaps' own example film (examples/c/probe.c): the answer is yes, no or unknown, never an error
                val film = """{"codec":"hevc","bit_depth":10,"width":3840,"height":2160,"frame_rate_millihz":23976,"hdr":"hdr10"}"""
                assertTrue(JSONObject(s.canShow(display, film)).getString("answer") in setOf("yes", "no", "unknown"))
            }
        }
    }

    @Test
    fun badArgumentsAreErrorsWithTheLibrarysMessage() {
        IceCaps.fixture(scenario("desk").path).use { caps ->
            caps.probe(optionsJson = options).use { s ->
                val e = assertFailsWith<IceCapsException> { s.audioEndpointJson("no-such-endpoint") }
                assertTrue(e.message!!.isNotEmpty())
                assertFailsWith<IceCapsException> {
                    s.canPlay("no-such-endpoint", null, "pulse_audio", "{}", null, "{")
                }
            }
        }
        assertFailsWith<IceCapsException> { IceCaps.fixture("/nonexistent/fixture") }
    }

    @Test
    fun everyCallInTheInterfaceResolves() {
        assumeTrue(root != null, "ICECAPS_FIXTURES not set")
        IceCaps.abiVersion // loads the library
        val lib = NativeLibrary.getInstance("icecaps")
        val missing = IceCapsNative::class.java.declaredMethods.map { it.name }.filter { name ->
            runCatching { lib.getFunction(name) }.isFailure
        }
        assertEquals(emptyList(), missing, "calls the library doesn't export")
    }
}
