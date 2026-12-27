function normalizeLanguage(language: string): string {
  return language.trim().toLowerCase().replace(/_/g, "-");
}

function uniqueLanguages(languages: readonly string[]): string[] {
  const result: string[] = [];
  const seen = new Set<string>();
  for (const raw of languages) {
    const language = normalizeLanguage(raw);
    if (!language || seen.has(language)) continue;
    seen.add(language);
    result.push(language);
    const base = language.split("-")[0];
    if (base && !seen.has(base)) {
      seen.add(base);
      result.push(base);
    }
  }
  return result;
}

export function buildAudioLanguagePreferences({
  originalLanguage,
  deviceLanguages = [],
  fallbackLanguages = ["en", "nl"],
}: {
  originalLanguage?: string | null;
  deviceLanguages?: readonly string[];
  fallbackLanguages?: readonly string[];
}): string[] {
  return uniqueLanguages([
    originalLanguage ?? "",
    ...deviceLanguages,
    ...fallbackLanguages,
  ]);
}

export function pickPreferredAudioLanguage(
  available: readonly string[],
  preferred: readonly string[],
): string {
  const normalized = available
    .map((raw) => {
      const value = normalizeLanguage(raw);
      return { raw, value, base: value.split("-")[0] };
    })
    .filter((language) => language.value);

  for (const rawPreference of preferred) {
    const preference = normalizeLanguage(rawPreference);
    if (!preference) continue;
    const exact = normalized.find((language) => language.value === preference);
    if (exact) return exact.raw;
    const base = preference.split("-")[0];
    const baseMatch = normalized.find((language) => language.base === base);
    if (baseMatch) return baseMatch.raw;
  }
  return "";
}
