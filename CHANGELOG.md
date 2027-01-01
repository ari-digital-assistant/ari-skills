# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- home-assistant 0.3.11: a server with a bare name, such as `homeassistant:8123`, counts as
  on your home network, so it works over http too. This needs an Ari newer than 1.0.1,
  whose engine refuses it; on 1.0.1 the skill says to use an IP address, .local or .lan.
- home-assistant 0.3.10: an address on your home network works without typing "http://",
  which a new Home Assistant needs and browsers hide. Connection chooses http or https
  yourself. When Ari can't connect it shows the address it tried, and says so when it
  won't use http because the address isn't on your home network.
- message 0.2.14: Matrix messages can go through Element in Loft, on a computer, which can
  write to encrypted chats. Choose it under Send Matrix messages; Ari always reads these
  back, with the person's username and server.
- message 0.2.13: on a computer, WhatsApp, Telegram, Slack and Messenger messages go
  through Loft's Connected Apps when it's connected to Ari. A skill's answer can carry
  `find_chat`, a person to look up in such an app, and gets the chats it has with them;
  older engines ignore it.
- message 0.2.13: more ways to name the app: "messenger gail hello", "send gail a
  messenger message saying hello", "send a whatsapp to gail saying hello". A message that
  mentions a text or an email no longer loses who it's for.
- message 0.2.12: on a computer with no phone paired, Ari says a text needs one before
  asking what to say or whether to send it. A skill's question can carry `sends_by`, the
  messaging service it leads to sending by; older engines ignore it.
- message 0.2.11: email asks for an address your contacts don't have, instead of giving
  up. Remember addresses, off until you turn it on, keeps the ones you type for next
  time, and Forget addresses clears them. An address can also go in the request: "email
  gail@example.com …".
- Linux screenshots for every skill that runs on Ari for Linux (all but message), under
  `screenshots/linux/`, so it shows its own instead of the phone's. Patch bumps: alarm
  0.1.5, chatgpt 0.6.2, claude 0.6.2, coin-flip 0.1.3, counter 0.1.3, gemini 0.6.2,
  github-zen 0.1.4, home-assistant 0.3.9, music 0.3.4, navigation 0.2.2, reminder 0.5.4,
  timer 0.2.7, wasm-echo 0.1.2, weather 0.2.5.
