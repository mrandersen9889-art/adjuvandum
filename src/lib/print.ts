/**
 * Print a page straight from the app, with no file saved.
 *
 * The page (the binder, or one quick card) is loaded into a hidden frame from
 * memory (a blob: URL) and that frame's own Print is called, so Windows'
 * print dialog shows just the card or binder, not the app around it. The
 * dialog also offers "Microsoft Print to PDF" for a PDF copy.
 */
import atk400 from '@fontsource/atkinson-hyperlegible/files/atkinson-hyperlegible-latin-400-normal.woff2?url';
import atk700 from '@fontsource/atkinson-hyperlegible/files/atkinson-hyperlegible-latin-700-normal.woff2?url';

/** The app's body font for the printed page: the frame is a separate page, so it is declared there too. */
function fontFaces(): string {
  const face = (file: string, weight: number) =>
    `@font-face{font-family:'Atkinson Hyperlegible';font-weight:${weight};font-style:normal;src:url('${new URL(file, location.href).href}') format('woff2')}`;
  return `<style>${face(atk400, 400)}${face(atk700, 700)}</style>`;
}

export function printHtml(html: string): Promise<void> {
  return new Promise((resolve, reject) => {
    if (typeof URL.createObjectURL !== 'function') return reject(new Error('Printing is not available here.'));
    const page = /<head[^>]*>/i.test(html) ? html.replace(/<head[^>]*>/i, (h) => h + fontFaces()) : fontFaces() + html;
    const url = URL.createObjectURL(new Blob([page], { type: 'text/html' }));
    const frame = document.createElement('iframe');
    frame.setAttribute('aria-hidden', 'true');
    frame.tabIndex = -1;
    frame.style.cssText = 'position:fixed;right:0;bottom:0;width:0;height:0;border:0;visibility:hidden';
    const done = () => {
      setTimeout(() => {
        frame.remove();
        URL.revokeObjectURL(url);
      }, 1000);
    };
    frame.onload = async () => {
      try {
        // The font must be loaded before printing, or the page prints in the fallback.
        await frame.contentDocument?.fonts?.ready;
        frame.contentWindow!.focus();
        frame.contentWindow!.print(); // waits while the print dialog is open
        resolve();
      } catch (e) {
        reject(e instanceof Error ? e : new Error('Printing failed.'));
      } finally {
        done();
      }
    };
    frame.src = url;
    document.body.appendChild(frame);
  });
}
