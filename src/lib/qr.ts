/**
 * QR codes for Community (Phase 9): a backup to Bluetooth and the USB stick.
 *
 * A household card fits in one code. A package (several kilobytes) is split
 * across a short loop of codes; the other laptop's camera reads them in any
 * order until it has them all.
 *
 *   frame = "ADJQ1|" kind "|" set "|" index "|" count "|" piece
 *   kind  = c (card) or p (package);  set = 4 letters shared by one loop
 *
 * Nothing here is secret: a card is public, and a package is already sealed
 * and signed for the one household it is addressed to.
 */
import QRCode from 'qrcode';

export type QrKind = 'c' | 'p';
const MAGIC = 'ADJQ1';
/** Characters per code: small enough for a laptop webcam to read off a screen. */
export const PIECE = 600;

function setId(): string {
  const a = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789';
  return Array.from({ length: 4 }, () => a[Math.floor(Math.random() * a.length)]).join('');
}

/** Split text into frames for one loop of codes. */
export function frames(text: string, kind: QrKind, set: string = setId()): string[] {
  const n = Math.max(1, Math.ceil(text.length / PIECE));
  return Array.from({ length: n }, (_, i) => `${MAGIC}|${kind}|${set}|${i + 1}|${n}|${text.slice(i * PIECE, (i + 1) * PIECE)}`);
}

/** One code as an SVG picture (drawn here, offline). */
export async function svg(frame: string): Promise<string> {
  return QRCode.toString(frame, { type: 'svg', errorCorrectionLevel: 'M', margin: 2 });
}

export interface Progress {
  kind: QrKind;
  have: number;
  of: number;
  /** The whole text, once every piece has been read. */
  text: string | null;
}

/** Gathers the frames of one loop, in any order, ignoring repeats and other loops. */
export class Assembler {
  private set: string | null = null;
  private kind: QrKind | null = null;
  private of = 0;
  private pieces = new Map<number, string>();
  constructor(private want: QrKind) {}

  /** Read one frame. Returns the progress, or null when it is not one of ours. */
  add(frame: string): Progress | null {
    const m = /^ADJQ1\|([cp])\|([A-Z0-9]{4})\|(\d+)\|(\d+)\|([\s\S]*)$/.exec(frame);
    if (!m) return null;
    const [, kind, set, i, n, piece] = m;
    if (kind !== this.want) return null;
    const idx = Number(i);
    const count = Number(n);
    if (!(count >= 1 && idx >= 1 && idx <= count)) return null;
    if (this.set !== set) {
      // A new loop (the other screen started over, or showed a newer package): start again.
      this.set = set;
      this.kind = kind as QrKind;
      this.of = count;
      this.pieces.clear();
    }
    this.pieces.set(idx, piece);
    const done = this.pieces.size === this.of;
    return {
      kind: this.kind!,
      have: this.pieces.size,
      of: this.of,
      text: done ? Array.from({ length: this.of }, (_, k) => this.pieces.get(k + 1)!).join('') : null,
    };
  }
}
