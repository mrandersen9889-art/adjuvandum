/**
 * Entry point for the interface. Loads the bundled fonts (copied into the app
 * at build time, never fetched from the internet), applies the display
 * preferences, then starts App.svelte, or, in the Table's own window
 * (index.html?window=table), TableWindow.svelte, or in the second window (index.html?window=aside,
 * audit A1), AsideWindow.svelte.
 */
import '@fontsource/atkinson-hyperlegible/400.css';
import '@fontsource/atkinson-hyperlegible/400-italic.css';
import '@fontsource/atkinson-hyperlegible/700.css';
import '@fontsource/big-shoulders-stencil/700.css';
import '@fontsource/big-shoulders-stencil/800.css';
import './lib/styles/theme.css';

import { mount } from 'svelte';
import App from './App.svelte';
import TableWindow from './lib/screens/TableWindow.svelte';
import AsideWindow from './lib/screens/AsideWindow.svelte';
import { loadPrefs } from './lib/stores/prefs.svelte';
import { startMotion } from './lib/stores/motion.svelte';
import { startSounds } from './lib/sound';

loadPrefs();
// Motion and sound rest under reduce motion or battery saver; action sounds follow each save.
startMotion();
startSounds();

// Which window this is: the main one, the Table's, or the second window (aside, audit A1).
const which = new URLSearchParams(window.location.search).get('window');
const Root = which === 'table' ? TableWindow : which === 'aside' ? AsideWindow : App;

export default mount(Root, { target: document.getElementById('app')! });
