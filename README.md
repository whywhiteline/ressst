# Frost Client

Minecraft 1.20.1 · Forge 47.3.0

## Release files

Each successful build publishes two files:

- \`FrostLauncher.exe\` — the Frost Client launcher. It installs the client mod and shader support, then opens the Minecraft launcher you select.
- \`FrostClient.mrpack\` — a modpack that can be imported into Modrinth App or Prism Launcher.

## Using FrostLauncher.exe

1. Run \`FrostLauncher.exe\`.
2. Open **Settings** and verify the Minecraft game folder.
3. Leave **Minecraft launcher** blank to use the official launcher, or select your launcher executable (\`.exe\` or \`.jar\`).
4. Click **Play**. Frost Client installs its mod, Oculus, Embeddium and **E-LITE shaders 5.1**.
5. Frost Client opens your selected launcher. In that launcher, choose the **Frost Client** Forge 1.20.1 profile and press **Play**.

For the official launcher, Frost Client creates the profile and applies the selected memory limit. For a custom launcher, select the Forge 1.20.1 instance that uses the game folder configured in Frost Client. Your chosen launcher handles account sign-in.

## Importing FrostClient.mrpack

1. Download \`FrostClient.mrpack\` from **Releases**.
2. Add your Minecraft Java Edition account to Modrinth App or Prism Launcher.
3. Import \`FrostClient.mrpack\` as a modpack.
4. The launcher downloads Forge, Oculus, Embeddium and E-LITE shaders, then installs the Frost Client mod and its shader configuration.

The \`.mrpack\` file does not contain Minecraft itself. A compatible launcher downloads game files and handles account authentication.

## Shaders

Frost Client includes **E-LITE shaders 5.1**, a customizable MakeUp-based shader pack with improved lighting, sky reflections and other visual effects. Its 5.1 changelog also notes an AMD/Intel fix for pixel-locked shadows.

For integrated or low-end graphics:
- Start with the **Medium** profile or a lower quality option in the shader settings.
- Keep shadow distance low; Frost Client starts at **4 chunks**.
- If FPS is still too low, use the **Shaders*** switch in the Frost Client menu. Turn it off and restart Minecraft; turn it on and restart again to restore shaders.

The shader switch writes Oculus' \`config/iris.properties\` setting. Oculus reads \`enableShaders\` when Minecraft starts, so a restart is required for the renderer change to take effect.

## In-game controls

- **Insert** — open/close the Frost Client menu.
- **R** — toggle KillAura.
- **C** — hold to zoom.
- **Shaders*** — toggle shader rendering for the next game launch.

## Notes

- Minecraft Java Edition access is required. A third-party launcher does not grant a game license.
- Some client features may be prohibited on multiplayer servers and can result in a ban. Follow each server's rules.
- The locally selected skin is visible only on your own client.
