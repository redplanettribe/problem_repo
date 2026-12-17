import type { ReactNode } from "react";

/**
 * A link to an address a Member supplied, such as a Solution's Repository or Where to use it:
 * one component, so none is ever written without the `rel` that tells search engines the site
 * does not vouch for it, and keeps the page linked to from reaching this one.
 */
export function OutsideLink({
  href,
  className,
  children,
}: {
  href: string;
  className?: string;
  children: ReactNode;
}) {
  return (
    <a className={className} href={href} rel="nofollow ugc noopener">
      {children}
    </a>
  );
}
