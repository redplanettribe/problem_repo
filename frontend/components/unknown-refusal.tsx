import { getTranslations } from "next-intl/server";

/**
 * Says that what was sent was refused, when the page does not know the `error` the API sent it
 * back with, so that no refusal is silent. A page shows it once, at its top.
 */
export async function UnknownRefusal() {
  const t = await getTranslations("UnknownRefusal");
  return (
    <p className="form-error" role="alert">
      {t("notDone")}
    </p>
  );
}
