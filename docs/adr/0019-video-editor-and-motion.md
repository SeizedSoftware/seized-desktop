# 19. A video editor of parts, and windows that open by themselves

## Context

Trimming kept one stretch of a video. A recording usually has more than one moment to drop, sometimes a part of the screen
that should not be seen, and sometimes sound nobody needs. The windows also opened all at once, which looked unfinished.

## Decision

The video editor cuts a video into parts at the moments the user splits it. Each part is kept or left out; undo keeps the
earlier edits. Writing sends the kept parts, the crop and whether to keep the sound to `Video::export` as a `Cut`. The
pictures still come from GStreamer one by one: `videocrop` takes the crop before scaling, a picture is written when its
moment is in a kept part, and the sound of the kept parts is joined in the same order. So the joins and the crop are
exact, and the file is encoded only once.

Windows open in the same way: the panel grows out of the middle, the brackets lock on, a line sweeps down over a faint
grid, and the content appears from the top down. The canvases that draw this read the time when they draw, and ask for
the next frame until the opening is over, about a second. A window does not need a timer for it, and the widgets in it
stay the same while it opens, so nothing it remembers is lost.

## Consequences

- A left-out part is skipped while playing, so what plays is what is written.
- Exporting reads the video from the start up to the end of the last kept part, even when the first part starts late.
- A window that never redraws by itself still opens smoothly, and stops redrawing once it has opened.

## Addendum: the video card, and windows that fill the screen

OpenH264 managed about 18 pictures a second at 2560×1600, so a recording repeated pictures and stuttered. The encoder is
now the best one that works, found by encoding three tiny pictures with each: NVENC (`nvcudah264enc`), then VA-API, then
x264, then OpenH264. An element can exist without its driver, as the older `nvh264enc` does with this driver, so only
trying it tells. NVENC keeps up with 80 pictures a second at 2560×1600, so a recording on a video card has 60 a second,
and an export keeps the frame rate of the original. The editor's large picture was 640 pixels wide; it is now up to 1920,
kept as JPEG so that hundreds fit in memory.

Every framed window now fills the screen up to the same edge as the menu, so moving from the menu to a tool feels like one
program.