- `index.json` carries each skill's `engine` range, so Ari can leave out a skill it
  can't run without downloading it
  ([ari-android#59](https://github.com/ari-digital-assistant/ari-android/issues/59)).
  `reference-manifest.md` explains choosing `engine` against the skill API version,
  0.6, and the templates and tutorial ask for `">=0.6"` rather than `">=0.3,<0.4"`,
  which an Ari that checks the range would refuse.
- Proper names and starter phrases: every skill names itself for people
  (`display_name`: "Home Assistant", "Coin Flip", "ChatGPT"; "Testa o croce" in
  Italian), and all but the three assistants offer an empty conversation a phrase worth
  trying (`starter`: "set a timer for 5 minutes", "imposta un timer di 5 minuti").
  Patch bumps: alarm 0.1.4, chatgpt 0.6.1, claude 0.6.1, coin-flip 0.1.2, counter
  0.1.2, gemini 0.6.1, github-zen 0.1.3, home-assistant 0.3.6, message 0.2.6, music
  0.3.2, navigation 0.2.1, reminder 0.5.3, timer 0.2.6, wasm-echo 0.1.1, weather 0.2.4.
  Older apps ignore both fields.
- `index.json` carries each skill's `display_name`, and each locale's under
  `localizations`, when its manifest has one. `reference-manifest.md` documents
  `display_name` and `starter`.
- chatgpt 0.5.0, claude 0.5.0 and gemini 0.5.0 search the web for answers that need
  current information (weather, news, prices, scores) on engines that support
  `web_search`: ChatGPT through OpenAI's Responses API, Claude with Anthropic's web
  search tool (up to three searches a question), Gemini grounded in Google Search
  through its own API. Their instructions for those calls no longer say they have no
  live data. ChatGPT and Gemini allow 2,048 tokens, since reasoning counts against the
  limit. Older engines ignore the new block and answer as before.
- Suggest phrases: alarm 0.1.3, coin-flip 0.1.1, home-assistant 0.3.3, message 0.2.5,
  music 0.2.2, navigation 0.1.3, reminder 0.5.1, timer 0.2.3 and weather 0.2.3 list, in
  English and Italian, the phrases that clearly need them (`metadata.ari.suggest`), so
  Ari can offer them to someone who hasn't installed them. `index.json` carries the
  lists per language as `suggest`
  ([ari-android#44](https://github.com/ari-digital-assistant/ari-android/issues/44)).
- navigation 0.1.2: a Home address setting. "Take me home" and "portami a casa" go
  there in any maps app; left blank, turn-by-turn asks Google Maps for the home saved
  in the user's account.
- SDK: `Navigate::saved_home()`, which sets the navigate action's new `place: "home"`.
- timer 0.2.5: a timer set on a computer that moves to the user's paired phone becomes
  the phone's own timer, so "cancel the pasta timer" and the rest work on it there. Its
  card carries `adopt`, `aritimeradopt <ends> <created> <id> <name>`, which the phone's
  engine runs through the timer skill alone; the skill keeps the timer under the same id
  and answers with its card and notification, saying nothing. Engines without paired
  devices never send it.
- SDK: `Card::adopt(utterance)`, the card's new `adopt` field: the words that recreate
  the card in the same skill on another device.

### Changed

- chatgpt 0.6.0, claude 0.6.0 and gemini 0.6.0 answer briefly rather than in one short
  sentence, and leave the length to the engine, which now tells them whether an answer
  will be spoken or read on screen. A spoken answer is still one sentence; a typed one
  can run longer and use Markdown lists and bold text. Older engines tell them neither,
  and their answers stay brief.
- navigation 0.2.0: Navigation style starts as turn-by-turn, a route from where you
  are, instead of opening the default maps app. On Android, turn-by-turn uses Google
  Maps and falls back to the default maps app without it, as before. The help texts
  no longer describe only Android.
- home-assistant 0.3.4: the conversation agent setting is labelled "Conversation agent",
  with what choosing none does as its help text rather than in the label.

### Fixed

- home-assistant 0.3.12: signed in with the button, Ari no longer asks you to sign in
  again when it only can't reach Home Assistant, such as away from home or during a
  restart. It says so, with the address it tried, and keeps your sign-in.
- message 0.2.11: "send Gail an email", "a text" or "a WhatsApp" goes by the service you
  named. It went by the one set under Send messages with.
- message 0.2.10 sends on Matrix, Slack and Messenger once Ari may see your contacts. It
  looked the person up in the address book, which has no entry for those three, and
  answered "Gail isn't on slack." They go by the name you say, as they do without
  contacts.
- message 0.2.9 no longer writes unencrypted text into an end-to-end encrypted Matrix
  chat. It counted on the homeserver refusing such a message, and Synapse stores it
  instead, so the skill now reads the room's encryption state before every send and
  says the chat is encrypted when it is.
- alarm 0.1.5: each "Alarm set" card keeps its own time. They all had the same id, and a
  card whose id is already on screen replaces the one there, so setting a second alarm
  changed the first one's card. The alarms themselves were always right.
- weather 0.2.5: each place's cards stay its own. Asking about London and then Paris
  turned London's card into Paris. Asking about the same place again still updates its
  card.
- home-assistant 0.3.9: the conversation agent list loads when the skill is set up with a
  long-lived access token. The list's query brings no token, so the skill answered
  "isn't set up yet"; it now uses the saved one.
- music 0.3.3 asks for engine `">=0.6"`, the first skill API with the
  `media_service_details` import it calls, so an Ari without it no longer offers an
  update that can only fail
  ([ari-android#59](https://github.com/ari-digital-assistant/ari-android/issues/59)).
- home-assistant 0.3.5: when it can't reach your server, isn't signed in or can't read
  the reply, it marks its answer `_ari_unavailable`. A question no skill claimed then
  goes on to the assistant instead of getting "I couldn't reach Home Assistant." A
  smart-home command still says it couldn't. Needs an engine that knows the mark; older
  ones answer as before.
- reminder 0.5.2: its cards' styles are lowercase, as the envelope format has them, so
  the "Is this right?" card's Yes is the primary button, the partial card's Cancel is
  destructive and a low-confidence card is a warning. Written in capitals, they all fell
  back to the default.
- timer 0.2.4: a timer's Cancel button, on its card or its notification, cancels that
  timer. It used to say "cancel my timer", so with two unnamed timers running Ari asked
  which one and cancelled neither, though the card went. The buttons now send
  `aricanceltimer <id>`; a timer that has already finished gets "That timer has already
  finished.", or "Stopped your timer." while it is still ringing.
- `models.json`: ChatGPT's Fast and Balanced models (gpt-6-luna, gpt-6.1-terra) leave
  out `temperature`. models.dev says they take it, but the API rejects anything but the
  default with a 400, so every routing call and skill consultation through ChatGPT on
  those tiers failed. `build-models.sh` now omits sampling parameters for every OpenAI
  reasoning model, whatever models.dev says.
- music 0.2.1: Italian phrasings the manifest already listed now work. "Metti su Vasco
  Rossi" searched for "su vasco rossi"; "voglio ascoltare", "fammi sentire", "mettimi"
  and "puoi mettere" asked what to play; "più forte" never matched because the engine
  keeps the accent; "cambia canzone", "basta musica" and "torna alla canzone di prima"
  weren't recognised.
- timer 0.2.2: Italian works. The parser only knew English, so every Italian request
  ("imposta un timer per 5 minuti") reached the skill and got "non ho capito". It now
  reads Italian verbs, units, number words ("cinque", "ventitré"), "un quarto d'ora",
  "mezz'ora" and "un'ora e mezza", and names after the noun ("il timer pasta"), which the
  card's Italian cancel button relies on
  ([ari-android#35](https://github.com/ari-digital-assistant/ari-android/issues/35)).
- timer 0.2.2: the confirmation no longer capitalises mid-sentence ("Set A timer for 5
  minutes").
- navigation 0.1.1: the phrasings the manifests list now find the destination. 36 of
  the English examples and 41 of the Italian ones answered "Where would you like to
  go?", including "I want to go to Rome", "navigate home", "voglio andare a casa",
  "naviga verso Milano" and "accompagnami in ufficio".
- navigation 0.1.2: "start navigation to…" and "avvia il navigatore…" reach navigation
  instead of opening an app called "navigation to…".
