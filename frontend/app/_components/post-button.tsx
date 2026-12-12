import Link from "next/link";
import { getTranslations } from "next-intl/server";

// The list's way to the form, beside its heading and again as the empty list's call to action.
export async function PostButton() {
  const t = await getTranslations("HomePage");
  return (
    <Link className="button" href="/publicar">
      {t("post")}
    </Link>
  );
}
