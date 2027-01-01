---
# `name` must match the directory (`home-assistant/`) — it's the stable
# system identifier, not a display field. Per-locale display strings
# live in `description` (below) and the markdown body. Don't translate
# this.
name: home-assistant
description: Controlla la tua casa intelligente con Home Assistant — accendi e spegni i dispositivi, imposta luminosità o temperatura, avvia le scene, controlla lo stato e chiedi dove si trovano le persone. Usa questa skill per qualsiasi richiesta di domotica o casa intelligente.
license: MIT
metadata:
  ari:
    id: dev.heyari.homeassistant
    version: "0.3.10"
    display_name: "Home Assistant"
    starter: "è tutto spento in casa"
    author: Ari core team
    homepage: https://github.com/ari-digital-assistant/ari-skills
    engine: ">=0.4"
    capabilities: [http, authorize, storage_kv]
    languages: [en, it]
    specificity: medium
    matching:
      # Pattern confrontati con l'input POST-NORMALIZZATO: minuscolo, con
      # apostrofi/elisioni sostituiti da uno spazio prima che l'engine
      # esegua la regex (`dov'è` → `dov è`). Gli accenti sopravvivono alla
      # normalizzazione, ma utenti e STT li omettono spesso: copriamo
      # entrambe le varianti (es. `dove? (e|è)`).
      #
      # A differenza dell'inglese, la normalizzazione italiana NON converte
      # i numeri scritti a lettere in cifre, quindi nessun pattern può
      # dipendere da `\d` ("imposta il soggiorno a ventuno gradi").
      patterns:
        # Comandi, dall'inizio della frase: "come si accende il bluetooth"
        # è una domanda per l'assistente, non un comando.
        # Solo se nominano un dispositivo: "spegni la sveglia" è della skill
        # Sveglia. Gli altri nomi li prendono gli esempi sotto.
        - regex: "^(ehi |ok )?(ari )?(per favore |per piacere )?(mi )?((puoi|potresti|riesci a|riusciresti a|vuoi|vorresti) )?(per favore )?(accendi|spegni|accendere|spegnere|accendimi|spegnimi) (il |la |lo |l |i |le |gli |tutte le |tutti i |tutti gli )?(.+ )?(luc[ei]|lampad[ae]|lampadin[ae]|faretti|led|porta|porte|portone|portoncino|cancell[oi]|garage|basculante|finestr[ae]|tapparell[ae]|tend[ae]|persian[ae]|scuri|serratur[ae]|lucernario|riscaldamento|termosifon[ei]|caldaia|termostato|temperatura|aria condizionata|condizionatore|climatizzatore|ventilator[ei]|stufa|tv|televisione|televisore|forno|piano cottura|bollitore|lavastoviglie|lavatrice|asciugatrice|ferro da stiro|macchina del caff(e|è)|irrigazione|irrigatori|prese?|aspirapolvere|purificatore|umidificatore|deumidificatore|cappa|proiettore|albero di natale|idromassaggio|pompa|tutto)\\b"
          weight: 0.9
        # Ancorato a luci e clima: da soli `abbassa`/`alza` sarebbero troppo
        # generici (es. "alza il volume").
        - regex: "^(ehi |ok )?(ari )?(per favore |per piacere )?(mi )?((puoi|potresti|riesci a|riusciresti a|vuoi|vorresti) )?(per favore )?(abbassa|alza|attenua|aumenta|riduci|abbassare|alzare|attenuare|aumentare|ridurre) (il |la |lo |l |i |le |gli )?(.+ )?(luc[ei]|lampad[ae]|lampadin[ae]|faretti|led|riscaldamento|termosifon[ei]|caldaia|termostato|temperatura|aria condizionata|condizionatore|climatizzatore|ventilator[ei]|stufa|luminosit(a|à))\\b"
          weight: 0.9
        # `su` è escluso di proposito: "metti la musica su spotify" non è
        # una richiesta di domotica.
        - regex: "^(ehi |ok )?(ari )?(per favore |per piacere )?(mi )?((puoi|potresti|riesci a|riusciresti a|vuoi|vorresti) )?(per favore )?(imposta|regola|metti|porta|impostare|regolare|mettere|portare) (il |la |lo |l |i |le |gli )?(.+ )?(luc[ei]|lampad[ae]|lampadin[ae]|faretti|led|riscaldamento|termosifon[ei]|caldaia|termostato|temperatura|aria condizionata|condizionatore|climatizzatore|ventilator[ei]|stufa|soggiorno|salotto|cucina|camera|cameretta|bagno|studio|ufficio|corridoio|ingresso|taverna|cantina|mansarda|soffitta|garage|casa|appartamento|luminosit(a|à))( .+)? (a|al|alla|allo|ai|alle)\\b"
          weight: 0.9
        - regex: "^(ehi |ok )?(ari )?(per favore |per piacere )?(mi )?((puoi|potresti|riesci a|riusciresti a|vuoi|vorresti) )?(per favore )?(apri|chiudi|blocca|sblocca|alza|abbassa|aprire|chiudere|bloccare|sbloccare|alzare|abbassare) (il |la |lo |l |i |le |gli )?(.+ )?(porta|porte|portone|portoncino|cancell[oi]|garage|basculante|finestr[ae]|tapparell[ae]|tend[ae]|persian[ae]|scuri|serratur[ae]|lucernario)\\b"
          weight: 0.95
        - regex: "^(ehi |ok )?(ari )?(per favore |per piacere )?(mi )?((puoi|potresti|riesci a|riusciresti a|vuoi|vorresti) )?(per favore )?(attiva|avvia|esegui|lancia|imposta|metti|attivare|avviare|eseguire|lanciare) (la |le |una )?(.+ )?scen[ae]\\b"
          weight: 0.95
        # Domande sulla casa solo se nominano qualcosa che c'è: "la porta del
        # garage è aperta", mai "il museo è aperto". In italiano lo stato è un
        # participio, prima o dopo il nome.
        - regex: "\\b(il |la |lo |l |i |le |gli )(.+ )?(luc[ei]|lampad[ae]|lampadin[ae]|faretti|led|porta|porte|portone|portoncino|cancell[oi]|garage|basculante|finestr[ae]|tapparell[ae]|tend[ae]|persian[ae]|scuri|serratur[ae]|lucernario|riscaldamento|termosifon[ei]|caldaia|termostato|temperatura|aria condizionata|condizionatore|climatizzatore|ventilator[ei]|stufa|tv|televisione|televisore|forno|piano cottura|bollitore|lavastoviglie|lavatrice|asciugatrice|ferro da stiro|macchina del caff(e|è)|irrigazione|irrigatori|prese?|aspirapolvere|purificatore|umidificatore|deumidificatore|cappa|proiettore|albero di natale|idromassaggio|pompa)( .+)? (e|è|sono|sta|stanno) (ancora )?(apert[oaie]|chius[oaie]|acces[oaie]|spent[oaie]|bloccat[oaie]|sbloccat[oaie])\\b"
          weight: 0.9
        - regex: "^(e|è|sono) (ancora |rimast[oaie] )?(apert[oaie]|chius[oaie]|acces[oaie]|spent[oaie]|bloccat[oaie]|sbloccat[oaie]) (il |la |lo |l |i |le |gli )(.+ )?(luc[ei]|lampad[ae]|lampadin[ae]|faretti|led|porta|porte|portone|portoncino|cancell[oi]|garage|basculante|finestr[ae]|tapparell[ae]|tend[ae]|persian[ae]|scuri|serratur[ae]|lucernario|riscaldamento|termosifon[ei]|caldaia|termostato|temperatura|aria condizionata|condizionatore|climatizzatore|ventilator[ei]|stufa|tv|televisione|televisore|forno|piano cottura|bollitore|lavastoviglie|lavatrice|asciugatrice|ferro da stiro|macchina del caff(e|è)|irrigazione|irrigatori|prese?|aspirapolvere|purificatore|umidificatore|deumidificatore|cappa|proiettore|albero di natale|idromassaggio|pompa)\\b"
          weight: 0.9
        - regex: "^(ho|abbiamo|hai|hanno|qualcuno ha) lasciato (il |la |lo |l |i |le |gli )(.+ )?(luc[ei]|lampad[ae]|lampadin[ae]|faretti|led|porta|porte|portone|portoncino|cancell[oi]|garage|basculante|finestr[ae]|tapparell[ae]|tend[ae]|persian[ae]|scuri|serratur[ae]|lucernario|riscaldamento|termosifon[ei]|caldaia|termostato|temperatura|aria condizionata|condizionatore|climatizzatore|ventilator[ei]|stufa|tv|televisione|televisore|forno|piano cottura|bollitore|lavastoviglie|lavatrice|asciugatrice|ferro da stiro|macchina del caff(e|è)|irrigazione|irrigatori|prese?|aspirapolvere|purificatore|umidificatore|deumidificatore|cappa|proiettore|albero di natale|idromassaggio|pompa)( .+)? (apert[oaie]|chius[oaie]|acces[oaie]|spent[oaie]|bloccat[oaie]|sbloccat[oaie])\\b"
          weight: 0.9
        - regex: "^(c (e|è) qualcuno|ci sono tutti|chi (c )?(e|è)) (a casa|in casa)\\b"
          weight: 0.9
        - regex: "^(e|è) tutto (spento|chiuso|a posto)( in casa)?\\b"
          weight: 0.9
        - regex: "\\b(temperatura|umidit(a|à)) (c (e|è) )?(in|nel|nella|nello|al|alla|a|dentro) (.+ )?(soggiorno|salotto|cucina|camera|cameretta|bagno|studio|ufficio|corridoio|ingresso|taverna|cantina|mansarda|soffitta|garage|casa|appartamento)\\b"
          weight: 0.9
        - regex: "\\bquanti gradi (ci sono|fa|fanno) (in|nel|nella|nello|al|alla|a|dentro) (.+ )?(soggiorno|salotto|cucina|camera|cameretta|bagno|studio|ufficio|corridoio|ingresso|taverna|cantina|mansarda|soffitta|garage|casa|appartamento)\\b"
          weight: 0.9
    # Phrases that clearly need this skill, so Ari can suggest it to someone
    # who hasn't installed it. Opt-in and deliberately narrow: an uninstalled
    # skill can't turn down a request, so these must not catch anything else.
    suggest:
      - "accendi le luci"
      - "spegni le luci"
      - "accendi la luce"
      - "spegni la luce"
      - "accendi le luci in {room}"
      - "spegni le luci in {room}"
      - "apri il garage"
      - "avvia la scena {scene}"
    examples:
      - text: "apri {cover}"
        weight: 0.95
      - text: "avvia la scena {scene}"
        weight: 0.95
      - text: "esegui la scena {scene}"
        weight: 0.95
      - text: "lancia la scena {scene}"
        weight: 0.95
      - text: "apri il portone"
        weight: 0.95
      - text: "accendi {entity}"
        weight: 0.95
      - text: "spegni {entity}"
        weight: 0.95
      - text: "puoi accendere {entity}"
        weight: 0.95
      - text: "puoi spegnere {entity}"
        weight: 0.95
      - text: "accendimi {entity}"
        weight: 0.95
      - text: "spegnimi {entity}"
        weight: 0.95
      - text: "vorrei che accendessi {entity}"
        weight: 0.95
      - text: "per favore accendi {entity}"
        weight: 0.95
      - text: "per favore spegni {entity}"
        weight: 0.75
      - text: "accendi {entity} grazie"
        weight: 0.95
      - text: "abbassa {entity}"
        weight: 0.95
      - text: "alza {entity}"
        weight: 0.95
      - text: "attenua {entity}"
        weight: 0.95
      - text: "abbassa {entity} al {percent} percento"
        weight: 0.95
      - text: "imposta {entity} al {percent} percento"
        weight: 0.75
      - text: "metti {entity} al {percent} percento"
        weight: 0.75
      - text: "riduci {entity} al {percent} percento"
        weight: 0.95
      - text: "chiudi {cover}"
        weight: 0.95
      - text: "puoi aprire {cover}"
        weight: 0.75
      - text: "puoi chiudere {cover}"
        weight: 0.95
      - text: "tira su {cover}"
        weight: 0.95
      - text: "tira giù {cover}"
        weight: 0.75
      - text: "imposta {room} a {temperature} gradi"
        weight: 0.75
      - text: "metti {room} a {temperature} gradi"
        weight: 0.75
      - text: "regola {room} a {temperature} gradi"
        weight: 0.95
      - text: "porta {room} a {temperature} gradi"
        weight: 0.95
      - text: "imposta il termostato a {temperature} gradi"
        weight: 0.95
      - text: "alza il riscaldamento"
        weight: 0.95
      - text: "abbassa il riscaldamento"
        weight: 0.95
      - text: "fa freddo alza il termostato a {temperature} gradi"
        weight: 0.95
      - text: "attiva la scena {scene}"
        weight: 0.95
      - text: "metti la scena {scene}"
        weight: 0.95
      - text: "la porta del garage è aperta"
        weight: 0.95
      - text: "la porta d'ingresso è chiusa"
        weight: 0.95
      - text: "è tutto spento in casa"
        weight: 0.95
      - text: "sono rimaste accese le luci"
        weight: 0.95
      - text: "chiudi a chiave la porta d'ingresso"
        weight: 0.95
      - text: "blocca la porta d'ingresso"
        weight: 0.95
      - text: "sblocca la porta d'ingresso"
        weight: 0.95
      - text: "dov'è {person}"
        weight: 0.95
      - text: "sai dov'è {person}"
        weight: 0.95
      - text: "mi dici dov'è {person}"
        weight: 0.95
      - text: "dove si trova {person}"
        weight: 0.95
      - text: "dove sono {person}"
        weight: 0.95
      - text: "accendi {entity} per favore"
        weight: 0.95
      - text: "spegni tutto"
        weight: 0.95
      - text: "accendi tutte le luci"
        weight: 0.95
      - text: "spegni {entity} adesso"
        weight: 0.95
      - text: "accendi anche {entity}"
        weight: 0.95
      - text: "spegni pure {entity}"
        weight: 0.95
      - text: "accendi le luci della cucina"
        weight: 0.95
      - text: "spegni la lampada della camera"
        weight: 0.75
      - text: "imposta il soggiorno a 21 gradi"
        weight: 0.6
      - text: "abbassa le luci del corridoio al 30 percento"
        weight: 0.85
      - text: "attiva la scena serata film"
        weight: 0.85
      - text: "dov'è keith"
        weight: 0.95
    settings:
      - key: base_url
        label: "URL di Home Assistant"
        type: text
        required: true
        keyboard: url
        help_text: "L'indirizzo che apri nel browser, ad esempio homeassistant.local oppure homeassistant.local:8123."
      - key: protocol
        label: "Connessione"
        type: select
        default: auto
        options:
          - value: auto
            label: "Automatica"
          - value: https
            label: "https"
          - value: http
            label: "http (solo rete di casa)"
        help_text: "Automatica usa https, oppure http se è quello che usa il tuo server sulla rete di casa."
      - key: sign_in
        label: "Accedi con Home Assistant"
        type: action
        depends_on: [base_url, protocol]
      - key: agent_id
        label: "Agente di conversazione"
        type: dynamic_select
        required: false
        depends_on: [base_url, protocol]
        help_text: "L'agente di Home Assistant che risponde. Se non ne scegli uno, risponde l'agente predefinito di Home Assistant."
      - key: token
        label: "Token di accesso a lunga durata"
        type: secret
        required: false
        validate: true
        depends_on: [base_url, protocol, token]
        collapsed_group: "Usa invece l'autenticazione con token"
        help_text: "Crea un token di accesso a lunga durata nel tuo profilo di Home Assistant (in fondo alla pagina) e incollalo qui."
    wasm:
      module: skill.wasm
      memory_limit_mb: 2
