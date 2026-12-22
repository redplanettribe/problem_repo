import Link from "next/link";
import { getTranslations } from "next-intl/server";
import { SOLUTION_POSTING_PATH } from "@/lib/api/solutions";

/**
 * "Publicar un Problema" and "Publicar una Solución", side by side in the header of the list of
 * either, for everyone: each page sends a person who is not logged in to log in and back.
 */
export async function PostingLinks() {
  const t = await getTranslations("PostingLinks");
  return (
    <div className="posting-links">
      <Link className="button" href="/publicar">
        {t("problem")}
      </Link>
      <Link className="button" href={SOLUTION_POSTING_PATH}>
        {t("solution")}
      </Link>
    </div>
  );
}
