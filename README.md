# tg-mcp

Lets Claude read your Telegram: chats, messages, search and attachments. It never sends or deletes anything, and never marks messages as read.

The server's own messages (tool descriptions, errors, login prompts) are in Ukrainian.

## Installation

1. **Build it:**
   ```bash
   cargo install --locked --path .
   ```
   If `~/.cargo/bin` is not in your `PATH`, add a link:
   ```bash
   ln -s ~/.cargo/bin/tg-mcp ~/.local/bin/tg-mcp
   ```
2. **Get your API keys:** open *API development tools* at https://my.telegram.org and create an application.
3. **Put them** in `~/.config/tg-mcp/config.toml` (mode `600`):
   ```toml
   api_id = 12345
   api_hash = "0123456789abcdef"
   ```
4. **Log in** (phone number, code, and your 2FA password if you have one):
   ```bash
   tg-mcp login
   ```
5. **Connect it to Claude Code:**
   ```bash
   claude mcp add -s user telegram -- ~/.cargo/bin/tg-mcp
   ```

## What you can ask

- "What's new in Telegram?"
- "Summarize what the Dev chat discussed yesterday"
- "Find messages about the payment"
- "What's in the screenshot in Olena's last message?"

## Tools

| Tool | What it does |
|---|---|
| `list_chats` | lists chats, optionally only those with unread messages |
| `read_messages` | reads a chat's messages by date or id |
| `search_messages` | searches one chat or all of them |
| `get_media` | saves a photo or file of up to 20 MB and returns its path |

A chat can be given as an id, a `@username`, `me` (Saved Messages) or a title.

Messages from Telegram itself (the "Telegram" chat) and from the "Verification Codes" bot are hidden, and search does not see them: that is where login codes arrive.

The full chat list, used for title lookups and unread chats, is refreshed at most once every 30 seconds, because Telegram rate-limits these requests.

## Where things are stored

| Path | Contents |
|---|---|
| `~/.config/tg-mcp/config.toml` | `api_id` and `api_hash` |
| `~/.local/share/tg-mcp/session.json` | the session: **full access to your account**, never share it |
| `~/.cache/tg-mcp/` | chat cache and downloaded attachments, safe to delete |

Cached attachments are not deleted automatically.

To revoke access, end the `tg-mcp` session in Telegram under *Settings → Devices*, then delete `session.json`.

Messages that Claude reads become part of its context, which means they are sent to Anthropic.

## Development

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo test --release -- --ignored   # idle memory
```

Methods that change anything in Telegram are banned in `clippy.toml`.

## License

[MIT](LICENSE)
