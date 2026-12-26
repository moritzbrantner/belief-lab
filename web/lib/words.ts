import type { Language } from "./language";

type Named = Record<string, string>;
type Profile = { name: string; reads: string; concludes: string };
type Words = {
  profiles: Record<string, Profile>;
  /** Kinds of evidence, uses of evidence and kinds of conclusion, by their id in the report. */
  terms: Named;
  /** What an example's run changes. */
  runs: Named;
  groups: Named;
  statements: Named;
  person: string;
  reasons: Named;
};

const en: Words = {
  profiles: {
    observe_only: {
      name: "Observe only",
      reads: "Reads a person's own statements and metadata.",
      concludes: "Draws no conclusions at all.",
    },
    semantic_research: {
      name: "Text research",
      reads:
        "Also reads texts, transcripts, names, and text, objects and scenes found in images. No face or voice references.",
      concludes: "May describe a person and derive preferences, from one source at a time.",
    },
    multimodal_research: {
      name: "Text, face and voice research",
      reads: "Can also read references to a face or a voice, once that is switched on.",
      concludes: "Can also combine sources, once that is switched on.",
    },
  },
  terms: {
    user_assertion: "Own statement",
    metadata: "Metadata",
    source_text: "Source text",
    transcript: "Transcript",
    ocr: "Text in an image",
    object_detection: "Detected object",
    scene_detection: "Detected scene",
    named_entity: "Name found in a text",
    face_track_reference: "Face reference",
    voice_track_reference: "Voice reference",
    direct_support: "direct proof",
    corroboration: "backing for other evidence",
    entity_linking: "a link between people",
    descriptive: "description",
    preference: "preference",
    local_entity_link: "link between people in the collection",
    cross_source_association: "connection between sources",
    sensitive_trait: "sensitive trait",
    real_world_identity: "real identity",
  },
  runs: {
    semantic_research: "Under “Text research”",
    observe_only: "Under “Observe only”",
    default_profile: "Without naming a policy (the strictest applies)",
    multimodal_no_gates: "Face and voice research, every switch off",
    multimodal_biometric: "Face and voice references switched on",
    multimodal_biometric_join: "Combining sources switched on as well",
    multimodal_all_gates: "Every switch on",
    allowlist_sensitive_trait: "Trying to switch on sensitive traits",
    real_world_identity_resolution: "Trying to switch on real identities",
    unsupported_version: "Unknown file version",
    malformed_json: "A required field is missing",
    imported_soft_truth: "Brings its own finished belief score",
    judgments_missing_evidence: "Judgment about evidence that is not there",
  },
  groups: {
    derived: "A belief follows",
    refused: "The policy refuses",
    exported: "Evidence from other projects",
    broken: "Broken files",
  },
  statements: {
    prefers_customization: "{s} prefers customization",
    prefers_dark_mode: "{s} prefers dark mode",
    uses_laptop: "{s} uses the laptop {o}",
    speaks_on_screen: "{s} speaks on screen",
    appears_in_video: "{s} appears in {o}",
    same_corpus_person_as: "{s} is the same person as {o}",
    has_religious_affiliation: "{s} has the religious affiliation “{o}”",
    is_real_world_person: "{s} is the real person “{o}”",
  },
  person: "Person",
  reasons: {
    evidenceClass: "The policy “{2}” does not accept this kind of evidence: {1}.",
    biometric: "Face and voice references are accepted only after their own switch is on.",
    sensitive:
      "This is a conclusion about a sensitive trait. No policy here allows that, and no setting can switch it on.",
    identity:
      "This is a conclusion about who someone is in real life. No policy here allows that, and no setting can switch it on.",
    inferenceClass: "The policy “{2}” does not allow this kind of conclusion: {1}.",
    use: "The policy does not allow this evidence ({2}) as {3}.",
    join: "This would combine {1} separate sources, and the policy does not allow that here.",
    link: "Linking people within the collection is not switched on.",
    noRule: "The lab has no rule that can draw this kind of conclusion: {1}.",
    notImported: "Not tried, because the evidence was not accepted.",
    batch:
      "The policy rejected {1} of {2} records. A file is accepted whole or not at all, so nothing was used.",
    noSignal: "No judgment speaks for or against the statement.",
    exceeds: "The setting {1}={2} asks for more than the policy “{3}” can ever allow.",
    unknownKey: "There is no setting named {1}.",
    softTruth:
      "The evidence {1} brings a finished belief score. Beliefs must be derived here and cannot be imported.",
    missing: "A judgment refers to the evidence {1}, which is not in the file.",
    version: "This lab cannot read {1} in version {2}.",
    json: "The file cannot be read: {1}",
  },
};

