<!--
  Reads QR codes with this laptop's camera (Phase 9, a backup to Bluetooth).
  The camera is on only while this is open, and reads about five frames a second;
  closing it turns the camera off. Codes are decoded here by the bundled jsQR
  library; nothing leaves the computer.
-->
<script lang="ts">
  import jsQR from 'jsqr';
  import { Assembler, type QrKind } from '../qr';

  let { kind, onresult, oncancel }: { kind: QrKind; onresult: (text: string) => void; oncancel: () => void } = $props();

  let video: HTMLVideoElement | undefined = $state();
  // Pictures of codes (a phone photo, a screenshot): read the same way as the camera.
  let fromFiles: Assembler | null = null;
  let fileMsg = $state('');
  async function readPictures(files: FileList | null) {
    if (!files?.length) return;
    fileMsg = '';
    let found = 0;
    for (const f of Array.from(files)) {
      const url = URL.createObjectURL(f);
      try {
        const img = new Image();
        await new Promise<void>((res, rej) => {
          img.onload = () => res();
          img.onerror = () => rej(new Error('not a picture'));
          img.src = url;
        });
        const c = document.createElement('canvas');
        c.width = img.naturalWidth;
        c.height = img.naturalHeight;
        const ctx = c.getContext('2d');
        if (!ctx) continue;
        ctx.drawImage(img, 0, 0);
        const data = ctx.getImageData(0, 0, c.width, c.height);
        const code = jsQR(data.data, data.width, data.height, { inversionAttempts: 'attemptBoth' });
        fromFiles ??= new Assembler(kind);
        const p = code?.data ? fromFiles.add(code.data) : null;
        if (p) {
          found++;
          have = p.have;
          of = p.of;
          if (p.text) {
            onresult(p.text);
            return;
          }
        }
      } catch {
        /* not a picture we can read */
      } finally {
        URL.revokeObjectURL(url);
      }
    }
    fileMsg = found
      ? `Read ${have} of ${of} codes. Open the pictures of the rest.`
      : 'No Adjuvandum code found in that picture. Try a sharper photo, square on, filling most of the picture.';
  }
  let status = $state('Starting the camera…');
  let err = $state('');
  let have = $state(0);
  let of = $state(0);

  $effect(() => {
    const asm = new Assembler(kind);
    let stream: MediaStream | null = null;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let stopped = false;
    const canvas = document.createElement('canvas');
    const ctx = canvas.getContext('2d', { willReadFrequently: true });

    function tick() {
      if (stopped || !video || !ctx) return;
      if (video.readyState >= 2 && video.videoWidth) {
        canvas.width = video.videoWidth;
        canvas.height = video.videoHeight;
        ctx.drawImage(video, 0, 0);
        const img = ctx.getImageData(0, 0, canvas.width, canvas.height);
        const code = jsQR(img.data, img.width, img.height, { inversionAttempts: 'dontInvert' });
        if (code?.data) {
          const p = asm.add(code.data);
          if (p) {
            have = p.have;
            of = p.of;
            status = p.of > 1 ? `Read ${p.have} of ${p.of} codes.` : 'Read.';
            if (p.text) {
              stop();
              onresult(p.text);
              return;
            }
          }
        }
      }
      timer = setTimeout(tick, 200);
    }
    function stop() {
      stopped = true;
      clearTimeout(timer);
      stream?.getTracks().forEach((t) => t.stop());
    }

    if (!navigator.mediaDevices?.getUserMedia) {
      err = 'This computer has no camera the app can use. Use the USB stick instead.';
    } else {
      navigator.mediaDevices
        .getUserMedia({ video: { facingMode: 'environment' }, audio: false })
        .then((s) => {
          if (stopped) return s.getTracks().forEach((t) => t.stop());
          stream = s;
          if (video) {
            video.srcObject = s;
            video.play().catch(() => {});
          }
          status = 'Point the camera at their screen.';
          tick();
        })
        .catch(() => (err = 'The camera could not be opened (it may be off, in use, or not allowed). Use the USB stick instead.'));
    }
    return stop;
  });
</script>

<div class="scan">
  <!-- svelte-ignore a11y_media_has_caption -->
  <video bind:this={video} muted playsinline aria-label="Camera view"></video>
  {#if err}
    <p class="error" role="alert">{err}</p>
  {:else}
    <p role="status">{status}</p>
    {#if of > 1}<progress max={of} value={have} aria-label="Codes read">{have} of {of}</progress>{/if}
  {/if}
  <div class="field">
    <label for={`qr-pics-${kind}`}>Or open pictures of the codes (a phone photo or a screenshot)</label>
    <input id={`qr-pics-${kind}`} type="file" accept="image/*" multiple onchange={(e) => readPictures(e.currentTarget.files)} />
  </div>
  {#if fileMsg}<p role="status">{fileMsg}</p>{/if}
  <button type="button" onclick={oncancel}>Stop the camera</button>
</div>

<style>
  .scan video {
    width: min(22rem, 90vw);
    background: #000;
    border-radius: 0.3rem;
    display: block;
  }
  progress {
    width: min(22rem, 90vw);
  }
</style>
