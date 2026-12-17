---
name: claude
license: MIT
description: >
  Usa Claude di Anthropic per rispondere a domande generali. Richiede una chiave API da console.anthropic.com. Le tue domande vengono inviate ai server di Anthropic.
metadata:
  ari:
    id: dev.heyari.assistant.claude
    version: "0.6.1"
    display_name: "Claude"
    type: assistant
    author: Ari Project
    homepage: https://github.com/ari-digital-assistant/ari
    engine: ">=0.1"
    languages: [en, it]
    examples:
      - text: "ask claude why the sky is blue"
      - text: "ask claude what the capital of France is"
      - text: "tell claude to write me a poem"
      - text: "use claude to summarise this"
      - text: "ask anthropic how photosynthesis works"
      - text: "claude what's the weather like on Mars"
      - text: "hey ask claude something for me"
      - text: "can you ask claude to explain quantum computing"
      - text: "get claude to help me with this"
      - text: "ask claude for a joke"
      - text: "use claude to draft an email"
      - text: "ask claude what the time is in Tokyo"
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
      aliases: [claude, anthropic]
      api:
        endpoint: https://api.anthropic.com/v1/messages
        auth: header
        auth_header: x-api-key
        auth_config_key: api_key
        model_provider: anthropic
        tier_config_key: tier
        default_models:
          fast: claude-haiku-4-5
          balanced: claude-sonnet-5
          smartest: claude-opus-5
        # Only read by engines predating `tier_config_key`; those send
        # `temperature` unconditionally, so this must be a model that
        # accepts it. Tier-aware engines use `default_models` above.
        default_model: claude-sonnet-4-6
        request_format: anthropic
        api_version: "2023-06-01"
        api_version_header: anthropic-version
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
        response_path: "content[0].text"
        # Adaptive thinking is on by default on every model this skill can
        # resolve to, and max_tokens caps thinking and answer together — the
        # engine's 256 default leaves nothing for the answer once the model
        # reasons at all, and replies arrive truncated mid-sentence.
        max_tokens: 2048
        # The basic search tool works on every model the tiers resolve to,
        # Haiku 4.5 included. A few searches answer a spoken question and
        # keep the turn inside one request. Engines from before
        # `web_search` ignore this block.
        web_search:
          tool:
            type: web_search_20250305
            name: web_search
            max_uses: 3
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

# Claude (Italiano)

Usa l'API Claude di Anthropic per rispondere a domande di cultura generale.

Hai bisogno di una chiave API — ottienila su https://console.anthropic.com/settings/keys.
Le domande vengono inviate ai server di Anthropic; consulta la loro informativa sulla privacy per i dettagli.
