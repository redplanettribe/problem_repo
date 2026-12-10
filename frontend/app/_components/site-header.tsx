import { getTranslations } from "next-intl/server";
import { currentMember } from "@/lib/api/members";

// Logged in, the header shows who the Member is and lets them log out. Logged out it renders
// nothing yet: "Entrar" arrives with the login pages.
export async function SiteHeader() {
  const member = await currentMember();
  if (!member) return null;
  const t = await getTranslations("Header");
  return (
    <header className="site-header">
      <span>{member.username}</span>
      {/* A plain form the browser itself posts to the Rust API, which clears the cookie and
          answers 303 to the home page; it works without JavaScript (ADR 0011). */}
      <form method="post" action="/api/v1/session/logout">
        <button type="submit">{t("logOut")}</button>
      </form>
    </header>
  );
}
