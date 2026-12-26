import type { Translated } from "./language";

const local = {
  en: {
    language: "Language",
    title: "Ask a local model",
    intro:
      "A small AI model on your own computer reads a short passage and answers whether it supports a statement about a person. Before the model starts, the policy decides whether the question may be asked at all.",
    requestTitle: "Request",
    load: "Load example",
    file: "Request file",
    model: "Model",
    fixture: "Scripted provider, no model",
    requestHelp:
      "The request includes the bounded source text, question, proposition, evidence references, and explicit policy. Keep references consistent when editing your source content.",
    requestJson: "Decision request JSON",
    downloadHelp:
      "The first run downloads the selected model and prepares SemIf. Later runs reuse local resources. Scoring sends no evidence to a remote model service.",
    run: "Run analysis",
    download: "Download result",
    resultTitle: "Result",
    full: "Full result and provenance",
    footer:
      "Model option scores are conditional probabilities. Belief soft truth is a heuristic, not a calibrated probability.",
    ready: "Ready to analyze. No model has been started.",
    loading: "Loading request…",
    running:
      "Preparing the model and analyzing… First setup can take several minutes; progress appears in the terminal.",
    complete: "Analysis complete.",
    disconnected: "Open the full session URL printed by cargo run -- workbench.",
    tooLarge: "Requests must be at most 1 MiB.",
    invalid: "Expected a belief_semantic_request@1 request with a supported provider.",
    failed: "Request failed",
    unknown: "The judgment is unknown. No belief was derived.",
    judgment: "Judgment",
    belief: "Belief",
    option: "Option",
    probability: "Conditional option probability",
    source: "Source",
    revision: "Revision",
    producer: "Producer",
    simulated: "Scripted result. No model ran.",
    phone: "Qwen3 0.6B, 639 MB",
    desktop: "MiniCPM5 2B, 1.56 GB",
    highMemory: "Qwen3.5 4B, 3.01 GB",
    startHere:
      "This website cannot run a model. The page works once you start it on your own computer:",
    needsTitle: "What you need",
    needSoftware:
      "A copy of the repository, Rust, Bun, Git, Python 3.10 or newer, curl and a C/C++ compiler.",
    needDisk:
      "Space for one model: 639 MB, 1.56 GB or 3.01 GB. It is downloaded when you first run an analysis with it, not before.",
    needPrivacy:
      "The evidence stays on your computer. The network is used only to download the model and the software that runs it.",
    needNothing: "To try the page without a download, choose “Scripted provider, no model”.",
    guide: "Read the setup guide",
    reads: "The model reads",
    asked: "It is asked",
    answers: "It can answer",
    developers: "For developers: edit the request",
    noResult: "Run an analysis to see the judgment.",
  },
  de: {
    language: "Sprache",
    title: "Ein lokales Modell befragen",
    intro:
      "Ein kleines KI-Modell auf deinem eigenen Computer liest eine kurze Passage und antwortet, ob sie eine Aussage über eine Person stützt. Bevor das Modell startet, entscheidet die Richtlinie, ob die Frage überhaupt gestellt werden darf.",
    requestTitle: "Anfrage",
    load: "Beispiel laden",
    file: "Anfragedatei",
    model: "Modell",
    fixture: "Vorgegebene Werte, kein Modell",
    requestHelp:
      "Die Anfrage enthält Quelltext, Frage, Proposition, Evidenzreferenzen und explizite Richtlinien. Halte die Referenzen beim Bearbeiten des Inhalts konsistent.",
    requestJson: "Entscheidungsanfrage als JSON",
    downloadHelp:
      "Der erste Lauf lädt das gewählte Modell und richtet SemIf ein. Spätere Läufe verwenden lokale Ressourcen. Die Bewertung sendet keine Evidenz an einen entfernten Modelldienst.",
    run: "Analyse starten",
    download: "Ergebnis herunterladen",
    resultTitle: "Ergebnis",
    full: "Vollständiges Ergebnis und Herkunft",
    footer:
      "Modellwerte sind bedingte Optionswahrscheinlichkeiten. Soft Truth ist eine Heuristik, keine kalibrierte Wahrscheinlichkeit.",
    ready: "Bereit zur Analyse. Noch kein Modell gestartet.",
    loading: "Anfrage wird geladen…",
    running:
      "Modell wird vorbereitet und analysiert… Die erste Einrichtung kann einige Minuten dauern; Fortschritt erscheint im Terminal.",
    complete: "Analyse abgeschlossen.",
    disconnected: "Öffne die vollständige Sitzungs-URL aus cargo run -- workbench.",
    tooLarge: "Anfragen dürfen höchstens 1 MiB groß sein.",
    invalid: "Eine belief_semantic_request@1-Anfrage mit unterstütztem Anbieter wird erwartet.",
    failed: "Anfrage fehlgeschlagen",
    unknown: "Das Urteil ist unbekannt. Keine Überzeugung wurde abgeleitet.",
    judgment: "Urteil",
    belief: "Überzeugung",
    option: "Option",
    probability: "Bedingte Optionswahrscheinlichkeit",
    source: "Quelle",
    revision: "Revision",
    producer: "Erzeuger",
    simulated: "Vorgegebenes Ergebnis. Es lief kein Modell.",
    phone: "Qwen3 0.6B, 639 MB",
    desktop: "MiniCPM5 2B, 1.56 GB",
    highMemory: "Qwen3.5 4B, 3.01 GB",
    startHere:
      "Diese Website kann kein Modell ausführen. Die Seite funktioniert, sobald du sie auf deinem eigenen Computer startest:",
    needsTitle: "Was du brauchst",
    needSoftware:
      "Eine Kopie des Repositorys, Rust, Bun, Git, Python 3.10 oder neuer, curl und einen C/C++-Compiler.",
    needDisk:
      "Platz für ein Modell: 639 MB, 1,56 GB oder 3,01 GB. Es wird erst heruntergeladen, wenn du zum ersten Mal eine Analyse damit startest.",
    needPrivacy:
      "Die Evidenz bleibt auf deinem Computer. Das Netz wird nur verwendet, um das Modell und die Software dafür herunterzuladen.",
    needNothing:
      "Um die Seite ohne Download auszuprobieren, wähle „Vorgegebene Werte, kein Modell“.",
    guide: "Einrichtungsanleitung lesen (Englisch)",
    reads: "Das Modell liest",
    asked: "Es wird gefragt",
    answers: "Es kann antworten",
    developers: "Für Entwickler: Anfrage bearbeiten",
    noResult: "Starte eine Analyse, um das Urteil zu sehen.",
  },
  es: {
    language: "Idioma",
    title: "Pregunta a un modelo local",
    intro:
      "Un pequeño modelo de IA en tu propio ordenador lee un pasaje corto y responde si apoya una afirmación sobre una persona. Antes de iniciar el modelo, la política decide si la pregunta se puede hacer.",
    requestTitle: "Solicitud",
    load: "Cargar ejemplo",
    file: "Archivo de solicitud",
    model: "Modelo",
    fixture: "Valores predeterminados, sin modelo",
    requestHelp:
      "La solicitud incluye el texto fuente, pregunta, proposición, referencias de evidencia y política explícita. Mantén las referencias coherentes al editar el contenido.",
    requestJson: "Solicitud de decisión JSON",
    downloadHelp:
      "La primera ejecución descarga el modelo seleccionado y prepara SemIf. Las siguientes reutilizan recursos locales. La evaluación no envía evidencia a un servicio de modelos remoto.",
    run: "Ejecutar análisis",
    download: "Descargar resultado",
    resultTitle: "Resultado",
    full: "Resultado completo y procedencia",
    footer:
      "Las puntuaciones del modelo son probabilidades condicionales de las opciones. Soft Truth es una heurística, no una probabilidad calibrada.",
    ready: "Listo para analizar. No se ha iniciado ningún modelo.",
    loading: "Cargando solicitud…",
    running:
      "Preparando el modelo y analizando… La primera instalación puede tardar varios minutos; el progreso aparece en el terminal.",
    complete: "Análisis completo.",
    disconnected: "Abre la URL de sesión completa que muestra cargo run -- workbench.",
    tooLarge: "Las solicitudes no deben superar 1 MiB.",
    invalid: "Se esperaba belief_semantic_request@1 con un proveedor compatible.",
    failed: "Solicitud fallida",
    unknown: "El juicio es desconocido. No se derivó ninguna creencia.",
    judgment: "Juicio",
    belief: "Creencia",
    option: "Opción",
    probability: "Probabilidad condicional de la opción",
    source: "Fuente",
    revision: "Revisión",
    producer: "Productor",
    simulated: "Resultado predeterminado. No se ejecutó ningún modelo.",
    phone: "Qwen3 0.6B, 639 MB",
    desktop: "MiniCPM5 2B, 1.56 GB",
    highMemory: "Qwen3.5 4B, 3.01 GB",
    startHere:
      "Este sitio web no puede ejecutar un modelo. La página funciona cuando la inicias en tu propio ordenador:",
    needsTitle: "Qué necesitas",
    needSoftware:
      "Una copia del repositorio, Rust, Bun, Git, Python 3.10 o posterior, curl y un compilador de C/C++.",
    needDisk:
      "Espacio para un modelo: 639 MB, 1,56 GB o 3,01 GB. Se descarga la primera vez que ejecutas un análisis con él, no antes.",
    needPrivacy:
      "La evidencia se queda en tu ordenador. La red solo se usa para descargar el modelo y el software que lo ejecuta.",
    needNothing:
      "Para probar la página sin descargar nada, elige «Valores predeterminados, sin modelo».",
    guide: "Leer la guía de instalación (en inglés)",
    reads: "El modelo lee",
    asked: "Se le pregunta",
    answers: "Puede responder",
    developers: "Para desarrolladores: editar la solicitud",
    noResult: "Ejecuta un análisis para ver el juicio.",
  },
};
export type LocalText = keyof typeof local.en;
export const localText: Translated<LocalText> = local;
