// The site is Spanish only, served without a locale prefix (`/`, not `/es`), so next-intl
// runs without i18n routing: no middleware, no `[locale]` segment.
export const locale = "es";

// Ecuador, for Open Graph's `og:locale`.
export const openGraphLocale = "es_EC";

// Dates render in Quito's time zone whatever zone the server runs in.
export const timeZone = "America/Guayaquil";