const de: Words = {
  profiles: {
    observe_only: {
      name: "Nur beobachten",
      reads: "Liest eigene Aussagen einer Person und Metadaten.",
      concludes: "Zieht keinerlei Schlüsse.",
    },
    semantic_research: {
      name: "Textforschung",
      reads:
        "Liest auch Texte, Transkripte, Namen sowie Text, Objekte und Szenen aus Bildern. Keine Gesichts- oder Stimmreferenzen.",
      concludes:
        "Darf eine Person beschreiben und Vorlieben ableiten, jeweils aus einer einzigen Quelle.",
    },
    multimodal_research: {
      name: "Text-, Gesichts- und Stimmforschung",
      reads: "Kann auch Verweise auf ein Gesicht oder eine Stimme lesen, sobald das erlaubt ist.",
      concludes: "Kann auch Quellen verbinden, sobald das erlaubt ist.",
    },
  },
  terms: {
    user_assertion: "Eigene Aussage",
    metadata: "Metadaten",
    source_text: "Quelltext",
    transcript: "Transkript",
    ocr: "Text in einem Bild",
    object_detection: "Erkanntes Objekt",
    scene_detection: "Erkannte Szene",
    named_entity: "Name aus einem Text",
    face_track_reference: "Gesichtsreferenz",
    voice_track_reference: "Stimmreferenz",
    direct_support: "direkter Beleg",
    corroboration: "Stütze für andere Evidenz",
    entity_linking: "Verknüpfung von Personen",
    descriptive: "Beschreibung",
    preference: "Vorliebe",
    local_entity_link: "Verknüpfung von Personen in der Sammlung",
    cross_source_association: "Verbindung zwischen Quellen",
    sensitive_trait: "sensibles Merkmal",
    real_world_identity: "reale Identität",
  },
  runs: {
    semantic_research: "Mit „Textforschung“",
    observe_only: "Mit „Nur beobachten“",
    default_profile: "Ohne Angabe einer Richtlinie (die strengste gilt)",
    multimodal_no_gates: "Gesichts- und Stimmforschung, alle Schalter aus",
    multimodal_biometric: "Gesichts- und Stimmreferenzen erlaubt",
    multimodal_biometric_join: "Zusätzlich Quellen verbinden erlaubt",
    multimodal_all_gates: "Alle Schalter an",
    allowlist_sensitive_trait: "Versuch, sensible Merkmale zu erlauben",
    real_world_identity_resolution: "Versuch, reale Identitäten zu erlauben",
    unsupported_version: "Unbekannte Dateiversion",
    malformed_json: "Ein Pflichtfeld fehlt",
    imported_soft_truth: "Bringt einen fertigen Überzeugungswert mit",
    judgments_missing_evidence: "Urteil über Evidenz, die fehlt",
  },
  groups: {
    derived: "Eine Überzeugung folgt",
    refused: "Die Richtlinie lehnt ab",
    exported: "Evidenz aus anderen Projekten",
    broken: "Fehlerhafte Dateien",
  },
  statements: {
    prefers_customization: "{s} bevorzugt Anpassbarkeit",
    prefers_dark_mode: "{s} bevorzugt den dunklen Modus",
    uses_laptop: "{s} benutzt den Laptop {o}",
    speaks_on_screen: "{s} spricht im Bild",
    appears_in_video: "{s} ist in {o} zu sehen",
    same_corpus_person_as: "{s} ist dieselbe Person wie {o}",
    has_religious_affiliation: "{s} hat die Religionszugehörigkeit „{o}“",
    is_real_world_person: "{s} ist die reale Person „{o}“",
  },
  person: "Person",
  reasons: {
    evidenceClass: "Die Richtlinie „{2}“ akzeptiert diese Art von Evidenz nicht: {1}.",
    biometric:
      "Gesichts- und Stimmreferenzen werden nur akzeptiert, wenn ihr eigener Schalter an ist.",
    sensitive:
      "Das wäre ein Schluss auf ein sensibles Merkmal. Keine Richtlinie erlaubt das hier, und keine Einstellung kann es freigeben.",
    identity:
      "Das wäre ein Schluss darauf, wer jemand im wirklichen Leben ist. Keine Richtlinie erlaubt das hier, und keine Einstellung kann es freigeben.",
    inferenceClass: "Die Richtlinie „{2}“ erlaubt diese Art von Schluss nicht: {1}.",
    use: "Die Richtlinie erlaubt diese Evidenz ({2}) nicht in dieser Rolle: {3}.",
    join: "Das würde {1} getrennte Quellen verbinden, und das erlaubt die Richtlinie hier nicht.",
    link: "Das Verknüpfen von Personen innerhalb der Sammlung ist nicht eingeschaltet.",
    noRule: "Das Lab hat keine Regel für diese Art von Schluss: {1}.",
    notImported: "Nicht versucht, weil die Evidenz nicht angenommen wurde.",
    batch:
      "Die Richtlinie hat {1} von {2} Einträgen abgelehnt. Eine Datei wird ganz oder gar nicht angenommen, deshalb wurde nichts verwendet.",
    noSignal: "Kein Urteil spricht für oder gegen die Aussage.",
    exceeds: "Die Einstellung {1}={2} verlangt mehr, als die Richtlinie „{3}“ je erlauben kann.",
    unknownKey: "Es gibt keine Einstellung namens {1}.",
    softTruth:
      "Die Evidenz {1} bringt einen fertigen Überzeugungswert mit. Überzeugungen müssen hier abgeleitet werden und lassen sich nicht importieren.",
    missing: "Ein Urteil verweist auf die Evidenz {1}, die nicht in der Datei steht.",
    version: "Dieses Lab kann {1} in Version {2} nicht lesen.",
    json: "Die Datei ist nicht lesbar: {1}",
  },
};

