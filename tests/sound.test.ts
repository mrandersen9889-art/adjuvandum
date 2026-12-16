/**
 * Phase 10: action sounds and motion. Which call makes which sound, and that sounds
 * stay quiet when switched off, under reduce motion or battery saver, and in
 * Emergency mode. Each sound opens the audio device and closes it when it ends.
 */
import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';
import { soundFor, play } from '../src/lib/sound';
import { prefs, setSound } from '../src/lib/stores/prefs.svelte';
import { motion } from '../src/lib/stores/motion.svelte';

let opened = 0;
let closed = 0;
class FakeCtx {
  currentTime = 0;
  destination = {};
  constructor() {
    opened++;
  }
  createOscillator() {
    return { type: '', frequency: { value: 0 }, connect: (x: unknown) => x, start() {}, stop() {} };
  }
  createGain() {
    const g = { gain: { setValueAtTime() {}, exponentialRampToValueAtTime() {} }, connect: (x: unknown) => x };
    return g;
  }
  close() {
    closed++;
    return Promise.resolve();
  }
}

beforeEach(() => {
  opened = closed = 0;
  (window as unknown as { AudioContext: unknown }).AudioContext = FakeCtx;
  setSound(true);
  prefs.volume = 60;
  motion.reduce = motion.saver = false;
  delete document.documentElement.dataset.emergency;
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
  delete (window as unknown as { AudioContext?: unknown }).AudioContext;
});

describe('action sounds', () => {
  it('a save ticks, finishing plays done, and unlocking or reading is quiet', () => {
    expect(soundFor('saveGoal')).toBe('save');
    expect(soundFor('addLots')).toBe('save');
    expect(soundFor('runTask')).toBe('done');
    expect(soundFor('kidsChoreDone')).toBe('done');
    expect(soundFor('unlock')).toBeNull();
    expect(soundFor('restoreBackup')).toBeNull();
    expect(soundFor('products')).toBeNull();
    expect(soundFor('startEmergency')).toBeNull();
  });

  it('plays, then closes the audio device when the tone ends', () => {
    play('done');
    expect(opened).toBe(1);
    vi.runAllTimers();
    expect(closed).toBe(1);
  });

  it('stays quiet when switched off, at zero volume, resting, or in Emergency mode', () => {
    setSound(false);
    play('save');
    setSound(true);
    prefs.volume = 0;
    play('save');
    prefs.volume = 60;
    motion.saver = true;
    play('save');
    motion.saver = false;
    motion.reduce = true;
    play('save');
    motion.reduce = false;
    document.documentElement.dataset.emergency = 'on';
    play('alert');
    expect(opened).toBe(0);
    // The sample buttons in Settings play even so.
    play('save', true);
    expect(opened).toBe(1);
  });
});
