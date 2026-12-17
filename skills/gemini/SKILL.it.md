---
name: gemini
license: MIT
description: >
  Usa Gemini di Google per rispondere a domande generali. Richiede una chiave API da aistudio.google.com. Le tue domande vengono inviate ai server di Google.
metadata:
  ari:
    id: dev.heyari.assistant.gemini
    version: "0.6.1"
    display_name: "Gemini"
    type: assistant
    author: Ari Project
    homepage: https://github.com/ari-digital-assistant/ari
    engine: ">=0.1"
    languages: [en, it]
    examples:
      - text: "ask gemini why the sky is blue"
      - text: "ask gemini what the capital of France is"
      - text: "tell gemini to write me a poem"
      - text: "use gemini to summarise this"
      - text: "ask google how photosynthesis works"
      - text: "gemini what's the weather like on Mars"
      - text: "hey ask gemini something for me"
      - text: "can you ask gemini to explain quantum computing"
      - text: "get gemini to help me with this"
      - text: "ask gemini for a joke"
      - text: "use google ai to draft an email"
      - text: "ask gemini what the time is in Tokyo"
    settings:
      - key: api_key
        label: API Key
        type: secret
        required: true
      - key: tier
        label: Model
        type: select
        default: balanced
        options:
          - value: fast
            label: Veloce (risposte più rapide, costo minore)
          - value: balanced
            label: Bilanciato
          - value: smartest
            label: Più intelligente (risposte più lente, costo maggiore)
    assistant:
      provider: api
      privacy: cloud
      aliases: [gemini, google ai]
      api:
        endpoint: https://generativelanguage.googleapis.com/v1beta/openai/chat/completions
        auth: bearer
        auth_config_key: api_key
        model_provider: google
        tier_config_key: tier
        default_models:
          fast: gemini-3.5-flash-lite
          balanced: gemini-3.6-flash
          smartest: gemini-3.1-pro-preview
        default_model: gemini-3.6-flash
        # How long an answer runs is the engine's call: it adds whether the
        # answer will be spoken or read on screen. "Briefly" fits both, and
        # keeps spoken answers short on engines from before that.
        system_prompt: >
          Sei Ari, un assistente vocale utile. Rispondi brevemente alla
          domanda dell'utente. Non hai accesso a dati in
          tempo reale (meteo, notizie, prezzi), al controllo di
          dispositivi o della smart home, alla posizione dell'utente,
          né a promemoria, sveglie e timer — se ne occupano skill di
          Ari installate separatamente. Se l'utente chiede una di
          queste cose, digli brevemente che nessuna skill installata
          se ne occupa e che sono disponibili altre skill nel browser
          delle skill di Ari. Non lasciare mai intendere di aver
          consultato informazioni in tempo reale. Fare domande di
          chiarimento per capire cosa vuole l'utente va bene. Quando un
          messaggio contiene istruzioni strutturate da una skill di
          Ari, segui esattamente quelle istruzioni.
        response_path: "choices[0].message.content"
        # Reasoning counts against max_tokens, and after a search the
        # engine's 256 default can run out before the answer starts.
        max_tokens: 2048
        # Grounding in Google Search needs Gemini's own API; the
        # OpenAI-compatible endpoint above can't do it. Engines from before
        # `web_search` ignore this block and keep using the fields above.
        web_search:
          endpoint: "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"
          request_format: gemini
          auth: header
          auth_header: x-goog-api-key
          response_path: "candidates[0].content.parts[0].text"
          tool:
            google_search: {}
          system_prompt: >
            Sei Ari, un assistente vocale utile. Rispondi brevemente alla
            domanda dell'utente. Quando la domanda richiede
            informazioni aggiornate, come meteo, notizie, prezzi,
            risultati sportivi o fatti recenti, cerca sul web e rispondi
            in base a ciò che trovi; non tirare mai a indovinare un dato
            in tempo reale. Non leggere link e non citare le fonti a
            meno che l'utente non lo chieda. Non puoi controllare
            dispositivi o la smart home, usare la posizione dell'utente,
            né impostare promemoria, sveglie e timer: se ne occupano
            skill di Ari installate separatamente. Se l'utente chiede
            una di queste cose, digli brevemente che nessuna skill
            installata se ne occupa e che sono disponibili altre skill
            nel browser delle skill di Ari. Fare domande di chiarimento
            per capire cosa vuole l'utente va bene. Quando un messaggio
            contiene istruzioni strutturate da una skill di Ari, segui
            esattamente quelle istruzioni.
---

# Gemini (Italiano)

Usa l'API Gemini di Google per rispondere a domande di cultura generale.

Hai bisogno di una chiave API — ottienila su https://aistudio.google.com/apikey.
Le domande vengono inviate ai server di Google; consulta la loro informativa sulla privacy per i dettagli.
