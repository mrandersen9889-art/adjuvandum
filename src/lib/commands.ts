/** An entry in the Ctrl+K search: a screen to go to, or an action to run. */
export interface Command {
  id: string;
  label: string;
  group: 'Go to' | 'Action';
  keywords?: string;
  shortcut?: string;
  run: () => void;
}
