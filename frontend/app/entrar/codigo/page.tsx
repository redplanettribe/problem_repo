import type { Metadata } from "next";
import Link from "next/link";
import { redirect } from "next/navigation";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { currentMember, loginAttempt } from "@/lib/api/members";
import { SEND_LOGIN_CODE_ACTION } from "@/lib/login";

type SearchParams = Promise<Record<string, string | string[] | undefined>>;

export async function generateMetadata(): Promise<Metadata> {
  const t = await getTranslations("LoginCodePage");
  return {
    title: t("title"),
    // A step of logging in, which shows only to the browser that asked for the code.
    robots: { index: false, follow: false },
  };
}

export default async function LoginCodePage({
  searchParams,
}: {
  searchParams: SearchParams;
}) {
  if (await currentMember()) redirect("/");
  // The address comes from the API, through the browser's login cookie, never from the URL.
  const attempt = await loginAttempt();
  if (!attempt) redirect("/entrar");
  const [query, t] = await Promise.all([
    searchParams,
    getTranslations("LoginCodePage"),
  ]);

  return (
    <main className="page">
      <header className="page-header">
        <h1>{t("title")}</h1>
        <p>
          {t.rich("sentTo", {
            email: attempt.email,
            address: (chunks: ReactNode) => (
              <strong className="email-address">{chunks}</strong>
            ),
          })}
        </p>
      </header>
      {query.aviso === "reenviado" && (
        <p className="form-status" role="status">
          {t("resent")}
        </p>
      )}
      <p>{t("hint")}</p>
      <div className="form-links">
        {/* Asking again is the same form as asking the first time, for the same address: a
            POST the browser itself makes, since it sends an email and voids the earlier
            code. */}
        <form method="post" action={SEND_LOGIN_CODE_ACTION}>
          <input type="hidden" name="email" value={attempt.email} />
          <button type="submit" className="link-button">
            {t("resend")}
          </button>
        </form>
        <Link href="/entrar">{t("otherEmail")}</Link>
      </div>
    </main>
  );
}
