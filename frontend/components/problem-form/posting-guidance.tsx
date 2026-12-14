import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";

// The column beside the form, which stays when a block or a cap replaces it: what a good
// Problem is, what happens once it is posted, what the Categories and Tags are for, under which
// Username, and what not to write.
// The prototype's lines about voting and proposing a Solution wait for the specs that make
// them true.
export async function PostingGuidance({ username }: { username: string }) {
  const t = await getTranslations("PostingPage.guidance");
  return (
    <aside className="posting-guidance">
      <h2>{t("goodProblem.heading")}</h2>
      <ul>
        <li>{t("goodProblem.need")}</li>
        <li>{t("goodProblem.understood")}</li>
        <li>{t("goodProblem.noPeople")}</li>
      </ul>
      <h2>{t("afterwards.heading")}</h2>
      <ul>
        <li>
          {t.rich("afterwards.listed", {
            username,
            strong: (chunks: ReactNode) => <strong>{chunks}</strong>,
          })}
        </li>
        <li>{t("afterwards.public")}</li>
      </ul>
      <p>{t("categories")}</p>
      <p>{t("tags")}</p>
      <p>{t("publicNote", { username })}</p>
      <p>
        {t.rich("rules", {
          // In a new tab, so reading the rules does not lose what was typed.
          rules: (chunks: ReactNode) => (
            <Link href="/normas" target="_blank">
              {chunks}
            </Link>
          ),
        })}
      </p>
    </aside>
  );
}
