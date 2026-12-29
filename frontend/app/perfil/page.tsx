import type { Metadata } from "next";
import Link from "next/link";
import { redirect } from "next/navigation";
import { getFormatter, getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { Avatar } from "@/components/avatar";
import { UnknownRefusal } from "@/components/unknown-refusal";
import {
  type AvatarSettingRefusal,
  type CurrentMember,
  type ProfilePageError,
  type ProfilePageNotice,
  REMOVE_AVATAR_PATH,
  SET_AVATAR_PATH,
} from "@/lib/api/members";
import { ownCommentsPath } from "@/lib/api/comments";
import { countOwnProblems, publicPagePath } from "@/lib/api/problems";
import { publicPageSolutionsPath } from "@/lib/api/solutions";
import { currentMemberWithCurrentConsent } from "@/lib/consent";
import { OPERATOR_EMAIL } from "@/lib/operator";
import {
  type OutcomeCopy,
  readOutcome,
  SHOWN_FROM_STATE,
} from "@/lib/outcome-code";

export async function generateMetadata(): Promise<Metadata> {
  const t = await getTranslations("ProfilePage");
  return {
    title: t("title"),
    // Private to the Member it shows.
    robots: { index: false, follow: false },
  };
}

// Shown in the Avatar's row above the file control. The block and the caps come from the Member's
// own read.
const ERRORS = {
  pesada: "avatar.refused.tooHeavy",
  ilegible: "avatar.refused.unreadable",
  ocupado: "avatar.refused.busy",
  bloqueado: SHOWN_FROM_STATE,
  "limite-sitio": SHOWN_FROM_STATE,
  "limite-diario": SHOWN_FROM_STATE,
} as const satisfies OutcomeCopy<ProfilePageError>;

const NOTICES = {
  "foto-guardada": "avatar.saved",
} as const satisfies OutcomeCopy<ProfilePageNotice>;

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
  const refusal = readOutcome(ERRORS, query.error);
  const notice = readOutcome(NOTICES, query.aviso);

  return (
    <main className="page">
      {refusal.unknown && <UnknownRefusal />}
      {notice.copy && (
        <p className="form-status" role="status">
          {t(notice.copy)}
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
          fileError={refusal.copy ? t(refusal.copy) : undefined}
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
        <h2>{t("comments.title")}</h2>
        <p>
          {t.rich("comments.count", {
            comments: member.commentCount,
            toComments: (chunks: ReactNode) => (
              <Link href={ownCommentsPath()}>{chunks}</Link>
            ),
          })}
        </p>
        <p className="form-hint">{t("comments.hint")}</p>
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
  fileError,
}: {
  member: CurrentMember;
  fileError: string | undefined;
}) {
  const t = await getTranslations("ProfilePage");
  const { avatarKey } = member;
  const closedBy = member.avatarSetting.refusal;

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
