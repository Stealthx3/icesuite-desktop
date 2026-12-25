// SPDX-License-Identifier: LGPL-2.1-or-later
package io.github.stealthx3.icesuite.desktop

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * P2 gate: IceBreaker's own tests for the code icesuite-desktop took over, assertion for assertion, run
 * against the library through this binding. Sources: IceBreaker's shared/src/desktopTest/.../platform/
 * DesktopWindowModeTest.kt and GameSessionEnvironmentTest.kt (25 Dec 2026). Where IceBreaker passes an
 * environment map, the port gets the same map as its context's environment.
 */
class IceBreakerTestsAgainstThePort {
    private fun ctx(env: Map<String, String>): IceSuiteDesktop {
        val e = env.entries.joinToString(", ") { (k, v) -> "\"$k\": \"$v\"" }
        return IceSuiteDesktop("""{"env": {$e}, "flatpak_info": "/nonexistent"}""")
    }

    private fun isGamescope(env: Map<String, String>) = ctx(env).use { it.sessionKind() } in
        setOf(IceSuiteDesktop.SessionKind.GAME_MODE, IceSuiteDesktop.SessionKind.GAMESCOPE_NESTED)

    private fun startsFullScreen(setting: Boolean, override: Boolean?, gamescope: Boolean) =
        ctx(if (gamescope) mapOf("XDG_CURRENT_DESKTOP" to "gamescope") else emptyMap()).use { it.sessionFullscreen(setting, override) }

    private fun spawnOptions(env: Map<String, String>) = ctx(env).use { it.sessionSpawnOptions() }

    // ---- DesktopWindowModeTest

    @Test
    fun theSettingDecidesWithoutAFlag() {
        assertFalse(startsFullScreen(setting = false, override = null, gamescope = false))
        assertTrue(startsFullScreen(setting = true, override = null, gamescope = false))
    }

    @Test
    fun aFlagOverridesTheSetting() {
        assertTrue(startsFullScreen(setting = false, override = true, gamescope = false))
        assertFalse(startsFullScreen(setting = true, override = false, gamescope = false))
    }

    @Test
    fun gamescopeIsAlwaysFullScreen() {
        assertTrue(startsFullScreen(setting = false, override = false, gamescope = true))
        assertTrue(isGamescope(mapOf("XDG_CURRENT_DESKTOP" to "gamescope")))
        assertTrue(isGamescope(mapOf("GAMESCOPE_WAYLAND_DISPLAY" to "gamescope-0")))
        assertFalse(isGamescope(mapOf("XDG_CURRENT_DESKTOP" to "KDE")))
    }

    @Test
    fun flagsParse() {
        assertEquals(true, IceSuiteDesktop.overrideFromArgs(arrayOf("--fullscreen")))
        assertEquals(false, IceSuiteDesktop.overrideFromArgs(arrayOf("--windowed", "--size=800x600")))
        assertNull(IceSuiteDesktop.overrideFromArgs(arrayOf("--key-pipe=/tmp/x")))
    }

    // ---- GameSessionEnvironmentTest

    @Test
    fun outsideGameModeNothingIsForwarded() {
        assertEquals(emptyList(), spawnOptions(mapOf("DISPLAY" to ":0", "WAYLAND_DISPLAY" to "wayland-0")))
    }

    @Test
    fun gameModeForwardsDisplayAndSteamIdsAndClearsWayland() {
        val env = mapOf(
            "DISPLAY" to ":1",
            "GAMESCOPE_WAYLAND_DISPLAY" to "gamescope-0",
            "SteamGameId" to "18172863204802166784",
            "SteamAppId" to "4231199437",
            "XAUTHORITY" to "/run/flatpak/Xauthority"
        )
        assertEquals(
            listOf(
                "--env=DISPLAY=:1",
                "--env=GAMESCOPE_WAYLAND_DISPLAY=gamescope-0",
                "--env=SteamGameId=18172863204802166784",
                "--env=SteamAppId=4231199437",
                "--unset-env=WAYLAND_DISPLAY"
            ),
            spawnOptions(env)
        )
    }

    @Test
    fun aWaylandDisplayArgosyHasIsKept() {
        val env = mapOf("XDG_CURRENT_DESKTOP" to "gamescope", "WAYLAND_DISPLAY" to "gamescope-0")
        assertEquals(listOf("--env=WAYLAND_DISPLAY=gamescope-0"), spawnOptions(env))
    }

    @Test
    fun steamControllerVariablesReachTheGame() {
        val env = mapOf(
            "XDG_CURRENT_DESKTOP" to "gamescope",
            "WAYLAND_DISPLAY" to "gamescope-0",
            "SteamGameId" to "1",
            "SDL_GAMECONTROLLER_ALLOW_STEAM_VIRTUAL_GAMEPAD" to "1",
            "SDL_GAMECONTROLLER_IGNORE_DEVICES" to "0x28de/0x1205",
            "SteamVirtualGamepadInfo" to "/tmp/gamepad.info",
            "SDL_VIDEODRIVER" to "x11"
        )
        assertEquals(
            listOf(
                "--env=WAYLAND_DISPLAY=gamescope-0",
                "--env=SteamGameId=1",
                "--env=SteamVirtualGamepadInfo=/tmp/gamepad.info",
                "--env=SDL_GAMECONTROLLER_ALLOW_STEAM_VIRTUAL_GAMEPAD=1",
                "--env=SDL_GAMECONTROLLER_IGNORE_DEVICES=0x28de/0x1205"
            ),
            spawnOptions(env)
        )
    }

    @Test
    fun steamControllerVariablesAlsoOutsideGameModeButOnlyUnderSteam() {
        val steam = mapOf("SteamGameId" to "1", "SDL_GAMECONTROLLER_IGNORE_DEVICES" to "0x28de/0x1205")
        assertEquals(listOf("--env=SDL_GAMECONTROLLER_IGNORE_DEVICES=0x28de/0x1205"), spawnOptions(steam))
        assertEquals(emptyList(), spawnOptions(mapOf("SDL_GAMECONTROLLER_IGNORE_DEVICES" to "x")))
    }

    // ---- HostShell / HostGameProcess, through the launch calls

    @Test
    fun aHostLaunchGoesThroughFlatpakSpawnInTheSandbox() {
        IceSuiteDesktop("""{"env": {"FLATPAK_ID": "io.github.stealthx3.example", "DISPLAY": ":1", "XDG_CURRENT_DESKTOP": "gamescope"}, "flatpak_info": "/nonexistent"}""").use {
            val plan = it.launchPlan("""{"argv": ["retroarch", "-L", "c.so", "r.gb"], "cwd": "/roms"}""")
            assertEquals(
                listOf("flatpak-spawn", "--host", "--directory=/roms", "--env=DISPLAY=:1", "--unset-env=WAYLAND_DISPLAY", "retroarch", "-L", "c.so", "r.gb"),
                IceSuiteDesktop.stringArray(plan, "argv")
            )
        }
    }

    @Test
    fun aStartedProgramReportsItsExit() {
        IceSuiteDesktop("""{"env": {"PATH": "/usr/bin:/bin"}, "flatpak_info": "/nonexistent"}""").use { d ->
            d.launchStart("""{"argv": ["sh", "-c", "exit 5"]}""").use { p -> assertEquals(5, p.waitFor(5000)) }
            d.launchStart("""{"argv": ["sleep", "30"]}""").use { p ->
                assertNull(p.waitFor(0))
                assertTrue(p.terminate())
                assertEquals(143, p.waitFor(5000))
            }
        }
    }
}
