import { getTranslations } from "next-intl/server";
import { PostButton } from "./post-button";

export async function EmptyState() {
  const t = await getTranslations("HomePage.empty");

  return (
    <section className="empty-state" aria-labelledby="empty-state-title">
      <svg
        className="empty-state-icon"
        viewBox="0 0 48 48"
        aria-hidden="true"
        focusable="false"
      >
        <rect x="8" y="6" width="32" height="36" rx="4" />
        <path d="M16 18h16M16 26h16M16 34h8" />
      </svg>
      <h2 id="empty-state-title">{t("title")}</h2>
      <p>{t("body")}</p>
      <PostButton />
    </section>
  );
}