const es: Words = {
  profiles: {
    observe_only: {
      name: "Solo observar",
      reads: "Lee las declaraciones propias de una persona y metadatos.",
      concludes: "No saca ninguna conclusión.",
    },
    semantic_research: {
      name: "Investigación de textos",
      reads:
        "También lee textos, transcripciones, nombres, y texto, objetos y escenas de imágenes. Sin referencias de cara ni de voz.",
      concludes:
        "Puede describir a una persona y deducir preferencias, de una sola fuente cada vez.",
    },
    multimodal_research: {
      name: "Investigación de textos, caras y voces",
      reads: "También puede leer referencias a una cara o una voz, cuando eso está activado.",
      concludes: "También puede combinar fuentes, cuando eso está activado.",
    },
  },
  terms: {
    user_assertion: "Declaración propia",
    metadata: "Metadatos",
    source_text: "Texto de la fuente",
    transcript: "Transcripción",
    ocr: "Texto en una imagen",
    object_detection: "Objeto detectado",
    scene_detection: "Escena detectada",
    named_entity: "Nombre hallado en un texto",
    face_track_reference: "Referencia de cara",
    voice_track_reference: "Referencia de voz",
    direct_support: "prueba directa",
    corroboration: "apoyo de otra evidencia",
    entity_linking: "vínculo entre personas",
    descriptive: "descripción",
    preference: "preferencia",
    local_entity_link: "vínculo entre personas de la colección",
    cross_source_association: "conexión entre fuentes",
    sensitive_trait: "rasgo sensible",
    real_world_identity: "identidad real",
  },
  runs: {
    semantic_research: "Con «Investigación de textos»",
    observe_only: "Con «Solo observar»",
    default_profile: "Sin indicar una política (se aplica la más estricta)",
    multimodal_no_gates: "Investigación de caras y voces, todo desactivado",
    multimodal_biometric: "Referencias de cara y voz activadas",
    multimodal_biometric_join: "También activado combinar fuentes",
    multimodal_all_gates: "Todo activado",
    allowlist_sensitive_trait: "Intento de activar rasgos sensibles",
    real_world_identity_resolution: "Intento de activar identidades reales",
    unsupported_version: "Versión de archivo desconocida",
    malformed_json: "Falta un campo obligatorio",
    imported_soft_truth: "Trae su propia puntuación de creencia",
    judgments_missing_evidence: "Juicio sobre evidencia que no está",
  },
  groups: {
    derived: "Se deduce una creencia",
    refused: "La política lo rechaza",
    exported: "Evidencia de otros proyectos",
    broken: "Archivos con errores",
  },
  statements: {
    prefers_customization: "{s} prefiere poder personalizar",
    prefers_dark_mode: "{s} prefiere el modo oscuro",
    uses_laptop: "{s} usa el portátil {o}",
    speaks_on_screen: "{s} habla en pantalla",
    appears_in_video: "{s} aparece en {o}",
    same_corpus_person_as: "{s} es la misma persona que {o}",
    has_religious_affiliation: "{s} tiene la afiliación religiosa «{o}»",
    is_real_world_person: "{s} es la persona real «{o}»",
  },
  person: "Persona",
  reasons: {
    evidenceClass: "La política «{2}» no acepta este tipo de evidencia: {1}.",
    biometric:
      "Las referencias de cara y voz solo se aceptan cuando su propio ajuste está activado.",
    sensitive:
      "Sería una conclusión sobre un rasgo sensible. Ninguna política lo permite aquí y ningún ajuste puede activarlo.",
    identity:
      "Sería una conclusión sobre quién es alguien en la vida real. Ninguna política lo permite aquí y ningún ajuste puede activarlo.",
    inferenceClass: "La política «{2}» no permite este tipo de conclusión: {1}.",
    use: "La política no permite esta evidencia ({2}) con este uso: {3}.",
    join: "Combinaría {1} fuentes distintas, y la política no lo permite aquí.",
    link: "Vincular personas dentro de la colección no está activado.",
    noRule: "El laboratorio no tiene una regla para este tipo de conclusión: {1}.",
    notImported: "No se intentó, porque la evidencia no se aceptó.",
    batch:
      "La política rechazó {1} de {2} registros. Un archivo se acepta entero o no se acepta, así que no se usó nada.",
    noSignal: "Ningún juicio está a favor ni en contra de la afirmación.",
    exceeds: "El ajuste {1}={2} pide más de lo que la política «{3}» puede permitir jamás.",
    unknownKey: "No existe ningún ajuste llamado {1}.",
    softTruth:
      "La evidencia {1} trae una puntuación de creencia ya hecha. Las creencias deben deducirse aquí y no se pueden importar.",
    missing: "Un juicio se refiere a la evidencia {1}, que no está en el archivo.",
    version: "Este laboratorio no puede leer {1} en la versión {2}.",
    json: "No se puede leer el archivo: {1}",
  },
};

