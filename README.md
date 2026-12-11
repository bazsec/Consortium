<p align="center">
  <img src="public/icon.png" alt="Consortium" width="200" />
</p>

<h1 align="center">Consortium</h1>

<p align="center">
  Native multi-model AI chat for macOS, written in Rust.<br/>
  ChatGPT, Claude, Gemini, Grok, Muse, Kimi, DeepSeek, Qwen, GLM and MiniMax in one conversation.
</p>

<p align="center">
  <a href="https://github.com/bazsec/Consortium/releases/latest">Download the latest release</a>
</p>

---

## Features

- **One chat, many minds**: every model you pick answers, and they can respond to each other ("Discuss"), all at once or as a roundtable.
- **Bring your own keys**: Together AI, OpenAI, Anthropic, Google Gemini and xAI. Add any you have.
- **Only models that work**: Consortium checks which models your keys can actually run and hides the rest.
- **Plain names**: each brand appears once ("ChatGPT", "Gemini", "Kimi") using its current flagship.
- **Sees and makes images**: attach pictures for models that can see them; ask ChatGPT, Gemini or Grok to draw and they reply with an image.
- **Effort control**: set how hard ChatGPT, Claude and Gemini think, from Low to Max.
- **Quick on/off pills**: mute a model for a moment, or @mention one to ask only it.
- Native app (Rust and [Iced](https://iced.rs)), dark and light themes; chats stay on your Mac.

## Install (macOS)

1. Download `Consortium-v<number>-mac.dmg` from [Releases](https://github.com/bazsec/Consortium/releases/latest) and drag **Consortium** into Applications. It runs on both Apple Silicon and Intel Macs.
2. The app isn't notarized by Apple, so the first time you open it macOS blocks it. Go to **System Settings → Privacy & Security** and click **Open Anyway**. Or run:
   ```bash
   xattr -dr com.apple.quarantine /Applications/Consortium.app
   ```
3. Add at least one API key when the app asks.

After that, Consortium updates itself: when a new release is out it offers **Update now** in the sidebar.

## Development

The app lives in [`consortium-rs/`](consortium-rs):

```bash
cd consortium-rs
cargo run                     # run in development
scripts/package-mac.sh        # build dist/Consortium-v001-mac.dmg
```

Releases are numbered v001, v002, … Cargo needs a version like `1.0.0`, so build N is stored as `N.0.0` in `Cargo.toml`. To release the next build, bump that first number, run the script, and publish a GitHub release tagged `v00N` with the `.dmg` and `.zip` attached. The in-app updater looks for the newest tag and its `-mac.zip`.

The original Electron/React version is still at the repository root for reference.
