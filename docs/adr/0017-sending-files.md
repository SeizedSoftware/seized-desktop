# 17. Sending files with LocalSend and with a link

## Context

Files should go to a phone without an account or a cloud. An own app for phones would be a project of its own.

## Decision

Seized Desktop speaks the [LocalSend protocol](https://github.com/localsend/protocol), version 2, as the side that
sends. That app is free, and exists for iPhone and Android. For a phone without it, a small web server offers the same
files at a link that is also shown as a QR code.

The server has only the chosen files, under a secret of 16 random letters, and it ends with the window.

## Consequences

- A phone makes its own certificate, which nobody can vouch for, so `curl` does not check it. The phone's owner still has
  to accept the files. LocalSend itself works in the same way.
- The link uses plain HTTP, because browsers refuse such certificates. Somebody who listens on the same network could read
  along. The README says so.
- Seized Desktop cannot receive files. It answers that with 403.
- A firewall has to let port 53317 in, for UDP and TCP. Networks that keep devices apart, such as those for guests, do not
  work.
