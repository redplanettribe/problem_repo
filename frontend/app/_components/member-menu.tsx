/* eslint-disable @next/next/no-img-element -- Next.js's image optimiser is off (ADR 0001): the
   API serves each Avatar already as a 256 px square, so a plain <img> points at its route. */
import Link from "next/link";
import { getTranslations } from "next-intl/server";
import {
  type CurrentMember,
  LOG_OUT_PATH,
  avatarPath,
} from "@/lib/api/members";
import { publicPagePath } from "@/lib/api/problems";
import { SOLUTION_POSTING_PATH } from "@/lib/api/solutions";
import { AVATAR_SIDE_PX } from "@/components/avatar";
import { ClearDraftsOnSubmit } from "@/components/form-draft/clear-drafts";

/**
 * The Member menu at the right end of the site header (spec #383): the logged-in Member's own
 * Avatar, or a circle with the first letter of their Username, which opens what the header's row
 * used to hold about them. The same for every Member, Blocked or not, on any consent.
 *
 * A <details> rather than a Client Component or `popover`: it opens with Enter or Space and with
 * JavaScript off. The header's one script clears the drafts of the tab on "Salir" (ADR 0019). It does not close on a press
 * outside it, which the spec accepts: every entry leaves the page, and each load renders it shut.
 */
export async function MemberMenu({ member }: { member: CurrentMember }) {
  const [t, tPosting] = await Promise.all([
    getTranslations("Header"),
    getTranslations("PostingLinks"),
  ]);
  return (
    <details className="member-menu site-header-end">
      {/* The control's accessible name is the Username, said once: the picture has an empty alt
          and the letter is hidden from screen readers. */}
      <summary className="member-menu-control">
        <span className="visually-hidden">{member.username}</span>
        {member.avatarKey ? (
          <img
            className="member-menu-avatar"
            src={avatarPath(member.avatarKey)}
            alt=""
            width={AVATAR_SIDE_PX}
            height={AVATAR_SIDE_PX}
          />
        ) : (
          <span className="member-menu-letter" aria-hidden="true">
            {firstLetter(member.username)}
          </span>
        )}
      </summary>
      <div className="member-menu-entries">
        <p className="member-menu-username">{member.username}</p>
        <Link href="/publicar">{tPosting("problem")}</Link>
        <Link href={SOLUTION_POSTING_PATH}>{tPosting("solution")}</Link>
        <Link href="/perfil">{t("profile")}</Link>
        <Link href={publicPagePath(member.usernameFolded)}>
          {t("publicPage")}
        </Link>
        <hr />
        {/* A plain form the browser itself posts to the Rust API, which clears the cookie and
            answers 303 to the home page; it works without JavaScript (ADR 0011). */}
        <form method="post" action={LOG_OUT_PATH}>
          <ClearDraftsOnSubmit />
          <button type="submit">{t("logOut")}</button>
        </form>
      </div>
    </details>
  );
}

// The first character of the Username as typed, in capitals with its accent kept: "Á" for
// "Álvaro". A Username starts with a letter (ADR 0013); normalising to NFC first keeps an accent
// typed as a separate combining mark with the letter it sits on.
function firstLetter(username: string): string {
  const [first = ""] = username.normalize("NFC");
  return first.toLocaleUpperCase("es");
}
