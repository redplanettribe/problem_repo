import type { Metadata } from "next";
import Link from "next/link";
import { redirect } from "next/navigation";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { UnknownRefusal } from "@/components/unknown-refusal";
import {
  CHECK_LOGIN_CODE_PATH,
  type LoginCodePageError,
  type LoginCodePageNotice,
  SEND_LOGIN_CODE_PATH,
  currentMember,
  loginAttempt,
} from "@/lib/api/members";
import { EXPIRED_LOGIN_PAGE } from "@/lib/expired-login";
import { type OutcomeCopy, readOutcome } from "@/lib/outcome-code";

type SearchParams = Promise<Record<string, string | string[] | undefined>>;

// What refused a typed code, and whether it is said over the form, which a browser with a login
// attempt sees, or in its place. The other way round nothing is said for it: with an attempt, whether
// the code still works is the attempt's to say, and without one there is no form to say it over.
const ERRORS = {
  formato: { copy: "errors.notSixDigits", withAttempt: true },
  incorrecto: { copy: "errors.wrong", withAttempt: true },
  caducado: { copy: "errors.void", withAttempt: false },
  navegador: { copy: "errors.otherBrowser", withAttempt: false },
} as const satisfies OutcomeCopy<
  LoginCodePageError,
  { copy: string; withAttempt: boolean }
>;

const NOTICES = {
  reenviado: "resent",
} as const satisfies OutcomeCopy<LoginCodePageNotice>;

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
  // The address and the state of the code come from the API, through the browser's login
  // cookie, never from the URL.
  const [attempt, query, t] = await Promise.all([
    loginAttempt(),
    searchParams,
    getTranslations("LoginCodePage"),
  ]);

  const refusal = readOutcome(ERRORS, query.error);
  const notice = readOutcome(NOTICES, query.aviso);

  if (!attempt) {
    // Without an attempt there is no address to show, so no form either. The API sends a code
    // typed in such a browser back here to say why: its attempt is gone, or it never had a
    // login cookie. Anyone else has nothing to do on this page.
    const said =
      refusal.copy && !refusal.copy.withAttempt ? refusal.copy.copy : null;
    if (!said && !refusal.unknown) redirect("/entrar");
    return (
      <main className="page">
        {refusal.unknown && <UnknownRefusal />}
        <header className="page-header">
          <h1>{t("title")}</h1>
        </header>
        {said && (
          <p className="form-error" role="alert">
            {t(said)}
          </p>
        )}
        <div className="form-links">
          <Link href="/entrar">{t("askAgain")}</Link>
        </div>
      </main>
    );
  }

  // The code was already verified: the person is picking a Username, or took more than the
  // hour they had to, which the login page says.
  if (attempt.pendingLogin === "live") redirect("/entrar/nombre");
  if (attempt.pendingLogin === "expired") redirect(EXPIRED_LOGIN_PAGE);

  // Whether the code still works is the attempt's to say, so the page says so on any visit,
  // not only after a refused try. The API's outcome in the URL only chooses between the
  // messages about what was typed.
  const codeIsVoid = !attempt.codeCanBeTried;
  let error: string | undefined;
  if (codeIsVoid) {
    error = t("errors.void");
  } else if (refusal.copy?.withAttempt) {
    error = t(refusal.copy.copy, { tries: attempt.triesLeft });
  }

  return (
    <main className="page">
      {refusal.unknown && <UnknownRefusal />}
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
      {notice.copy && !codeIsVoid && (
        <p className="form-status" role="status">
          {t(notice.copy)}
        </p>
      )}
      {/* A plain form the browser itself posts to the Rust API, which sets the session cookie
          and answers 303; it works without JavaScript. `noValidate` leaves the check of the
          digits to the API, so the message is the same Spanish one in every browser. */}
      <form
        className="form"
        method="post"
        action={CHECK_LOGIN_CODE_PATH}
        noValidate
      >
        <label htmlFor="login-code">{t("codeLabel")}</label>
        <input
          id="login-code"
          name="code"
          type="text"
          inputMode="numeric"
          autoComplete="one-time-code"
          disabled={codeIsVoid}
          aria-invalid={error && !codeIsVoid ? true : undefined}
          aria-describedby={error ? "login-code-error" : "login-code-hint"}
        />
        {error ? (
          <p id="login-code-error" className="form-error" role="alert">
            {error}
          </p>
        ) : (
          <p id="login-code-hint">{t("hint")}</p>
        )}
        <button type="submit" disabled={codeIsVoid}>
          {t("submit")}
        </button>
      </form>
      <div className="form-links">
        {/* Asking again is the same form as asking the first time, for the same address: a
            POST the browser itself makes, since it sends an email and voids the earlier
            code. */}
        <form method="post" action={SEND_LOGIN_CODE_PATH}>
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
