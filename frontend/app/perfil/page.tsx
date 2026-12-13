import type { Metadata } from "next";
import Link from "next/link";
import { redirect } from "next/navigation";
import { getFormatter, getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { countOwnProblems, publicPagePath } from "@/lib/api/problems";
import { currentMemberWithCurrentConsent } from "@/lib/consent";
import { OPERATOR_EMAIL } from "@/lib/operator";

export async function generateMetadata(): Promise<Metadata> {
  const t = await getTranslations("ProfilePage");
  return {
    title: t("title"),
    // Private to the Member it shows.
    robots: { index: false, follow: false },
  };
}

export default async function ProfilePage() {
  const member = await currentMemberWithCurrentConsent();
  if (!member) redirect("/entrar");
  const [t, format, problemsPosted] = await Promise.all([
    getTranslations("ProfilePage"),
    getFormatter(),
    countOwnProblems(member.usernameFolded),
  ]);
  const publicPage = publicPagePath(member.usernameFolded);

  return (
    <main className="page">
      <header className="page-header">
        <h1>{t("title")}</h1>
      </header>
      <dl className="profile">
        <div>
          <dt>{t("username.label")}</dt>
          <dd>
            {member.username}
            <p className="profile-hint">{t("username.hint")}</p>
          </dd>
        </div>
        <div>
          <dt>{t("email.label")}</dt>
          <dd>
            {member.email}
            <p className="profile-hint">{t("email.hint")}</p>
          </dd>
        </div>
      </dl>
      <p>
        {t.rich("consented", {
          date: format.dateTime(new Date(member.consentedAt), {
            dateStyle: "long",
          }),
          when: (chunks: ReactNode) => (
            <time dateTime={member.consentedAt}>{chunks}</time>
          ),
          privacy: (chunks: ReactNode) => (
            <Link href="/privacidad">{chunks}</Link>
          ),
        })}
      </p>
      <p>
        {t.rich("dataRequests", {
          email: OPERATOR_EMAIL,
          contact: (chunks: ReactNode) => (
            <a href={`mailto:${OPERATOR_EMAIL}`}>{chunks}</a>
          ),
        })}
      </p>
      <section className="profile-section">
        <h2>{t("posted.title")}</h2>
        {problemsPosted > 0 ? (
          <>
            <p>
              {t.rich("posted.problems", {
                count: problemsPosted,
                page: (chunks: ReactNode) => (
                  <Link href={publicPage}>{chunks}</Link>
                ),
              })}
            </p>
            <p className="form-hint">{t("posted.hint")}</p>
          </>
        ) : (
          <>
            <p>{t("posted.nothing")}</p>
            <p>
              <Link href={publicPage}>{t("posted.link")}</Link>
            </p>
          </>
        )}
      </section>
      <section className="profile-section">
        <h2>{t("leave.title")}</h2>
        <p>{t("leave.body")}</p>
        <p>
          <Link href="/perfil/dejar">{t("leave.link")}</Link>
        </p>
      </section>
    </main>
  );
}
