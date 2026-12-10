import type { Metadata } from "next";
import Link from "next/link";
import { redirect } from "next/navigation";
import { getTranslations } from "next-intl/server";
import { LEAVE_THE_SITE_PATH, currentMember } from "@/lib/api/members";

export async function generateMetadata(): Promise<Metadata> {
  const t = await getTranslations("LeavePage");
  return {
    title: t("title"),
    // Private to the Member it speaks to.
    robots: { index: false, follow: false },
  };
}

// What leaving does, in the order the page says it.
const CONSEQUENCES = [
  "erased",
  "sessions",
  "username",
  "posts",
  "comingBack",
] as const;

export default async function LeavePage() {
  const member = await currentMember();
  if (!member) redirect("/entrar");
  const t = await getTranslations("LeavePage");

  return (
    <main className="page">
      <header className="page-header">
        <h1>{t("title")}</h1>
        <p>{t("lead")}</p>
      </header>
      <ul className="consequences">
        {CONSEQUENCES.map((consequence) => (
          <li key={consequence}>
            {t(`consequences.${consequence}`, { username: member.username })}
          </li>
        ))}
      </ul>
      {/* A plain form the browser itself posts to the Rust API, which erases the Member, clears
          the cookies and answers 303 to the home page; it works without JavaScript. Opening this
          page changes nothing, and no Login code is asked for: this page is the confirmation
          (ADR 0017). */}
      <form className="form" method="post" action={LEAVE_THE_SITE_PATH}>
        <button type="submit">{t("confirm")}</button>
      </form>
      <div className="form-links">
        <Link href="/perfil">{t("stay")}</Link>
      </div>
    </main>
  );
}
