import type { Settings } from '@lacrax/lib/api';
import type { T } from '@lacrax/lib/i18n';

// Those that Lacrax knows how to open, by the name that the settings keep.
export const EDITORS = [
  ['code', 'VS Code'],
  ['cursor', 'Cursor'],
] as const;

// By the name of the one that the person uses.
export function openInEditor(t: T, settings: Pick<Settings, 'editor'>) {
  const [, editor] = EDITORS.find(([id]) => id === settings.editor) ?? EDITORS[0];
  return t`Open in ${editor}`;
}
