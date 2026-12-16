/** Theme follows Windows, can be overridden, and high contrast works both ways. */
import { describe, it, expect, beforeEach } from 'vitest';
import { changeWindowsSetting } from './setup';
import { loadPrefs, setTheme, setContrast, setTextScale, prefs } from '../src/lib/stores/prefs.svelte';

const root = () => document.documentElement;

beforeEach(() => {
  changeWindowsSetting({ dark: true, contrastMore: false });
  setTheme('system');
  setContrast('system');
  setTextScale(100);
});

describe('display preferences', () => {
  it('follows Windows light and dark, live, without polling', () => {
    loadPrefs();
    expect(root().dataset.theme).toBe('dark');
    changeWindowsSetting({ dark: false }); // Windows switches to light
    expect(root().dataset.theme).toBe('light');
    changeWindowsSetting({ dark: true });
    expect(root().dataset.theme).toBe('dark');
  });

  it('can be set to always dark or always light', () => {
    changeWindowsSetting({ dark: false });
    setTheme('dark');
    expect(root().dataset.theme).toBe('dark');
    setTheme('light');
    changeWindowsSetting({ dark: true });
    expect(root().dataset.theme).toBe('light');
  });

  it('high contrast follows Windows or can be switched on', () => {
    changeWindowsSetting({ contrastMore: true });
    expect(root().dataset.contrast).toBe('high');
    setContrast('normal');
    expect(root().dataset.contrast).toBeUndefined();
    setContrast('high');
    changeWindowsSetting({ contrastMore: false });
    expect(root().dataset.contrast).toBe('high');
  });

  it('text size is limited to 100-200% in steps of 10', () => {
    setTextScale(260);
    expect(prefs.textScale).toBe(200);
    setTextScale(40);
    expect(prefs.textScale).toBe(100);
    setTextScale(134);
    expect(root().style.fontSize).toBe('130%');
  });

  it('remembers choices between launches', () => {
    setTheme('light');
    setTextScale(170);
    prefs.theme = 'system';
    prefs.textScale = 100;
    loadPrefs();
    expect(prefs.theme).toBe('light');
    expect(prefs.textScale).toBe(170);
  });
});
