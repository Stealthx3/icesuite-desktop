# Real-Steam check (icesuite-desktop PLAN 1.8)

About 30–45 minutes at the guest `lab-icesuite-desktop-steam`, opened in Virtual Machine Manager. The desktop
logs in by itself. The first double-click on the desktop launcher may ask whether to trust it: choose
**Mark Executable**. You do every sign-in and accept every licence; nothing is stored in the repository.

## Native Steam

1. Open a terminal and run `sudo apt install steam-installer`. Accept the Steam licence when asked. Start
   Steam from the menu, let it update, sign in with your account, then quit Steam completely (Steam menu →
   Exit, and the tray icon).
2. Double-click **Add IceBreaker to Steam** on the desktop. Answer `y` when it asks whether Steam is quit.
   It should say `"outcome": "done"`.
3. Start Steam. Check:
   - the library tile (portrait capsule);
   - IceBreaker's page: the hero banner and the logo over it;
   - the small icon in the library list;
   - the **IceSuite** collection;
   - **Play** starts IceBreaker.

## Flatpak Steam

4. Quit native Steam. Start **Steam** (the Flathub one) from the menu, sign in, then quit it completely.
   Double-click **Add IceBreaker to Steam** again: it shows a `flatpak override …` command. Run that command
   yourself in a terminal, then answer `y`. Start Flatpak Steam and check the same five things.
5. Sign out of both Steams (Steam menu → Change account / Sign out).

Note pass or fail for each check, and anything that looks wrong (a missing image, a wrong crop, Play doing
nothing). The session records the results in `docs/gates/P1.md`.
