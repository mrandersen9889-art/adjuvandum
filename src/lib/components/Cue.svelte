<!--
  Status cue: color plus symbol plus word (spec: "Status cues"), so it reads
  in grayscale print, for color-blind users and to Narrator.
    ● OK (green)   ▲ LOW (amber)   ■ OUT (red)   ○ NOT MEASURED (muted)
-->
<script lang="ts">
  import type { Cue } from '../api';
  let { status, label }: { status: Cue | 'info'; label?: string } = $props();
  const WORD: Record<string, string> = { ok: 'OK', low: 'LOW', out: 'OUT', unmeasured: 'NOT MEASURED', info: 'TO DO' };
</script>

<span class={`status ${status}`}>{label ?? WORD[status]}</span>