---

# Home Assistant

Collega Ari al tuo server Home Assistant. Le frasi di comando ("accendi le
luci della cucina", "imposta la camera a 21", "attiva la scena serata film")
vengono inoltrate all'API `conversation/process` di HA, che risolve entità e
aree e risponde nella tua lingua. "Dov'è <persona>?" viene gestita leggendo
lo stato dell'entità `person.*` corrispondente. La posizione delle persone
viene letta direttamente, quindi funziona a prescindere da quali entità sono
esposte agli assistenti vocali.

A Home Assistant arrivano solo i comandi e le domande sulla casa. Tutto il
resto, domande generiche comprese, va al tuo assistente, anche quando
l'agente di conversazione di Home Assistant è un modello linguistico che
risponderebbe.

**Configurazione:** inserisci l'indirizzo con cui apri Home Assistant nel
browser (ad es. `homeassistant.local`, `homeassistant.local:8123` oppure il tuo
indirizzo Nabu Casa), poi accedi oppure incolla un token di accesso a lunga
durata dalla pagina del tuo profilo HA. Ari capisce se un indirizzo della rete
di casa usa `http` o `https`; per scegliere tu, usa Connessione. Le connessioni
`http` restano sempre sulla rete di casa. Un indirizzo `.local` o con IP di rete
locale funziona solo quando il dispositivo è collegato alla rete di casa; per
controllarla da fuori usa un indirizzo Nabu Casa o un URL HTTPS esterno.
