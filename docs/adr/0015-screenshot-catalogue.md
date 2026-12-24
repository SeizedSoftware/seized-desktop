# 15. The screenshot catalogue

## Context

Screenshots pile up in a folder under names that only say when they were taken. The user wants to find one back by what is
in it, and to sort them.

## Decision

- The screenshots folder is the catalogue. There is no import, and no second copy: a picture that another program adds or
  removes is simply there or gone.
- Labels, stars and the recognized text are in one file, `catalogue.toml` in Seized Desktop's data folder, under the
  name of the picture. It is readable for the user only, because it can hold anything that was on the screen.
- Text is read with Tesseract, one picture at a time, and only while the window is open. There is no helper in the
  background for it.
- Deleting moves a picture to the desktop's trash, so it can also be undone later in the file manager.

## Consequences

- Renaming a picture outside Seized Desktop loses its labels.
- The first time, a large folder takes a while before all of it can be searched: about a second for each picture.
- Text of a picture that is gone is forgotten the next time the catalogue opens. Labels are kept, in case the folder is on a
  disk that is not connected.
- Files on another disk than the home folder cannot be moved to the trash. Seized Desktop says so and leaves them.
