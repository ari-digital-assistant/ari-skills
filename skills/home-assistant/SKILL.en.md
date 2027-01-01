---
name: home-assistant
description: Controls your Home Assistant smart home — turn devices on and off, set brightness or temperature, run scenes, check status, and ask where people are. Use for any smart-home or home-automation request.
license: MIT
metadata:
  ari:
    id: dev.heyari.homeassistant
    version: "0.3.12"
    display_name: "Home Assistant"
    starter: "is anyone home"
    author: Ari core team
    homepage: https://github.com/ari-digital-assistant/ari-skills
    engine: ">=0.4"
    capabilities: [http, authorize, storage_kv]
    languages: [en, it]
    specificity: medium
    matching:
      patterns:
        # Commands, from the start of what was said: "how do I turn on
        # Bluetooth" is a question for the assistant, not a command.
        # Only when they name a device: "turn off the pasta timer" is the
        # Timer skill's. Any other name is caught by the examples below,
        # where other skills' own phrases outrank these.
        - regex: "^(hey |ok |okay )?(ari )?(please )?((can|could|would|will) you (please )?)?(turn|switch|shut|power) (on|off) (the |my |all the |all |both )?(.+ )?(lights?|lamps?|bulbs?|spots|spotlights|leds?|led strip|doors?|garage|gates?|windows?|blinds|curtains|shutters|shades|awning|skylight|heating|heat|heater|boiler|radiators?|thermostat|temperature|ac|aircon|air con|air conditioning|fans?|tv|telly|television|oven|hob|kettle|dishwasher|washing machine|washer|dryer|tumble dryer|iron|coffee machine|sprinklers?|plugs?|sockets?|hoover|vacuum|purifier|humidifier|dehumidifier|extractor|projector|christmas tree|hot tub|pump|locks?)\\b"
          weight: 0.9
        - regex: "^(hey |ok |okay )?(ari )?(please )?((can|could|would|will) you (please )?)?(turn|switch|power|put) (the |my |all the |all |both )?(.+ )?(lights?|lamps?|bulbs?|spots|spotlights|leds?|led strip|doors?|garage|gates?|windows?|blinds|curtains|shutters|shades|awning|skylight|heating|heat|heater|boiler|radiators?|thermostat|temperature|ac|aircon|air con|air conditioning|fans?|tv|telly|television|oven|hob|kettle|dishwasher|washing machine|washer|dryer|tumble dryer|iron|coffee machine|sprinklers?|plugs?|sockets?|hoover|vacuum|purifier|humidifier|dehumidifier|extractor|projector|christmas tree|hot tub|pump|locks?)( .+)? (on|off)( in the .+| please| for me)?$"
          weight: 0.9
        - regex: "^(hey |ok |okay )?(ari )?(please )?((can|could|would|will) you (please )?)?(turn|switch|shut|power) ((on|off) everything|everything (on|off))\\b"
          weight: 0.9
        - regex: "^(hey |ok |okay )?(ari )?(please )?((can|could|would|will) you (please )?)?(dim|brighten|darken)( (the|my|all|it|everything|down|up)\\b| (.+ )?(lights?|lamps?|bulbs?|spots|spotlights|leds?|led strip)\\b)"
          weight: 0.9
        - regex: "^(hey |ok |okay )?(ari )?(please )?((can|could|would|will) you (please )?)?(set|change|adjust|put) (the|my|all the) (.+ )?(lights?|lamps?|bulbs?|spots|spotlights|leds?|led strip|heating|heat|heater|boiler|radiators?|thermostat|temperature|ac|aircon|air con|air conditioning|fans?|doors?|garage|gates?|windows?|blinds|curtains|shutters|shades|awning|skylight|room|kitchen|bedroom|lounge|office|hall|hallway|landing|garage|loft|attic|bathroom|study|nursery|conservatory|basement|cellar|utility|house|flat|apartment|brightness|colou?r)( .+)? (to|at)\\b"
          weight: 0.9
        # Above the Open skill's 0.9, which takes "open the garage door"
        # for an app when it has no list of the apps installed.
        - regex: "^(hey |ok |okay )?(ari )?(please )?((can|could|would|will) you (please )?)?(open|close|shut|lock|unlock|raise|lower|pull up|pull down|roll up|roll down) (the |my |all the |both )?(.+ )?(doors?|garage|gates?|windows?|blinds|curtains|shutters|shades|awning|skylight|locks?)\\b"
          weight: 0.95
        - regex: "^(hey |ok |okay )?(ari )?(please )?((can|could|would|will) you (please )?)?(activate|run|start|trigger|play|turn on|set) (the |a |my )?(.+ )?scene\\b"
          weight: 0.95
        - regex: "^(hey |ok |okay )?(ari )?(please )?((can|could|would|will) you (please )?)?(make|get) (it|the .+|this room|in here) (a bit |a little |a lot |slightly |much )?(warmer|cooler|colder|hotter|brighter|darker|dimmer)\\b"
          weight: 0.9
        - regex: "^(hey |ok |okay )?(ari )?(please )?((can|could|would|will) you (please )?)?(turn|crank|bump|put) (up|down) (the |my )?(.+ )?(heating|heat|heater|boiler|radiators?|thermostat|temperature|ac|aircon|air con|air conditioning|fans?|lights?|lamps?|bulbs?|spots|spotlights|leds?|led strip)\\b"
          weight: 0.9
        - regex: "^(hey |ok |okay )?(ari )?(please )?((can|could|would|will) you (please )?)?(turn|crank|bump|put) (the |my )?(.+ )?(heating|heat|heater|boiler|radiators?|thermostat|temperature|ac|aircon|air con|air conditioning|fans?|lights?|lamps?|bulbs?|spots|spotlights|leds?|led strip) (up|down)\\b"
          weight: 0.9
        # Questions about the home only when they name something in it:
        # "is the garage door open", never "is the museum open".
        - regex: "^(is|are) (the|my|any of the|all the|any|both) (.+ )?(lights?|lamps?|bulbs?|spots|spotlights|leds?|led strip|doors?|garage|gates?|windows?|blinds|curtains|shutters|shades|awning|skylight|heating|heat|heater|boiler|radiators?|thermostat|temperature|ac|aircon|air con|air conditioning|fans?|tv|telly|television|oven|hob|kettle|dishwasher|washing machine|washer|dryer|tumble dryer|iron|coffee machine|sprinklers?|plugs?|sockets?|hoover|vacuum|purifier|humidifier|dehumidifier|extractor|projector|christmas tree|hot tub|pump|locks?)( .+)? (still )?(on|off|open|closed|shut|locked|unlocked|running)\\b"
          weight: 0.9
        - regex: "^did (i|we|you|someone|somebody|anyone) leave (the|my|any) (.+ )?(lights?|lamps?|bulbs?|spots|spotlights|leds?|led strip|doors?|garage|gates?|windows?|blinds|curtains|shutters|shades|awning|skylight|heating|heat|heater|boiler|radiators?|thermostat|temperature|ac|aircon|air con|air conditioning|fans?|tv|telly|television|oven|hob|kettle|dishwasher|washing machine|washer|dryer|tumble dryer|iron|coffee machine|sprinklers?|plugs?|sockets?|hoover|vacuum|purifier|humidifier|dehumidifier|extractor|projector|christmas tree|hot tub|pump|locks?)( .+)? (on|off|open|closed|shut|locked|unlocked|running)\\b"
          weight: 0.9
        - regex: "^(is (anyone|anybody|everyone|everybody|someone|somebody)|who is) (at )?home\\b"
          weight: 0.9
        - regex: "\\b(temperature|humidity|how (warm|hot|cold|humid) is it) (in|on|of) the (.+ )?(room|kitchen|bedroom|lounge|office|hall|hallway|landing|garage|loft|attic|bathroom|study|nursery|conservatory|basement|cellar|utility|house|flat|apartment)\\b"
          weight: 0.9
        - regex: "\\b(temperature|humidity|how (warm|hot|cold|humid) is it) (upstairs|downstairs|inside|indoors|in here|at home)\\b"
          weight: 0.9
        - regex: "\\bhow (warm|hot|cold|humid) is (the|my) (.+ )?(room|kitchen|bedroom|lounge|office|hall|hallway|landing|garage|loft|attic|bathroom|study|nursery|conservatory|basement|cellar|utility|house|flat|apartment)\\b"
          weight: 0.9
    # Phrases that clearly need this skill, so Ari can suggest it to someone
    # who hasn't installed it. Opt-in and deliberately narrow: an uninstalled
    # skill can't turn down a request, so these must not catch anything else.
    suggest:
      - "turn on the lights"
      - "turn off the lights"
      - "turn on the {room} lights"
      - "turn off the {room} lights"
      - "dim the {room} lights"
      - "open the garage door"
      - "close the garage door"
      - "run the {scene} scene"
    examples:
      - text: "open the {room} blinds"
        weight: 0.95
      - text: "run the good morning scene"
        weight: 0.85
      - text: "start the bedtime scene"
        weight: 0.95
      - text: "open the garage door"
        weight: 0.95
      # Any name at all, so these sit below other skills' own phrases
      # ("turn the music off" is Music's).
      - text: "turn on {entity}"
        weight: 0.9
      - text: "turn off {entity}"
        weight: 0.9
      - text: "turn {entity} on"
        weight: 0.9
      - text: "turn {entity} off"
        weight: 0.9
      - text: "switch on {entity}"
        weight: 0.95
      - text: "switch off {entity}"
        weight: 0.95
      - text: "turn on the {room} lights"
        weight: 0.95
      - text: "turn off the {room} lights"
        weight: 0.95
      - text: "dim the {room} lights"
        weight: 0.95
      - text: "dim the {room} lights to {percent} percent"
        weight: 0.95
      - text: "brighten the {room} lights"
        weight: 0.95
      - text: "set the {room} lights to {percent} percent"
        weight: 0.95
      - text: "set the {room} to {temperature} degrees"
        weight: 0.95
      - text: "set the thermostat to {temperature} degrees"
        weight: 0.95
      - text: "turn the heating up to {temperature}"
        weight: 0.95
      - text: "make it {temperature} degrees in the {room}"
        weight: 0.95
      - text: "put the {room} lights on"
        weight: 0.95
      - text: "can you switch off {entity}"
        weight: 0.95
      - text: "close the {room} blinds"
        weight: 0.95
      - text: "lock the front door"
        weight: 0.95
      - text: "unlock the front door"
        weight: 0.95
      - text: "is {entity} on"
        weight: 0.55
      - text: "is {entity} still on"
        weight: 0.95
      - text: "did i leave {entity} on"
        weight: 0.6
      - text: "turn {entity} back on"
        weight: 0.6
      - text: "shut off {entity}"
        weight: 0.95
      - text: "kill the {entity}"
        weight: 0.95
      - text: "lights on in the {room}"
        weight: 0.95
      - text: "lights off in the {room}"
        weight: 0.95
      - text: "turn the {room} lights down a bit"
        weight: 0.85
      - text: "turn the {room} lights right down"
        weight: 0.95
      - text: "set the brightness of the {room} lights to {percent} percent"
        weight: 0.95
      - text: "drop the temperature to {temperature}"
        weight: 0.95
      - text: "bump the thermostat up to {temperature}"
        weight: 0.95
      - text: "cool the {room} down to {temperature}"
        weight: 0.95
      - text: "warm the {room} up to {temperature}"
        weight: 0.95
      - text: "activate movie night scene"
        weight: 0.95
      - text: "set the scene for movie night"
        weight: 0.95
      - text: "is the garage door open"
        weight: 0.95
      - text: "close the garage door"
        weight: 0.95
      - text: "where is dad"
        weight: 0.95
      - text: "where is mum"
        weight: 0.95
      - text: "where is everyone"
        weight: 0.95
      # Anyone at all: the skill passes on a name Home Assistant doesn't
      # know, so "where is Paris" goes on to the assistant.
      - text: "where is {person}"
        weight: 0.95
      - text: "where are {person}"
        weight: 0.95
      - text: "is anyone home"
        weight: 0.95
      - text: "turn everything off"
        weight: 0.75
      - text: "turn all the lights off"
        weight: 0.85
      - text: "turn off all the lights downstairs"
        weight: 0.95
      - text: "switch the {room} lamp on"
        weight: 0.95
      - text: "can you dim {entity}"
        weight: 0.95
      - text: "put {entity} on"
        weight: 0.6
      - text: "set {entity} to {percent} percent"
        weight: 0.75
      - text: "turn the fan on in the {room}"
        weight: 0.95
      - text: "is the {room} light on"
        weight: 0.95
      - text: "turn on the kitchen lights"
        weight: 0.95
      - text: "turn off the bedroom lamp"
        weight: 0.85
      - text: "set the living room to 21 degrees"
        weight: 0.75
      - text: "dim the hallway lights to 30 percent"
        weight: 0.95
      - text: "where is keith"
        weight: 0.6
    settings:
      - key: base_url
        label: "Home Assistant URL"
        type: text
        required: true
        keyboard: url
        help_text: "The address you open in your browser, such as homeassistant.local or homeassistant.local:8123."
      - key: protocol
        label: "Connection"
        type: select
        default: auto
        options:
          - value: auto
            label: "Automatic"
          - value: https
            label: "https"
          - value: http
            label: "http (home network only)"
        help_text: "Automatic uses https, or http if that's what your server has on your home network."
      - key: sign_in
        label: "Sign in with Home Assistant"
        type: action
        depends_on: [base_url, protocol]
      - key: agent_id
        label: "Conversation agent"
        type: dynamic_select
        required: false
        depends_on: [base_url, protocol]
        help_text: "The Home Assistant agent that answers. With none chosen, Home Assistant's default agent does."
      - key: token
        label: "Long-lived access token"
        type: secret
        required: false
        validate: true
        depends_on: [base_url, protocol, token]
        collapsed_group: "Use token authentication instead"
        help_text: "Create a long-lived access token in your Home Assistant profile (bottom of the page) and paste it here."
    wasm:
      module: skill.wasm
      memory_limit_mb: 2
---

# Home Assistant

Bridges Ari to your Home Assistant server. Control utterances ("turn on the
kitchen lights", "set the bedroom to 21", "activate movie night") are forwarded
to HA's `conversation/process` API, which resolves the entities/areas and
replies in your language. "Where is <person>?" is answered by reading the
matching `person.*` entity's state. Person location is read directly, so it
works regardless of which entities are exposed to voice assistants.

Only commands and questions about your home reach Home Assistant. Anything
else, general questions included, goes to your assistant, even when Home
Assistant's conversation agent is a language model that would answer it.

**Setup:** enter the address you open Home Assistant at in your browser (e.g.
`homeassistant.local`, `homeassistant.local:8123` or your Nabu Casa URL), then
sign in or paste a long-lived access token from your HA profile page. Ari works
out whether a home network address needs `http` or `https`; set Connection to
choose yourself. Plain `http` only ever goes to your home network.
A `.local` or LAN-IP address only works when your device is on the home
network; use a Nabu Casa or external HTTPS URL for control while away.
