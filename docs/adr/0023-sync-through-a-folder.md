# 23. Sync through a folder

## Context

Notes, snippets, own tools and setups should be the same on all computers of a user. Most people who want this have
something that keeps a folder the same already: Syncthing, Nextcloud, Dropbox or a shared disk.

## Decision

The user picks a folder, and Seized Desktop compares it with its own files every ten seconds. There is no account and no
server of ours. Three versions decide what happens to a file: the one here, the one in the folder, and the one both had
last time, kept in `~/.local/state/seized-desktop/sync`.

- Changed on one side: the other side gets it.
- Changed on both sides: both stay. One gets "other version" in its name.
- Deleted on one side and changed on the other: the change wins.
- Deleted elsewhere: it moves to the folder `deleted`, as a note the user deletes.

The folder itself is chosen for each computer, in `config.toml`, which is not synced.

## Consequences

- A folder that is empty because its disk is not there looks like one where everything was deleted. So a marker file has to
  be in it. Without that, the sync stops and says so.
- The files are as private as the folder is. They are not encrypted.
- Links and very large files are left out.
- A setup can name a wallpaper that is not on this computer. Everything else of the setup then still works.
