"use client";

import { NextIntlClientProvider } from "next-intl";
import { locale, timeZone } from "@/i18n/locale";
import { messages } from "@/i18n/messages";
import { ServerErrorPage } from "./_components/server-error-page";
import { SiteFooter } from "./_components/site-footer";
import "./globals.css";

// An error in the root layout replaces it, so this renders its own document and provider.
// Without the layout there is no request id; the error's digest, which the "uncaught server
// error" log line carries too, is the reference code instead.
export default function GlobalError({
  error,
}: {
  error: Error & { digest?: string };
}) {
  return (
    <html lang={locale}>
      <body>
        <NextIntlClientProvider
          locale={locale}
          timeZone={timeZone}
          messages={messages}
        >
          <ServerErrorPage reference={error.digest} />
          <SiteFooter />
        </NextIntlClientProvider>
      </body>
    </html>
  );
}
