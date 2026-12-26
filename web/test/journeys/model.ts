import { type SnapshotFrom, setup } from "xstate";

/**
 * What a visitor can do and what they must then see, written by hand. It imports
 * nothing from the site, so a wrong page cannot make its own expectation wrong.
 */

type Language = "en" | "de";
type Shown = {
  /** The page translates its heading and controls. */
  heading: Record<Language, string>;
  texts?: [region: Record<Language, string>, text: string | Record<Language, string>][];
  pressed?: string;
};
const plain = (heading: string) => ({ en: heading, de: heading });

const evidence = { en: "From evidence to belief", de: "Von der Evidenz zur Überzeugung" };
const beliefs = { en: "Beliefs", de: "Überzeugungen" };
const records = { en: "Evidence", de: "Evidenz" };
const benchmarks = plain("Finding who holds what");
const attribution = plain("Attribution");

/** Every address in the site. */
export const addresses: Record<string, Shown> = {
  "/": { heading: evidence, texts: [[beliefs, "prefers_customization true"]] },
  "/?example=correlated-evidence": {
    heading: evidence,
    texts: [
      [
        beliefs,
        { en: "Not counted: a stronger judgment", de: "Nicht gezählt: Ein stärkeres Urteil" },
      ],
    ],
  },
  "/?example=observe-only": {
    heading: evidence,
    texts: [[beliefs, "refused"]],
  },
  "/?example=observe-only&run=semantic_research": {
    heading: evidence,
    texts: [[beliefs, "soft_truth"]],
  },
  "/?example=rejected-input": {
    heading: evidence,
    texts: [[records, "unsupported"]],
  },
  "/people/": { heading: plain("Who believes what?") },
  "/local/": { heading: { en: "Ask a local model", de: "Ein lokales Modell befragen" } },
  "/benchmarks/": {
    heading: benchmarks,
    pressed: "Qwen3.5-9B",
    texts: [[attribution, "found 7 of 13 attributions"]],
  },
  "/benchmarks/?model=qwen3.5-4b": {
    heading: benchmarks,
    pressed: "Qwen3.5-4B",
    texts: [[attribution, "made 2 false"]],
  },
};
/** What the first example shows once its policy is "Observe only". */
export const observed: Shown = {
  heading: evidence,
  texts: [
    [records, { en: "The policy rejected 1 of 1", de: "Die Richtlinie hat 1 von 1" }],
    [beliefs, { en: "Not tried", de: "Nicht versucht" }],
  ],
};
const translated = (address: string) => path(address) === "/" || path(address) === "/local/";

export type Event =
  | { type: "OPEN"; link: string; to: string }
  | { type: "EXAMPLE"; value: string; to: string }
  | { type: "PRESET"; value: string; to: string }
  | { type: "MODEL"; button: string; to: string }
  | { type: "POLICY" | "RESET" }
  | { type: "LANGUAGE"; value: Language }
  | { type: "BACK" | "FORWARD" | "RELOAD" }
  | { type: "ADD PROPOSITION" };

export const events: Event[] = [
  { type: "OPEN", link: "Evidence", to: "/" },
  { type: "OPEN", link: "People", to: "/people/" },
  { type: "OPEN", link: "Local model", to: "/local/" },
  { type: "OPEN", link: "Benchmarks", to: "/benchmarks/" },
  { type: "EXAMPLE", value: "correlated-evidence", to: "/?example=correlated-evidence" },
  { type: "EXAMPLE", value: "observe-only", to: "/?example=observe-only" },
  { type: "EXAMPLE", value: "rejected-input", to: "/?example=rejected-input" },
  {
    type: "PRESET",
    value: "semantic_research",
    to: "/?example=observe-only&run=semantic_research",
  },
  { type: "MODEL", button: "Qwen3.5-9B", to: "/benchmarks/" },
  { type: "MODEL", button: "Qwen3.5-4B", to: "/benchmarks/?model=qwen3.5-4b" },
  { type: "POLICY" },
  { type: "RESET" },
  { type: "LANGUAGE", value: "de" },
  { type: "LANGUAGE", value: "en" },
  { type: "BACK" },
  { type: "FORWARD" },
  { type: "RELOAD" },
  { type: "ADD PROPOSITION" },
];

/** Longest history the model follows. Three let every page be left and entered again. */
const depth = 3;

/**
 * The language and the saved investigation outlive a page. Watching the first example under
 * "Observe only" ends with it. The rest is in the address.
 */
type Context = {
  history: string[];
  at: number;
  language: Language;
  propositions: 1 | 2;
  observing: boolean;
};
const address = ({ history, at }: Context) => history[at]!;
const path = (to: string) => to.split("?")[0]!;

function visit(context: Context, to: string): Context {
  if (to === address(context)) return context;
  const history = [...context.history.slice(0, context.at + 1), to];
  return { ...context, history, at: history.length - 1, observing: false };
}

const site = setup({ types: { context: {} as Context, events: {} as Event } });
const move = (next: (context: Context, event: Event) => Context) =>
  site.assign(({ context, event }) => next(context, event));
const to = (event: Event) => ("to" in event ? event.to : "");
const fits = (context: Context, event: Event) =>
  to(event) === address(context) || context.at + 1 < depth;
const visitTarget = move((context, event) => visit(context, to(event)));

export const machine = site.createMachine({
  context: { history: ["/"], at: 0, language: "en", propositions: 1, observing: false },
  on: {
    OPEN: { guard: ({ context, event }) => fits(context, event), actions: visitTarget },
    EXAMPLE: {
      guard: ({ context, event }) =>
        path(address(context)) === "/" &&
        !address(context).startsWith(event.to) &&
        fits(context, event),
      actions: visitTarget,
    },
    PRESET: {
      guard: ({ context, event }) =>
        address(context) === "/?example=observe-only" && fits(context, event),
      actions: visitTarget,
    },
    MODEL: {
      guard: ({ context, event }) =>
        path(address(context)) === "/benchmarks/" && fits(context, event),
      actions: visitTarget,
    },
    POLICY: {
      guard: ({ context }) => address(context) === "/" && !context.observing,
      actions: move((context) => ({ ...context, observing: true })),
    },
    RESET: {
      guard: ({ context }) => context.observing,
      actions: move((context) => ({ ...context, observing: false })),
    },
    LANGUAGE: {
      guard: ({ context, event }) =>
        translated(address(context)) && context.language !== event.value,
      actions: move((context, event) =>
        event.type === "LANGUAGE" ? { ...context, language: event.value } : context,
      ),
    },
    BACK: {
      guard: ({ context }) => context.at > 0,
      actions: move((context) => ({ ...context, at: context.at - 1, observing: false })),
    },
    FORWARD: {
      guard: ({ context }) => context.at + 1 < context.history.length,
      actions: move((context) => ({ ...context, at: context.at + 1, observing: false })),
    },
    RELOAD: { actions: move((context) => ({ ...context, observing: false })) },
    "ADD PROPOSITION": {
      guard: ({ context }) => address(context) === "/people/" && context.propositions === 1,
      actions: move((context) => ({ ...context, propositions: 2 })),
    },
  },
});

export type State = SnapshotFrom<typeof machine>;
export const addressOf = (state: State) => address(state.context);

/** What the visitor sees, without the history behind it. */
export function screenOf(state: State) {
  const shown = addressOf(state);
  if (shown === "/people/") return `${shown} with ${state.context.propositions}`;
  const observing = state.context.observing ? ", observing" : "";
  return translated(shown) ? `${shown} in ${state.context.language}${observing}` : shown;
}
