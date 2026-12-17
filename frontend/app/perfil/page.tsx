import type { Metadata } from "next";
import Link from "next/link";
import { redirect } from "next/navigation";
import { getFormatter, getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { Avatar } from "@/components/avatar";
import {
  type AvatarSettingRefusal,
  type CurrentMember,
  REMOVE_AVATAR_PATH,
  SET_AVATAR_PATH,
} from "@/lib/api/members";
import { countOwnProblems, publicPagePath } from "@/lib/api/problems";
import { publicPageSolutionsPath } from "@/lib/api/solutions";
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

// The codes the API sends a refused file back with, each shown in the Avatar's row above the file
// control. Any other code shows nothing: a block and the caps come from the Member's own read.
const REFUSALS = {
  pesada: "avatar.refused.tooHeavy",
  ilegible: "avatar.refused.unreadable",
  ocupado: "avatar.refused.busy",
} as const;

function isKnownRefusal(value: unknown): value is keyof typeof REFUSALS {
  return typeof value === "string" && Object.hasOwn(REFUSALS, value);
}

// The sentence that replaces the file control while the read says setting an Avatar would be
// refused, so the Member is not left to choose a file only to have it refused. The daily cap
// says "mañana", as the Images' does, and does not read the wait.
const CLOSED = {
  blocked: "avatar.closed.blocked",
  siteWide: "avatar.closed.siteWide",
  perDay: "avatar.closed.perDay",
} as const satisfies Record<AvatarSettingRefusal, string>;

export default async function ProfilePage({
  searchParams,
}: PageProps<"/perfil">) {
  const member = await currentMemberWithCurrentConsent();
  if (!member) redirect("/entrar");
  const [t, format, problemsPosted, query] = await Promise.all([
    getTranslations("ProfilePage"),
    getFormatter(),
    countOwnProblems(member.usernameFolded),
    searchParams,
  ]);
  const publicPage = publicPagePath(member.usernameFolded);
  // The API sends the browser here with `aviso=foto-guardada` once it set the Avatar.
  const saved = query.aviso === "foto-guardada";

  return (
    <main className="page">
      {saved && (
        <p className="form-status" role="status">
          {t("avatar.saved")}
        </p>
      )}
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
        <AvatarRow
          member={member}
          fileRefusal={isKnownRefusal(query.error) ? query.error : undefined}
        />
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
        {problemsPosted + member.solutionCount > 0 ? (
          <>
            <p>
              {t.rich("posted.counts", {
                problems: problemsPosted,
                solutions: member.solutionCount,
                toProblems: (chunks: ReactNode) => (
                  <Link href={publicPage}>{chunks}</Link>
                ),
                toSolutions: (chunks: ReactNode) => (
                  <Link href={publicPageSolutionsPath(member.usernameFolded)}>
                    {chunks}
                  </Link>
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

// The row "Foto de perfil": the circle, when there is an Avatar, beside the forms that set and
// remove it. No page of its own and no guidance about recognisable people: a Member's own face is
// the obvious Avatar (spec #281). Both forms are plain HTML the browser itself posts to the Rust
// API, which answers 303 back here, so they work with no JavaScript.
async function AvatarRow({
  member,
  fileRefusal,
}: {
  member: CurrentMember;
  fileRefusal: keyof typeof REFUSALS | undefined;
}) {
  const t = await getTranslations("ProfilePage");
  const { avatarKey } = member;
  const closedBy = member.avatarSetting.refusal;
  const fileError = fileRefusal ? t(REFUSALS[fileRefusal]) : undefined;

  return (
    <div>
      <dt id="avatar-label">{t("avatar.label")}</dt>
      <dd className="profile-avatar">
        {avatarKey && (
          <Avatar avatarKey={avatarKey} username={member.username} />
        )}
        <div className="profile-avatar-forms">
          {closedBy ? (
            // A Blocked Member may not set one but may still remove theirs (spec #281).
            <p className="profile-hint">{t(CLOSED[closedBy])}</p>
          ) : (
            <>
              <p id="avatar-hint" className="profile-hint">
                {t("avatar.hint")}
              </p>
              {fileError && (
                <p id="avatar-error" className="form-error" role="alert">
                  {fileError}
                </p>
              )}
              <form
                className="form avatar-form"
                method="post"
                action={SET_AVATAR_PATH}
                encType="multipart/form-data"
              >
                {/* Named by the row's term, as the button beside it says what pressing does. */}
                <input
                  id="avatar-file"
                  className="file-field"
                  name="file"
                  type="file"
                  accept="image/jpeg,image/png,image/webp"
                  required
                  aria-labelledby="avatar-label"
                  aria-invalid={fileError ? true : undefined}
                  aria-describedby={
                    fileError ? "avatar-hint avatar-error" : "avatar-hint"
                  }
                />
                <button type="submit">
                  {avatarKey ? t("avatar.change") : t("avatar.upload")}
                </button>
              </form>
            </>
          )}
          {/* No confirmation: another upload brings a picture back (spec #281). */}
          {avatarKey && (
            <form method="post" action={REMOVE_AVATAR_PATH}>
              <button type="submit" className="link-button">
                {t("avatar.remove")}
              </button>
            </form>
          )}
        </div>
      </dd>
    </div>
  );
}
