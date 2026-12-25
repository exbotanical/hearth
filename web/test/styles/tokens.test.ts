import { describe, expect, it } from 'vitest'

import tokens from '../../src/styles/tokens.css?raw'
import {
  CONTRAST_PAIRS,
  contrastRatio,
  parseOklch,
  tokenBlocks,
  TONES,
} from '../support/contrast'

import type { Oklch, TokenBlock } from '../support/contrast'

const BLOCKS = tokenBlocks(tokens)

function token(block: TokenBlock, name: string): Oklch {
  const value = block.tokens.get(name)
  if (value === undefined) {
    throw new Error(`${block.appearance} has no --${name}`)
  }
  return value
}

describe('tokens', () => {
  it('computes white on black as 21:1', () => {
    expect(contrastRatio(parseOklch('1 0 0'), parseOklch('0 0 0'))).toBeCloseTo(21, 2)
  })

  it('defines exactly one light and one dark appearance with the same tokens', () => {
    const [light, dark] = BLOCKS.map(block => [...block.tokens.keys()].sort())
    expect({ appearances: BLOCKS.map(block => block.appearance), light }).toEqual({
      appearances: ['light', 'dark'],
      light: dark,
    })
  })

  it.each(
    BLOCKS.flatMap(block =>
      CONTRAST_PAIRS.map(([fg, bg, min]) => ({
        appearance: block.appearance,
        block,
        fg,
        bg,
        min,
      })),
    ),
  )('$appearance: --$fg on --$bg reaches $min:1', ({ block, fg, bg, min }) => {
    expect(contrastRatio(token(block, fg), token(block, bg))).toBeGreaterThanOrEqual(min)
  })

  it.each(BLOCKS)('$appearance gives each status its own colour', block => {
    const colours = TONES.map(name => {
      const { l, c, h } = token(block, name)
      return `${l} ${c} ${h}`
    })
    expect(new Set(colours).size).toBe(TONES.length)
  })
})
