import type { locale } from "@/i18n/locale";
import type { messages } from "@/i18n/messages";

// Type next-intl's keys and locale, so a missing message is a type error.
declare module "next-intl" {
  interface AppConfig {
    Locale: typeof locale;
    Messages: typeof messages;
  }
}
