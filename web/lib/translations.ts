import type { Translated } from "./language";

const evidence = {
  en: {
    language: "Language",
    title: "From evidence to belief",
    intro:
      "Load an example or your own evidence. Inspect what the policy admits and how each belief was derived.",
    inputs: "Example",
    example: "Example",
    load: "Load example",
    downloadEvidence: "Download evidence",
    downloadJudgments: "Download judgments",
    scripted:
      "These examples use scripted judgments. Policy, inference, and explanation run through the real Rust pipeline; no AI model runs in this mode.",
    evidence: "Evidence JSON",
    judgments: "Judgment script JSON (optional)",
    profile: "Policy profile",
    analyze: "Analyze evidence",
    downloadReport: "Download report",
    settings: "Additional BELIEF_* settings (JSON object)",
    loading: "Loading the Rust pipeline…",
    results: "Beliefs",
    fullReport: "Full structured report",
    modelTitle: "Try a real local model",
    modelInfo:
      "Start the local workbench from your clone, open its printed URL, choose a model, and run the preloaded example. First use prepares the pinned provider and model. You can also download a request and use the file command below. The public site itself runs scripted examples.",
    downloadRequest: "Download model request",
    viewResult: "Open the saved result to inspect the model scores, provenance, and belief.",
    modelResult: "Model result JSON",
    footer:
      "Soft truth is a heuristic, not a calibrated probability. Model agreement is not independent source corroboration.",
    tooLarge: "Files must be at most 1 MiB.",
    loadFailed: "Could not load example",
    ready: "Ready to analyze.",
    admitted: "admitted",
    rejected: "Input rejected",
    class: "Class",
    admission: "Admission",
    judgment: "Judgment",
    outcome: "Outcome",
    score: "Score and semantics",
    selection: "Inference selection",
    provenance: "Stored provenance",
    invalidSettings: "Policy settings must be a JSON object.",
    profileSetting: "Choose the profile using the policy selector.",
    complete: "Analysis complete.",
    invalidResult: "Expected belief_semantic_result@1.",
    startupFailed: "Could not load the pipeline. Reload to retry",
    sources: "Edit the inputs",
    file: "File",
    preset: "Policy preset",

    nobelief: "No belief",
    noInferences: "This example has no judgments, so only the evidence is checked.",
    evidenceTitle: "Evidence",
    openLocal: "Open the local model page",
    summary: "Evidence records: {records}. Admitted: {admitted}. Derived beliefs: {beliefs}.",
  },
  de: {
    language: "Sprache",
    title: "Von der Evidenz zur Überzeugung",
    intro:
      "Lade ein Beispiel oder eigene Evidenz. Prüfe, was die Richtlinie zulässt und wie Überzeugungen entstehen.",
    inputs: "Beispiel",
    example: "Beispiel",
    load: "Beispiel laden",
    downloadEvidence: "Evidenz herunterladen",
    downloadJudgments: "Urteile herunterladen",
    scripted:
      "Diese Beispiele verwenden vorgegebene Urteile. Richtlinien, Inferenz und Erklärung laufen durch die echte Rust-Pipeline; in diesem Modus läuft kein KI-Modell.",
    evidence: "Evidenz-JSON",
    judgments: "Urteilsskript-JSON (optional)",
    profile: "Richtlinienprofil",
    analyze: "Evidenz analysieren",
    downloadReport: "Bericht herunterladen",
    settings: "Weitere BELIEF_*-Einstellungen (JSON-Objekt)",
    loading: "Rust-Pipeline wird geladen…",
    results: "Überzeugungen",
    fullReport: "Vollständiger strukturierter Bericht",
    modelTitle: "Ein echtes lokales Modell ausprobieren",
    modelInfo:
      "Starte die lokale Werkstatt im geklonten Repository, öffne die angezeigte URL, wähle ein Modell und analysiere das vorgeladene Beispiel. Der erste Lauf richtet Anbieter und Modell ein. Alternativ kannst du eine Anfrage herunterladen und den Dateibefehl verwenden. Die öffentliche Seite selbst verwendet vorgegebene Urteile.",
    downloadRequest: "Modellanfrage herunterladen",
    viewResult:
      "Öffne das gespeicherte Ergebnis, um Modellwerte, Herkunft und Überzeugung zu prüfen.",
    modelResult: "Modellergebnis-JSON",
    footer:
      "Soft Truth ist eine Heuristik, keine kalibrierte Wahrscheinlichkeit. Modellübereinstimmung ist keine unabhängige Quellenbestätigung.",
    tooLarge: "Dateien dürfen höchstens 1 MiB groß sein.",
    loadFailed: "Beispiel konnte nicht geladen werden",
    ready: "Bereit zur Analyse.",
    admitted: "zugelassen",
    rejected: "Eingabe abgelehnt",
    class: "Klasse",
    admission: "Zulassung",
    judgment: "Urteil",
    outcome: "Ergebnis",
    score: "Wert und Semantik",
    selection: "Inferenzauswahl",
    provenance: "Gespeicherte Herkunft",
    invalidSettings: "Richtlinieneinstellungen müssen ein JSON-Objekt sein.",
    profileSetting: "Wähle das Profil über die Profilauswahl.",
    complete: "Analyse abgeschlossen.",
    invalidResult: "belief_semantic_result@1 erwartet.",
    startupFailed: "Pipeline konnte nicht geladen werden. Seite erneut laden",
    sources: "Eingaben bearbeiten",
    file: "Datei",
    preset: "Richtlinienvorgabe",

    nobelief: "Keine Überzeugung",
    noInferences: "Dieses Beispiel hat keine Urteile. Es wird nur die Evidenz geprüft.",
    evidenceTitle: "Evidenz",
    openLocal: "Seite für lokale Modelle öffnen",
    summary:
      "Evidenzdatensätze: {records}. Zugelassen: {admitted}. Abgeleitete Überzeugungen: {beliefs}.",
  },
  es: {
    language: "Idioma",
    title: "De la evidencia a la creencia",
    intro:
      "Carga un ejemplo o tu propia evidencia. Inspecciona qué admite la política y cómo se deriva cada creencia.",
    inputs: "Ejemplo",
    example: "Ejemplo",
    load: "Cargar ejemplo",
    downloadEvidence: "Descargar evidencia",
    downloadJudgments: "Descargar juicios",
    scripted:
      "Estos ejemplos utilizan juicios predeterminados. La política, la inferencia y la explicación se ejecutan con el código Rust real; en este modo no se ejecuta ningún modelo de IA.",
    evidence: "JSON de evidencia",
    judgments: "JSON de juicios (opcional)",
    profile: "Perfil de política",
    analyze: "Analizar evidencia",
    downloadReport: "Descargar informe",
    settings: "Ajustes BELIEF_* adicionales (objeto JSON)",
    loading: "Cargando el motor Rust…",
    results: "Creencias",
    fullReport: "Informe estructurado completo",
    modelTitle: "Prueba un modelo local real",
    modelInfo:
      "Inicia el taller local desde tu copia del repositorio, abre la URL indicada, elige un modelo y ejecuta el ejemplo precargado. El primer uso prepara el proveedor y el modelo. También puedes descargar una solicitud y usar el comando de archivo. El sitio público utiliza juicios predeterminados.",
    downloadRequest: "Descargar solicitud del modelo",
    viewResult:
      "Abre el resultado guardado para inspeccionar las puntuaciones, la procedencia y la creencia.",
    modelResult: "JSON del resultado del modelo",
    footer:
      "Soft Truth es una heurística, no una probabilidad calibrada. El acuerdo entre modelos no es corroboración de fuentes independientes.",
    tooLarge: "Los archivos no deben superar 1 MiB.",
    loadFailed: "No se pudo cargar el ejemplo",
    ready: "Listo para analizar.",
    admitted: "admitidos",
    rejected: "Entrada rechazada",
    class: "Clase",
    admission: "Admisión",
    judgment: "Juicio",
    outcome: "Resultado",
    score: "Puntuación y semántica",
    selection: "Selección de inferencia",
    provenance: "Procedencia almacenada",
    invalidSettings: "Los ajustes deben ser un objeto JSON.",
    profileSetting: "Elige el perfil con el selector de políticas.",
    complete: "Análisis completo.",
    invalidResult: "Se esperaba belief_semantic_result@1.",
    startupFailed: "No se pudo cargar el motor. Recarga para reintentar",
    sources: "Edita las entradas",
    file: "Archivo",
    preset: "Política predefinida",

    nobelief: "Sin creencia",
    noInferences: "Este ejemplo no tiene juicios. Solo se comprueba la evidencia.",
    evidenceTitle: "Evidencia",
    openLocal: "Abrir la página de modelos locales",
    summary:
      "Registros de evidencia: {records}. Admitidos: {admitted}. Creencias derivadas: {beliefs}.",
  },
};
export type EvidenceText = keyof typeof evidence.en;
export const evidenceText: Translated<EvidenceText> = evidence;

