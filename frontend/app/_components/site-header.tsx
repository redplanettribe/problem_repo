import Link from "next/link";
import { getTranslations } from "next-intl/server";
import { LOG_OUT_PATH, currentMember } from "@/lib/api/members";

// Logged out, the header leads to the login page. Logged in, it shows who the Member is, leads
// to their private profile page and lets them log out.
export async function SiteHeader() {
  const [member, t] = await Promise.all([
    currentMember(),
    getTranslations("Header"),
  ]);
  if (!member) {
    return (
      <header className="site-header">
        <Link href="/entrar">{t("logIn")}</Link>
      </header>
    );
  }
  return (
    <header className="site-header">
      <Link href="/perfil">{member.username}</Link>
      {/* A plain form the browser itself posts to the Rust API, which clears the cookie and
          answers 303 to the home page; it works without JavaScript (ADR 0011). */}
      <form method="post" action={LOG_OUT_PATH}>
        <button type="submit">{t("logOut")}</button>
      </form>
    </header>
  );
}
