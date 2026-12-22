import type { Metadata } from "next";
import Link from "next/link";
import { redirect } from "next/navigation";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import {
  SEND_LOGIN_CODE_PATH,
  currentMember,
  loginAttempt,
  wasLoggingIn,
} from "@/lib/api/members";
import { waitIn } from "@/lib/outcome-parameters";

type SearchParams = Promise<Record<string, string | string[] | undefined>>;

export async function generateMetadata(): Promise<Metadata> {
  const t = await getTranslations("LoginPage");
  return {
    title: t("title"),
    description: t("description"),
    alternates: { canonical: "/entrar" },
  };
}

// The minutes to wait the API put in the URL, always minutes here. A URL can be edited, so one that
// names none reads as one.
function minutesToWait(query: Awaited<SearchParams>): number {
  const wait = waitIn(query);
  return wait !== null && "minutes" in wait ? wait.minutes : 1;
}

export default async function LoginPage({
  searchParams,
}: {
  searchParams: SearchParams;
}) {
  // Someone who is already logged in has nothing to do here.
  if (await currentMember()) redirect("/");
  const [attempt, query, t] = await Promise.all([
    loginAttempt(),
    searchParams,
    getTranslations("LoginPage"),
  ]);
  // Someone who proved their address less than an hour ago goes on to pick a Username, without
  // a new code.
  if (attempt?.pendingLogin === "live") redirect("/entrar/nombre");

  // Where to return the person to once logged in, as a code: the form passes it on to the API,
  // which keeps it only when it is on the list it holds, and ignores it otherwise. It is never
  // an address, so this page has nothing to check.
  const destination =
    typeof query.destino === "string" && query.destino !== ""
      ? query.destino
      : undefined;

  // The API sends the browser back here with why no code was sent; the copy is chosen here.
  // An outcome this page does not know shows no message.
  let error: string | undefined;
  switch (query.error) {
    case "caducado":
      error = t("errors.tooLate");
      break;
    case "correo":
      error = t("errors.invalidEmail");
      break;
    case "limite":
      error = t("errors.tooMany", { minutes: minutesToWait(query) });
      break;
    case "cerrado":
      error = t("errors.closed");
      break;
    default:
      // Arriving with a Pending login whose hour passed, whatever the URL says: still stored,
      // or already deleted by the hourly cleanup, which leaves a login cookie that names
      // nothing. A Login code that ran out and was cleaned up reads the same, and the copy
      // fits it too.
      if (
        attempt?.pendingLogin === "expired" ||
        (!attempt && (await wasLoggingIn()))
      ) {
        error = t("errors.tooLate");
      }
  }

  return (
    <main className="page">
      <header className="page-header">
        <h1>{t("title")}</h1>
        <p>{t("lead")}</p>
      </header>
      {/* A plain form the browser itself posts to the Rust API, which answers 303 to the next
          page; it works without JavaScript. `noValidate` leaves the check of the address to
          the API, so the message is the same Spanish one in every browser. */}
      <form
        className="form"
        method="post"
        action={SEND_LOGIN_CODE_PATH}
        noValidate
      >
        <label htmlFor="login-email">{t("emailLabel")}</label>
        <input
          id="login-email"
          name="email"
          type="email"
          autoComplete="email"
          aria-invalid={error ? true : undefined}
          aria-describedby={error ? "login-error" : undefined}
        />
        {error && (
          <p id="login-error" className="form-error" role="alert">
            {error}
          </p>
        )}
        {destination && (
          <input type="hidden" name="destination" value={destination} />
        )}
        <button type="submit">{t("submit")}</button>
      </form>
      <p className="form-notice">
        {t.rich("notice", {
          privacy: (chunks: ReactNode) => (
            <Link href="/privacidad">{chunks}</Link>
          ),
        })}
      </p>
    </main>
  );
}
