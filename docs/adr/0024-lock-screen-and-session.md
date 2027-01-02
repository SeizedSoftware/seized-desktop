# 24. A lock screen and a session of our own

## Context

With our own bar and home, the lock screen and the login still look like another desktop. Both are places where a mistake
is serious: one lets people in, or keeps the user out.

## Decision

**Lock screen.** `seized-desktop lock` uses the Wayland protocol `ext-session-lock`. The compositor hides everything and
keeps the keyboard until the lock screen says that it may stop. A lock screen that crashes therefore leaves the computer
locked, and a second program starts it again for as long as that takes.

Passwords go to PAM, as at the login. We never see whether one is right in any other way, and never write one down. PAM's
own rules for waiting after a wrong one count. The first of these that the computer has decides the rules:
`/etc/pam.d/seized-desktop`, `cosmic-greeter` and `login`. We install none.

It is off by default. COSMIC's lock screen stays in charge of sleep and of locking by itself after a while, as that is part
of its login screen and cannot be told to stand back. When ours cannot start, COSMIC's is asked to lock.

**Session.** `seized-desktop session` starts COSMIC's own session and our shell in it from the first moment. The login
screen offers it next to COSMIC, which stays as it was.

## Consequences

- Building needs `libpam0g-dev`. Every Linux desktop has the library itself.
- `iced::exit` and closing a window unlock in the library we draw with, so the lock screen uses neither.
- A login that asks for more than a password, such as a code, does not work here, and the screen says so. A fingerprint
  reader works as far as PAM asks for it before the password.
- COSMIC's own session program looks after the compositor, so we have nothing to keep up there. It also means that this is not
  a session without COSMIC.
