import type { Metadata } from "next";
import { getTranslations } from "next-intl/server";
import { openGraphLocale } from "@/i18n/locale";

type OpenGraph = NonNullable<Metadata["openGraph"]>;

// The Open Graph fields every page shares: the site's name, its locale and its one preview image,
// public/og-image.png. A page's own `openGraph` replaces the layout's instead of merging with it,
// so a page that declares one spreads this into it, or its link previews without the image.
// WhatsApp shows the image only under 300 KB; the width and height let it lay out the preview
// before the image arrives.
export async function siteOpenGraph(): Promise<OpenGraph> {
  const t = await getTranslations("Metadata");
  return {
    siteName: t("siteName"),
    locale: openGraphLocale,
    images: [
      {
        url: "/og-image.png",
        type: "image/png",
        width: 1200,
        height: 630,
        alt: t("imageAlt"),
      },
    ],
  };
}
