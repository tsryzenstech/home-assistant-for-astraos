<img src="app/icon.png" width="96" alt="">

# Home Assistant (for astraOS)

Your [Home Assistant](https://www.home-assistant.io) on [astraOS](https://github.com/tnuproject/astraos):
rooms, lights, climate, covers, media, cameras, scenes and sensors, in an app written in Lyra and drawn
by the system itself, with **Bubble Motion**, its springs.

> **Not affiliated with Home Assistant.** This is not an official app. The Open Home Foundation and Nabu
> Casa, Inc. neither made, approve nor support it. "Home Assistant" and its logo are trademarks of the
> Open Home Foundation; they are used here only to say which server the app connects to.

It speaks only with your own server, at the address that you give it.

## What it is made with

- The [WebSocket API](https://developers.home-assistant.io/docs/api/websocket) and the
  [REST API](https://developers.home-assistant.io/docs/api/rest) of
  [Home Assistant](https://github.com/home-assistant/core), as its documentation describes them. No code
  of Home Assistant is in the app.
- `engine/`, a small program in Rust that carries the messages between the app and the server, with
  [tungstenite](https://github.com/snapview/tungstenite-rs) and [rustls](https://github.com/rustls/rustls)
  (both MIT OR Apache-2.0).
- `app/`, the app itself, in Lyra.

## On phones

On a phone with astraOS it shows the pages of your own Home Assistant, dressed for a phone: a bar of its own below, back by the edge, downloads and
sharing with those of the system, and sign-in and history apart from the browser. The common half of such apps is
[mobile/clients/site](https://github.com/tnuproject/astraos/tree/mobile/mobile/clients/site) of astraOS; what is special to
this one is `app/phone/src/site.lyra`. It asks for
their address first and speaks with no other place.

## Building

GitHub Actions build the engine for x86_64 and 64-bit ARM (`.github/workflows/engine.yml`) and try it
with a real Home Assistant (`engine/try.py`). With the programs in `app/bin/linux-x86_64` and
`app/bin/linux-aarch64`,

    bash pack.sh OUT.apkg KEY

makes the package. `HOME_DEMO=1` starts the app with an invented home and without any connection.

## Licence

GNU GPL, version 3 or later. The icon belongs to the Open Home Foundation and is not covered by it.
