import type { Metadata } from "next";
import Link from "next/link";
import { redirect } from "next/navigation";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { UnknownRefusal } from "@/components/unknown-refusal";
import {
  BECOME_MEMBER_PATH,
  CANCEL_PENDING_LOGIN_PATH,
  type UsernamePageError,
  currentMember,
  loginAttempt,
} from "@/lib/api/members";
import { EXPIRED_LOGIN_PAGE } from "@/lib/expired-login";
import { type OutcomeCopy, readOutcome } from "@/lib/outcome-code";
import { refusedUsernameIn } from "@/lib/outcome-parameters";

type SearchParams = Promise<Record<string, string | string[] | undefined>>;

export async function generateMetadata(): Promise<Metadata> {
  const t = await getTranslations("UsernamePage");
  return {
    title: t("title"),
    // A step of logging in, which shows only to the browser that proved the address.
    robots: { index: false, follow: false },
  };
}

// What refused the form, and what each is about: the name, under which it shows, or the boxes.
const ERRORS = {
  corto: { copy: "errors.tooShort", about: "username" },
  largo: { copy: "errors.tooLong", about: "username" },
  espacios: { copy: "errors.spaces", about: "username" },
  caracteres: { copy: "errors.characters", about: "username" },
  inicio: { copy: "errors.start", about: "username" },
  final: { copy: "errors.end", about: "username" },
  ocupado: { copy: "errors.notAvailable", about: "username" },
  casillas: { copy: "errors.boxes", about: "boxes" },
} as const satisfies OutcomeCopy<
  UsernamePageError,
  { copy: string; about: "username" | "boxes" }
>;

export default async function UsernamePage({
  searchParams,
}: {
  searchParams: SearchParams;
}) {
  if (await currentMember()) redirect("/");
  // Whether the person proved an address, and how long ago, comes from the API through the
  // browser's login cookie, never from the URL.
  const [attempt, query, t] = await Promise.all([
    loginAttempt(),
    searchParams,
    getTranslations("UsernamePage"),
  ]);
  if (!attempt) redirect("/entrar");
  if (attempt.pendingLogin === "expired") redirect(EXPIRED_LOGIN_PAGE);
  if (attempt.pendingLogin !== "live") redirect("/entrar/codigo");

  const { copy: refusal, unknown } = readOutcome(ERRORS, query.error);
  const message = refusal ? t(refusal.copy) : undefined;
  const usernameError = refusal?.about === "username" ? message : undefined;
  const boxesError = refusal?.about === "boxes" ? message : undefined;

  return (
    <main className="page">
      {unknown && <UnknownRefusal />}
      <header className="page-header">
        <h1>{t("title")}</h1>
        <p>{t("lead")}</p>
      </header>
      {/* A plain form the browser itself posts to the Rust API, which creates the Member, sets
          the session cookie and answers 303; it works without JavaScript. The name has no
          constraint here, so its message is the API's Spanish one in every browser; the boxes
          are `required`, so the button only works with both ticked, and the API refuses the
          form without them all the same. */}
      <form className="form" method="post" action={BECOME_MEMBER_PATH}>
        <label htmlFor="username">{t("usernameLabel")}</label>
        <input
          id="username"
          name="username"
          type="text"
          autoComplete="off"
          autoCapitalize="none"
          spellCheck={false}
          // So the person corrects the name the API refused instead of typing it again.
          defaultValue={refusedUsernameIn(query)}
          aria-invalid={usernameError ? true : undefined}
          aria-describedby={
            usernameError ? "username-hint username-error" : "username-hint"
          }
        />
        <p id="username-hint" className="form-hint">
          {t.rich("hint", {
            strong: (chunks: ReactNode) => <strong>{chunks}</strong>,
          })}
        </p>
        {usernameError && (
          <p id="username-error" className="form-error" role="alert">
            {usernameError}
          </p>
        )}
        <label className="form-check">
          <input type="checkbox" name="is_15_or_older" required />
          <span>{t("isOldEnough")}</span>
        </label>
        <label className="form-check">
          <input type="checkbox" name="accepts_privacy_notice" required />
          <span>
            {t.rich("acceptsNotice", {
              // In a new tab, so reading the notice does not lose what was typed.
              privacy: (chunks: ReactNode) => (
                <Link href="/privacidad" target="_blank">
                  {chunks}
                </Link>
              ),
            })}
          </span>
        </label>
        {boxesError && (
          <p className="form-error" role="alert">
            {boxesError}
          </p>
        )}
        <button type="submit">{t("submit")}</button>
      </form>
      <div className="form-links">
        {/* A POST the browser itself makes, since it deletes the Pending login and clears the
            login cookie. */}
        <form method="post" action={CANCEL_PENDING_LOGIN_PATH}>
          <button type="submit" className="link-button">
            {t("cancel")}
          </button>
        </form>
      </div>
      <p className="form-notice form-notice-near">{t("cancelHint")}</p>
    </main>
  );
}
