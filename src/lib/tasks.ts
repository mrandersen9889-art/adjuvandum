/** Multi-step user actions shared by Settings and the Ctrl+K search. */
import { api, today } from './api';

/** Ask where to save, then write the change history as CSV. Null if canceled. */
export async function exportChangeLogInteractive(): Promise<string | null> {
  const day = today();
  const path = await api.chooseSavePath(`adjuvandum-change-history-${day}.csv`);
  if (!path) return null;
  const n = await api.exportChangeLog(path);
  return `Exported ${n} ${n === 1 ? 'row' : 'rows'} to ${path}`;
}
