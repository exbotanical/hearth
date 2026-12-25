/** A colour in OKLCH: lightness 0–1, chroma, and hue in degrees. */
export interface Oklch {
  l: number
  c: number
  h: number
}

/** The colour tokens of one appearance. */
export interface TokenBlock {
  appearance: string
  tokens: Map<string, Oklch>
}

/** A foreground token, the background token it is drawn on, and the WCAG 2 minimum ratio. */
export type ContrastPair = readonly [fg: string, bg: string, min: number]

const TEXT = 4.5
// WCAG 2 SC 1.4.11: the parts of a control and the graphics that convey state.
const NON_TEXT = 3

function on(fgs: readonly string[], bgs: readonly string[], min: number): ContrastPair[] {
  return fgs.flatMap(fg => bgs.map((bg): ContrastPair => [fg, bg, min]))
}

const SURFACES = ['bg', 'surface', 'surface-2']

/** The tokens of the status dots, which differ from each other in every appearance. */
export const TONES = ['tone-ok', 'tone-info', 'tone-warn', 'tone-idle', 'tone-danger']

export const CONTRAST_PAIRS: readonly ContrastPair[] = [
  ...on(['text', 'text-2'], SURFACES, TEXT),
  ...on(['accent-ink'], ['bg', 'surface'], TEXT),
  ['banner-text', 'banner-bg', TEXT],
  ...on(TONES, ['surface'], NON_TEXT),
  ...on(['accent', 'switch-off', 'focus'], ['surface'], NON_TEXT),
  ...on(['thumb'], ['accent', 'switch-off'], NON_TEXT),
]

const BLOCK = /:root\[data-appearance=["']?(dark|light)["']?\]\s*\{([^}]*)\}/g
const TOKEN = /--([\w-]+):\s*oklch\(([^)]*)\)/g

/** Reads the lightness, chroma, and hue of an `oklch()` argument. */
export function parseOklch(value: string): Oklch {
  const [l = Number.NaN, c = Number.NaN, h = Number.NaN] = value
    .trim()
    .split(/\s+/)
    .map(Number)
  return { l, c, h }
}

/** Returns the WCAG 2 relative luminance of an OKLCH colour, clipped to sRGB. */
export function luminance({ l: L, c: C, h }: Oklch): number {
  const a = C * Math.cos((h * Math.PI) / 180)
  const b = C * Math.sin((h * Math.PI) / 180)
  const l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3
  const m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3
  const s = (L - 0.0894841775 * a - 1.291485548 * b) ** 3
  const [r = 0, g = 0, blue = 0] = [
    4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
  ].map(channel => Math.min(1, Math.max(0, channel)))
  return 0.2126 * r + 0.7152 * g + 0.0722 * blue
}

export function contrastRatio(fg: Oklch, bg: Oklch): number {
  const [high = 0, low = 0] = [luminance(fg), luminance(bg)].sort((x, y) => y - x)
  return (high + 0.05) / (low + 0.05)
}

/** Returns each appearance block of a token stylesheet with its colour tokens. */
export function tokenBlocks(css: string): TokenBlock[] {
  return [...css.matchAll(BLOCK)].map(([, appearance = '', body = '']) => ({
    appearance,
    tokens: new Map(
      [...body.matchAll(TOKEN)].map(([, name = '', value = '']) => [
        name,
        parseOklch(value),
      ]),
    ),
  }))
}
