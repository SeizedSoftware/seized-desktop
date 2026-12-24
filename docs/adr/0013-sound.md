# ADR 0013: Sound is recorded beside the picture

**Status:** proposed

## Context

A recording needs the sound of the computer, the microphone or both. The frames go to `gst-launch-1.0` as a separate process
(ADR 0008). Feeding live sound into that same process ties two clocks together: when one is late, the other waits or drops.

## Decision

- A second GStreamer process reads the sound, and Seized Desktop writes it to an unnamed temporary file. It starts at
  the first frame, and gaps become silence, so sound and picture have the same length.
- When the recording ends, the sound is encoded and joined with the finished video, without encoding the picture again.
- The computer's sound is on by default and the microphone is off: nobody should be recorded without having asked for it.

## Consequences

- Raw sound takes about 11 MB per minute in the temporary folder while recording.
- If joining fails, the video without sound is still there.
- A GIF has no sound.
