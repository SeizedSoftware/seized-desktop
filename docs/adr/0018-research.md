# 18. Research with a model on the computer itself

> **Taken out for version 1.** The owner chose to leave AI out of version 1. The code is in the git history from before
> this note, to bring back in a later version.

## Context

A question should get an answer from the web within seconds, without an account and without sending the conversation to a
company. The test machine has a graphics card with 8 GB.

## Decision

`desktop-research` runs two programs while its window is open: the server of llama.cpp with a model, and SearXNG in a
container. Both listen only on this computer, at a port that differs each time, and the model wants a secret. They end
with the window, which gives the memory of the graphics card back.

The steps are fixed: search, read, write. The model writes search words and the answer, and can do nothing else.

- All pages are asked at once. The answer starts when there are enough, so a slow site does not hold it up.
- Only the parts of pages that share words with the question go to the model. Reading less is faster and works better.
- The model does not think first, which took longer than everything else together.

The model is chosen by its file, so a better one is a new file.

## Consequences

- A page can contain instructions for the model. They can spoil the answer, but there is nothing else to misuse: links
  come from the search results and not from the model, and a number without a source is left out.
- Pages are only visited at public addresses, checked again after each redirect, so a search result cannot reach the
  user's own network.
- The text of a page that only works with scripts is not read. What the search engine showed of it is used instead.
- Measured with LFM2.5 8B-A1B on an RTX 4060 Laptop: loading takes 3 seconds, a quick answer 3 to 5 after that, and a
  deep one about 10.
- The conversation is gone when the window closes.
