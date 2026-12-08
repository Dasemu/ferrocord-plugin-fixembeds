# FixEmbeds

A [Ferrocord](https://github.com/FerroApps/Ferrocord) plugin that rewrites social
media links to embed-fixing mirrors **before you send them**, so Discord shows a
proper preview (with playable video) for everyone. Inspired by BetterDiscord's
FixTwitterEmbeds and Vencord's link-rewriting plugins.

| Link | Rewritten to (default, alternatives) |
|---|---|
| `x.com` / `twitter.com` status links | `fxtwitter.com` (`fixupx.com`, `vxtwitter.com`) |
| `instagram.com/p`, `/reel`, `/tv` | `ddinstagram.com` (`instagramez.com`) |
| `tiktok.com/@user/video/...` (and `/photo/`) | `tnktok.com` (`vxtiktok.com`) |
| `reddit.com` post links (incl. `/s/` share links) | `rxddit.com` (`vxreddit.com`) |
| `bsky.app` posts | `fxbsky.app` |
| `pixiv.net` artworks | `phixiv.net` |

Rules:

- Only the **host** is replaced. Path, query and fragment are kept as they are
  (it pairs well with a tracking-parameter cleaner such as ClearURLs).
- URLs inside `` `code` `` spans, code blocks and inside `<...>` (Discord's
  no-embed syntax) are left alone.
- Links already on a mirror domain, look-alike hosts, and URLs with a port or
  user info are never touched.
- The rewrite runs locally in the composer's outgoing transform. It is pure:
  no network, no storage, no automatic sending. The text you see in the
  composer is what the plugin changes when you press Enter.

## Message menu: "Copy fixed link"

Right-click a message and pick **Copy fixed link** to copy the mirror version of
every supported link in it (one per line). Handy for links you received. The item
only appears on messages that contain a link; if none of them is supported you
get a short toast.

## Settings

| Setting | Default | Meaning |
|---|---|---|
| Fix links | on | Master switch for outgoing rewriting |
| Only when the message is just the link | off | Rewrite only if the message consists of nothing but links |
| Show a notice after fixing links | on | Toast such as "2 links fixed for embeds" after a send that rewrote links |
| X / Twitter, Instagram, TikTok, Reddit, Bluesky, Pixiv | on | One switch per site |
| X / Twitter, Instagram, TikTok, Reddit service | first listed | Which mirror to use |

The menu action ignores the master switch and "only link" (you asked for it) but
respects the per-site switches and the chosen mirror.

## Permissions

- `transform_outgoing`: to rewrite the text you are about to send.
- `clipboard`: for "Copy fixed link" (only when you pick that menu item).

No network access, no message reading, no storage.

Messages and toasts are shown in English or Spanish, following Ferrocord's
language. **Requires Ferrocord 0.23.0 or newer** (notice toast and menu `when`
filters).

## Install

Download `fixembeds-<version>.ferroplug` (and check it against the `.sha256`)
from the [Releases](../../releases) page, then in Ferrocord open
**User Settings -> Plugins -> Install from file** (or drop it into the plugins
folder) and enable it.

## Build

```sh
rustup target add wasm32-unknown-unknown
./build.sh        # dist/fixembeds-<version>.ferroplug + .sha256
cargo test        # unit tests (host); builds with the wasm first also run tests/wasm_instantiate.rs
```

## Disclaimer

The mirror services (fxtwitter / fixupx / vxtwitter, ddinstagram / instagramez,
tnktok / vxtiktok, rxddit / vxreddit, fxbsky, phixiv) are independent third-party
projects. They are **not affiliated with Ferrocord**, with this plugin or with
the original platforms, and may change, break or disappear at any time. Links
you send are fetched by their servers when Discord builds the preview, so only
use them if you are comfortable with that. Ferrocord itself is an unofficial
client; see its README for the Discord Terms of Service warning.

## License

MIT
