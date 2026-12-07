"use client";

import { NextIntlClientProvider } from "next-intl";
import { locale, timeZone } from "@/i18n/locale";
import { messages } from "@/i18n/messages";
import { ServerErrorPage } from "./server-error-page";
import "./globals.css";

// An error in the root layout replaces it, so this renders its own document and provider.
export default function GlobalError() {
  return (
    <html lang={locale}>
      <body>
        <NextIntlClientProvider
          locale={locale}
          timeZone={timeZone}
          messages={messages}
        >
          <ServerErrorPage />
        </NextIntlClientProvider>
      </body>
    </html>
  );
}
