/**
 * QR codes for Community: long text is split across a loop of codes and put
 * back together in any order; stray codes and repeats are ignored.
 */
import { describe, it, expect } from 'vitest';
import { Assembler, frames, PIECE, svg } from '../src/lib/qr';

describe('QR loops', () => {
  it('a card fits in one code', () => {
    expect(frames('{"adjcard":1}', 'c')).toHaveLength(1);
  });

  it('a package is split and rebuilt in any order, with repeats', () => {
    const text = 'x'.repeat(PIECE * 3 + 17) + 'end';
    const f = frames(text, 'p', 'ABCD');
    expect(f).toHaveLength(4);
    const a = new Assembler('p');
    expect(a.add(f[2])!.have).toBe(1);
    expect(a.add(f[2])!.have).toBe(1);
    a.add(f[0]);
    a.add(f[3]);
    const last = a.add(f[1])!;
    expect(last.have).toBe(4);
    expect(last.text).toBe(text);
  });

  it('ignores codes that are not ours, and starts again on a new loop', () => {
    const a = new Assembler('p');
    expect(a.add('https://example.com')).toBeNull();
    expect(a.add(frames('card', 'c')[0])).toBeNull();
    a.add(frames('aaaa'.repeat(400), 'p', 'AAAA')[0]);
    const p = a.add(frames('bb', 'p', 'BBBB')[0])!;
    expect(p.text).toBe('bb');
  });

  it('draws a code offline as SVG', async () => {
    expect(await svg(frames('hello', 'c')[0])).toMatch(/^<svg/);
  });
});
