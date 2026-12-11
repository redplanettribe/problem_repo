import { getFormatter, getTranslations } from "next-intl/server";

// "Publicado el <fecha>", as the list and a Problem's page both show it.
export async function PublishedOn({ createdAt }: { createdAt: string }) {
  const [t, format] = await Promise.all([
    getTranslations("Problem"),
    getFormatter(),
  ]);
  return (
    <time dateTime={createdAt}>
      {t("publishedOn", {
        date: format.dateTime(new Date(createdAt), { dateStyle: "long" }),
      })}
    </time>
  );
}
