# Privacy

Themeloom has no account, no telemetry, no crash reports and no update check. Your projects stay on your computer.

## When the app uses the network

Only when you ask for it:

| When | Where it connects |
|---|---|
| You ask for suggestions from a model on your computer | `127.0.0.1:11434` (Ollama) |
| You ask for suggestions with your own Anthropic key | `api.anthropic.com` |
| You ask for suggestions from another service | The address you typed. It must use https, except on your own computer |
| You choose a link, such as Get Ollama or the source code | Your browser opens the page |

Suggestions are off at first. For each service, the app names what is sent (the text of the source and your code definitions) and asks for consent before the first use. What a service does with the text is decided by that service. Check your ethics approval and consent forms before you send interviews anywhere.

## Where your data is

| System | Folder |
|---|---|
| Windows | `%APPDATA%\com.themeloom.desktop` |
| macOS | `~/Library/Application Support/com.themeloom.desktop` |
| Linux | `~/.local/share/com.themeloom.desktop` |

Settings, Your data opens it. Each project is a folder with a SQLite database, its files and up to twelve daily copies. Set the environment variable `THEMELOOM_DATA_DIR` to use another folder.

API keys are in Credential Manager on Windows, the Keychain on macOS and the Secret Service on Linux. They are never in the data folder.

## What the app does not do for you

- **It does not encrypt projects.** Use BitLocker, FileVault or LUKS, and think about where your backups go.
- **It cannot make people anonymous.** Replace names works on whole words. It does not find indirect clues, such as a rare job in a small town.
- **Copies keep the past.** After you delete a passage or replace a name, earlier daily copies still hold the old text until they are replaced by newer ones.

## Removing everything

Uninstall the app and delete the data folder. If you saved an API key, remove it first in Settings, Suggestions, or in your system's credential store under `Themeloom`.
