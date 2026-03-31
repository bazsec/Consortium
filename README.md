<p align="center">
  <img src="public/icon.png" alt="Consortium" width="200" />
</p>

<h1 align="center">Consortium</h1>

<p align="center">
  A multi-LLM desktop chat application.<br/>
  Chat with GPT-4, Claude, Gemini, Grok, DeepSeek, and Llama — all from a single interface.
</p>

<p align="center">
  <a href="https://github.com/bazsec/Consortium/releases">Download Latest Release</a>
</p>

---

## Features

- **Multi-Provider Support** — Chat with OpenAI, Anthropic, Google Gemini, Grok, DeepSeek, and Llama (via Together AI) using your own API keys
- **Code Canvas** — Generate, preview, and export code files directly from conversations
- **Image Generation** — Create images inline via GPT-4, Grok, Gemini, or Stability AI
- **Web Search** — Ground responses with live search results powered by Tavily
- **Story Mode** — Collaborative storytelling with shared world lore entries
- **Adventure Mode** — D&D-style gameplay with character sheets and a dice roller
- **Mystery Mode** — Interactive mystery scenarios
- **Advice Mode** — Get personalized advice based on your bio
- **Chaos Mode** — Unpredictable, unhinged responses for fun
- **Chat Sidebar** — Manage multiple conversations with auto-generated titles
- **Dark & Light Themes** — Full theme support
- **Cross-Platform** — Works on Windows and macOS

## Download

Grab the latest installer from the [Releases](https://github.com/bazsec/Consortium/releases) page:

- **Windows** — `.exe` installer
- **macOS** — `.dmg` installer

## Getting Started

1. Download and install the app
2. On first launch, the onboarding modal will guide you through setup
3. Enter your API keys for the providers you want to use in **Settings**
4. Start chatting — switch between providers at any time

> You'll need at least one API key (OpenAI, Anthropic, Google, xAI, DeepSeek, or Together AI) to get started.

## Development

```bash
# Install dependencies
npm install

# Run in development mode
npm run electron:dev

# Build for current platform
npm run electron:build
```

## Built With

- Electron
- React + TypeScript
- Tailwind CSS
- Vite
- Zustand
