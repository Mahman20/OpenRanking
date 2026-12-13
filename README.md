# OpenRanking

**How hard is your idea?** Type an idea, pick your skill level, and an AI rates it from 1 to 10.

You get:
- A score from 1 (easy) to 10 (very hard)
- A **difficulty shape**: a five-point chart of skill, time, money, tools and risk. Lay another idea on top to compare.
- An AI time guess, plus a "real" guess (×2.5, because AI is always too hopeful)
- Four first steps
- A sidebar with all your ideas, easiest first

**Built-in AI:** the desktop app has its own AI engine ([llama.cpp](https://github.com/ggml-org/llama.cpp)). On first start it downloads one model (Qwen3 4B, 2.5 GB, Apache 2.0). After that it runs offline, starting and stopping by itself. Nothing else to install.

You can also use Ollama, LM Studio, any OpenAI-style server, or **Claude** with your own API key. No account, no server. Everything stays on your computer.

## Download

| System | Download |
|---|---|
| Windows | [OpenRanking-Windows-Setup.exe](../../releases/latest/download/OpenRanking-Windows-Setup.exe) |
| Linux (any distro) | [OpenRanking-Linux.AppImage](../../releases/latest/download/OpenRanking-Linux.AppImage) |
| Linux (Ubuntu, Debian, Mint) | [OpenRanking-Linux-Ubuntu-Debian.deb](../../releases/latest/download/OpenRanking-Linux-Ubuntu-Debian.deb) |

Windows may say "unknown app". Click **More info → Run anyway**.
Linux AppImage: `chmod +x OpenRanking-Linux.AppImage` then run it.

## Pick an AI

**Built-in (default):** press **Download AI model** once. Done. A rating takes about 10–60 seconds, depending on your CPU.
To free the 2.5 GB later: AI settings → **Delete built-in model**.

Want something else? Open **AI settings** in the app.

### Ollama (free, local)
1. Install from [ollama.com](https://ollama.com)
2. Get a model: `ollama pull llama3.2` (or `qwen2.5:7b` for better scores)
3. In the app: provider **Ollama**, URL `http://localhost:11434`, model `llama3.2`
4. Press **Test connection**

The desktop app talks to Ollama directly, so you do **not** need `OLLAMA_ORIGINS`.

### LM Studio / llama.cpp / any OpenAI-style server
Provider **OpenAI-style server**, URL like `http://localhost:1234/v1`, and the model name your server shows.
This also works with OpenAI itself (`https://api.openai.com/v1` + your key).

### Claude
Provider **Claude**, paste your API key from [console.anthropic.com](https://console.anthropic.com).
Best and most steady scores. Costs a tiny bit per rating.

> Your settings and API key are saved only on your computer (in the app's local storage).

**Tip:** small models (3B and under) give scores that jump around. 7B+ is much better.

## Run in a browser (no install)

Just open `src/index.html` in a browser. In a browser, Ollama needs one setting so the page may talk to it:

```bash
# Windows (cmd)
set OLLAMA_ORIGINS=*
ollama serve

# Linux / macOS
OLLAMA_ORIGINS=* ollama serve
```

## Build it yourself

Needs [Node.js](https://nodejs.org) and [Rust](https://rustup.rs). On Linux also:

```bash
sudo apt install libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf
```

Then:

```bash
npm install
bash scripts/fetch-engine.sh linux   # or: win   (gets llama-server into src-tauri/engine)
npm run dev     # run the app
npm run build   # make the installer in src-tauri/target/release/bundle
```

## Update

From v1.2.0 on, the app checks for updates when it starts. When a new version is out, an **Update now** bar shows at the top: one click downloads it, stops the AI engine, installs and restarts.
You can also check by hand: AI settings → **Check for updates**.

- Windows and AppImage: updates by itself.
- .deb: opens the download page; install the new .deb.

Your ideas, settings and the AI model are always kept (they live in your user folder, not the app folder).

Coming from v1.0 or v1.1? Download the new installer once by hand. After that, the button does it.

## Make a release

Change `version` in `src-tauri/tauri.conf.json` (and `package.json`), then push to `main`.
GitHub Actions builds Windows and Linux and puts the files in a Release named after the version.
You can also start a build by hand: **Actions → Build and release → Run workflow**.

## How it works

- `src/index.html` is the whole app: one HTML file, no framework.
- `src-tauri/` wraps it as a desktop app with [Tauri](https://tauri.app) (small, about 5–10 MB).
- The prompt uses a fixed rubric and example ideas with set scores, so ratings stay steady.

## License

MIT. Do what you want with it.
