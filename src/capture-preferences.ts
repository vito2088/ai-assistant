/** Automatic translation is a child of automatic text recognition. */
export function captureTextPreferences(value: unknown): { autoOcr: boolean; autoTranslate: boolean } {
  const saved = value && typeof value === 'object' ? value as Record<string, unknown> : {};
  const autoOcr = saved.autoOcr === true;
  return { autoOcr, autoTranslate: autoOcr && saved.autoTranslate === true };
}
