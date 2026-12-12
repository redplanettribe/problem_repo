import type { Metadata } from "next";
import { NextIntlClientProvider } from "next-intl";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { locale } from "@/i18n/locale";
import { siteOpenGraph } from "@/lib/open-graph";
import { currentRequestId } from "@/lib/request-context";
import { siteUrl } from "@/lib/site-url";
import { RequestIdProvider } from "./_components/request-id";
import { SiteFooter } from "./_components/site-footer";
import { SiteHeader } from "./_components/site-header";
import "./globals.css";

// Every page renders on each request, never from a cache (ADR 0001). Set on the root layout so
// nothing, not even the 404 page, is prerendered at build time with the build's SITE_URL.
export const dynamic = "force-dynamic";

export async function generateMetadata(): Promise<Metadata> {
  const t = await getTranslations("Metadata");
  return {
    // Resolves every relative canonical and Open Graph URL against the canonical origin.
    metadataBase: siteUrl(),
    title: { default: t("siteName"), template: `%s | ${t("siteName")}` },
    applicationName: t("siteName"),
    // Only pages that declare no `openGraph` get this; the others spread siteOpenGraph() themselves.
    openGraph: await siteOpenGraph(),
  };
}

export default async function RootLayout({
  children,
}: {
  children: ReactNode;
}) {
  const requestId = await currentRequestId();
  return (
    <html lang={locale}>
      <body>
        {/* Gives the Client Components (the error page) the server's locale and messages,
            and the request id the 500 page shows. */}
        <NextIntlClientProvider>
          <SiteHeader />
          <RequestIdProvider requestId={requestId}>
            {children}
          </RequestIdProvider>
          <SiteFooter />
        </NextIntlClientProvider>
      </body>
    </html>
  );
}
