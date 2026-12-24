# Security

Do not put the details of a security problem in a public issue. Open an issue that only says you found one, and you get
a private way to send the rest.

## What Seized Desktop touches

- **Clipboard history** is off until you turn it on. It lives in `XDG_RUNTIME_DIR` (in memory, readable only by you, gone
  when you log out) and skips what password managers mark as secret.
- **Send files** opens a web server on your local network while its window is open. It gives only the chosen files, only
  to someone with the random link, and receives nothing. The link page is not encrypted.