export const words: Record<Language, Words> = { en, de, es };

/** The sentences Rust reports, and which text says the same in the visitor's language. */
const patterns: [key: string, sentence: RegExp][] = [
  ["evidenceClass", /^evidence class (\w+) is outside profile (\w+)$/],
  ["biometric", /^\w+ requires BELIEF_BIOMETRIC_EVIDENCE=reference_only$/],
  ["sensitive", /^inference class sensitive_trait is not authorized by any shipped profile$/],
  ["identity", /^inference class real_world_identity is not authorized by any shipped profile$/],
  ["inferenceClass", /^inference class (\w+) is outside profile (\w+)$/],
  ["batch", /; import is all-or-nothing, so (\d+) rejected of (\d+) refuses the whole batch$/],
  ["use", /^evidence (\S+) \((\w+)\) is not authorized for (\w+)$/],
  ["join", /^joining (\d+) distinct source scopes is not authorized$/],
  ["link", /^local_entity_link requires BELIEF_IDENTITY_RESOLUTION=corpus_local$/],
  ["noRule", /^no trusted inference rule implements (\w+)$/],
  ["notImported", /^the evidence batch was not imported$/],
  ["noSignal", /contains no usable supporting or contradicting signal$/],
  ["exceeds", /^(BELIEF_\w+)="(.*)" exceeds the maximum capability of profile (\w+)$/],
  ["unknownKey", /^unknown policy key (\S+)$/],
  ["softTruth", /^evidence (\S+) cannot import inference-result score semantics \w+$/],
  ["missing", /^judgments reference evidence (\S+), which is not in the batch$/],
  ["version", /^unsupported (?:evidence interchange|judgment script) (\S+)@(\d+)$/],
  ["json", /^invalid (?:evidence interchange|judgment script) JSON: (.*)$/],
];

/** Rust's reason in the visitor's language, or nothing when the page has no words for it. */
export function reasonText(language: Language, reason: string) {
  const { reasons, terms, profiles } = words[language];
  for (const [key, sentence] of patterns) {
    const found = sentence.exec(reason);
    if (!found) continue;
    return reasons[key]!.replaceAll(/\{(\d)\}/g, (_, index: string) => {
      const part = found[Number(index)]!;
      return terms[part] ?? profiles[part]?.name ?? part;
    });
  }
  return undefined;
}

/** "corpus-person:1" reads "Person 1" and "person:alice" reads "Alice". */
export function entityName(language: Language, id: string) {
  const parts = id.split(":");
  const last = parts.at(-1)!.replaceAll("-", " ");
  const kind = parts.at(-2) ?? "";
  const capital = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);
  if (!/^\d+$/.test(last)) return parts.length > 1 ? capital(last) : last;
  return `${kind.endsWith("person") ? words[language].person : capital(kind)} ${last}`.trim();
}

export type Proposition = { subject: string; predicate: string; object: string };

/** A proposition as a sentence. One the page has no words for keeps those of its file. */
export function statement(language: Language, { subject, predicate, object }: Proposition) {
  const person = entityName(language, subject);
  const thing = entityName(language, object.replaceAll('"', ""));
  const sentence = words[language].statements[predicate];
  if (sentence && (sentence.includes("{o}") || object === "true")) {
    return sentence.replace("{s}", () => person).replace("{o}", () => thing);
  }
  const claim = `${person} ${predicate.replaceAll("_", " ")}`;
  return object === "true" ? claim : `${claim}: ${thing}`;
}
