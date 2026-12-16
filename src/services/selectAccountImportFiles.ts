import { open } from '@tauri-apps/plugin-dialog';

/** Return only the explicit selection, including an empty list on cancellation. */
export async function selectAccountImportFiles(): Promise<string[]> {
  const selection = await open({
    multiple: true,
    directory: false,
    filters: [{ name: 'JSON', extensions: ['json'] }],
  });
  if (!selection) return [];
  return Array.isArray(selection) ? selection : [selection];
}
