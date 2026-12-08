# Changelog

## 1.1.0

- Toast after a send that rewrote links ("1 link fixed for embeds"); new
  setting "Show a notice after fixing links" turns it off.
- "Copy fixed link" only appears on messages that contain a link
  (`when = ["has_links"]`).
- Toasts follow the Ferrocord UI language (English / Spanish).
- Requires Ferrocord 0.23.0 or newer. Permissions are unchanged.

## 1.0.0

- Outgoing rewrite of X/Twitter, Instagram, TikTok, Reddit, Bluesky and Pixiv
  links to embed-fixing mirrors (host only, path and query kept).
- Per-site switches, mirror choice, master switch, "only when the message is
  just the link".
- Code spans/blocks, `<...>` links and links already on a mirror are skipped.
- Message menu action "Copy fixed link".