const local = {
  en: {
    language: "Language",
    title: "Ask a local model",
    intro:
      "Load a bounded evidence request and inspect the model’s judgment, the resulting belief, and their provenance.",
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
      "This page runs a model on your own computer. Start it from a clone of the repository:",
    noResult: "Run an analysis to see the judgment.",
  },
  de: {
    language: "Sprache",
    title: "Ein lokales Modell befragen",
    intro:
      "Lade eine begrenzte Evidenzanfrage und prüfe Modellurteil, abgeleitete Überzeugung und Herkunft.",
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
      "Diese Seite führt ein Modell auf deinem eigenen Computer aus. Starte sie aus einem Klon des Repositorys:",
    noResult: "Starte eine Analyse, um das Urteil zu sehen.",
  },
  es: {
    language: "Idioma",
    title: "Pregunta a un modelo local",
    intro:
      "Carga una solicitud de evidencia acotada e inspecciona el juicio del modelo, la creencia derivada y su procedencia.",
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
      "Esta página ejecuta un modelo en tu propio ordenador. Iníciala desde una copia del repositorio:",
    noResult: "Ejecuta un análisis para ver el juicio.",
  },
};
export type LocalText = keyof typeof local.en;
export const localText: Translated<LocalText> = local;

/** Label and explanation of every committed example. */
export const exampleText: Record<string, Record<string, string[]>> = {
  en: {
    "offline-demo": [
      "A stated preference",
      "One transcript line and one supporting judgment lead to one belief.",
    ],
    "semantic-research": [
      "Semantic research",
      "A transcript and a name taken from it are admitted. One judgment leads to a belief.",
    ],
    "correlated-evidence": [
      "Correlated observations",
      "Two judgments rest on the same utterance, so only the stronger one counts.",
    ],
    "multimodal-gates": [
      "Multimodal policy gates",
      "Face and voice references, joins across sources and local identity each stay refused until their own setting allows them.",
    ],
    "observe-only": [
      "Observe only",
      "The same evidence is admitted under both profiles, but observe_only refuses every inference.",
    ],
    "sensitive-and-identity": [
      "Sensitive inference refusal",
      "Sensitive traits and real-world identity are refused under every profile, even with every gate open.",
    ],
    "rejected-input": [
      "Rejected input",
      "Broken or unsupported files are refused before anything is imported.",
    ],
    "producer-youtube-corpus": [
      "Export of youtube-corpus",
      "An unmodified export of another project passes the same checks. It brings no judgments.",
    ],
    "producer-philosophy-extractor": [
      "Export of philosophy-extractor",
      "Seven document passages and their descriptions, exported by another project. It brings no judgments.",
    ],
    "youtube-multimodal": [
      "Face and voice references",
      "Biometric references are refused unless the policy allows them as references only.",
    ],
  },
  de: {
    "offline-demo": [
      "Eine geäußerte Präferenz",
      "Eine Transkriptzeile und ein stützendes Urteil führen zu einer Überzeugung.",
    ],
    "semantic-research": [
      "Semantische Forschung",
      "Ein Transkript und ein daraus gewonnener Name werden zugelassen. Ein Urteil führt zu einer Überzeugung.",
    ],
    "correlated-evidence": [
      "Korrelierte Beobachtungen",
      "Zwei Urteile beruhen auf derselben Äußerung, deshalb zählt nur das stärkere.",
    ],
    "multimodal-gates": [
      "Multimodale Freigaben",
      "Gesichts- und Stimmreferenzen, Verknüpfungen über Quellen hinweg und lokale Identität bleiben abgelehnt, bis eine eigene Einstellung sie erlaubt.",
    ],
    "observe-only": [
      "Nur beobachten",
      "Dieselbe Evidenz wird unter beiden Profilen zugelassen, aber observe_only lehnt jede Inferenz ab.",
    ],
    "sensitive-and-identity": [
      "Ablehnung sensibler Inferenz",
      "Sensible Merkmale und reale Identität werden unter jedem Profil abgelehnt, auch wenn alle Freigaben gesetzt sind.",
    ],
    "rejected-input": [
      "Abgelehnte Eingabe",
      "Defekte oder nicht unterstützte Dateien werden abgelehnt, bevor etwas importiert wird.",
    ],
    "producer-youtube-corpus": [
      "Export von youtube-corpus",
      "Ein unveränderter Export eines anderen Projekts besteht dieselben Prüfungen. Er enthält keine Urteile.",
    ],
    "producer-philosophy-extractor": [
      "Export von philosophy-extractor",
      "Sieben Textstellen und ihre Beschreibungen aus einem anderen Projekt. Der Export enthält keine Urteile.",
    ],
    "youtube-multimodal": [
      "Gesichts- und Stimmreferenzen",
      "Biometrische Referenzen werden abgelehnt, solange die Richtlinie sie nicht als reine Referenz erlaubt.",
    ],
  },
  es: {
    "offline-demo": [
      "Una preferencia expresada",
      "Una línea de transcripción y un juicio a favor llevan a una creencia.",
    ],
    "semantic-research": [
      "Investigación semántica",
      "Se admiten una transcripción y un nombre extraído de ella. Un juicio lleva a una creencia.",
    ],
    "correlated-evidence": [
      "Observaciones correlacionadas",
      "Dos juicios se basan en la misma frase, así que solo cuenta el más fuerte.",
    ],
    "multimodal-gates": [
      "Permisos multimodales",
      "Las referencias de cara y voz, las uniones entre fuentes y la identidad local se rechazan hasta que su propio ajuste las permita.",
    ],
    "observe-only": [
      "Solo observar",
      "La misma evidencia se admite con ambos perfiles, pero observe_only rechaza toda inferencia.",
    ],
    "sensitive-and-identity": [
      "Rechazo de inferencias sensibles",
      "Los rasgos sensibles y la identidad real se rechazan con todos los perfiles, incluso con todos los permisos activos.",
    ],
    "rejected-input": [
      "Entrada rechazada",
      "Los archivos dañados o no compatibles se rechazan antes de importar nada.",
    ],
    "producer-youtube-corpus": [
      "Exportación de youtube-corpus",
      "Una exportación sin modificar de otro proyecto pasa las mismas comprobaciones. No incluye juicios.",
    ],
    "producer-philosophy-extractor": [
      "Exportación de philosophy-extractor",
      "Siete pasajes y sus descripciones, exportados por otro proyecto. No incluye juicios.",
    ],
    "youtube-multimodal": [
      "Referencias de cara y voz",
      "Las referencias biométricas se rechazan salvo que la política las permita solo como referencias.",
    ],
  },
};
