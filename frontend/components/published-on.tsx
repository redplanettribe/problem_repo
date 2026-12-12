import { getFormatter, getTranslations } from "next-intl/server";

// One component, so the list and a Problem's page never word or format the date differently.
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
