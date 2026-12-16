/**
 * Reading a file the household picked, in memory. Household documents and
 * photos go straight into the encrypted database; nothing is copied to disk.
 */
export function readAsBase64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const r = new FileReader();
    r.onload = () => {
      const url = String(r.result);
      resolve(url.slice(url.indexOf(',') + 1));
    };
    r.onerror = () => reject(new Error('The file could not be read.'));
    r.readAsDataURL(file);
  });
}

/** A blob: URL for bytes held in memory (for the PDF viewer). Revoke it when done. */
export function blobUrl(base64: string, mime: string): string | null {
  if (typeof URL.createObjectURL !== 'function') return null;
  const bin = atob(base64);
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  return URL.createObjectURL(new Blob([bytes], { type: mime }));
}

export function sizeText(bytes: number | null): string {
  if (bytes == null) return '';
  return bytes >= 1e6 ? `${(bytes / 1e6).toFixed(1)} MB` : `${Math.max(1, Math.round(bytes / 1e3))} KB`;
}
