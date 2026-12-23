// The draft of a form: what a Member typed in it, kept in the tab's sessionStorage and nowhere else
// (ADR 0019). The pages name a draft and the Client Components of components/form-draft/ read and
// write it. Without storage, or with it full, there is no draft and nothing is said.

const PREFIX = "draft:";

// The key of the draft whose form was last sent to be stored from this tab, so that the page saying it
// was clears that one and no other. Outside PREFIX, since it is no draft.
const SENT_KEY = "draft-sent";

/** The forms that keep a draft. Each name ends in a slash, so that none begins another. */
export const DRAFT_FORMS = {
  newProblem: "problem/new/",
  problemEdit: (number: number) => `problem/${number}/edit/`,
  /** What the names of `newSolution` begin with, whatever the Repository. */
  newSolutionOfAnyRepository: (problem: number | null) =>
    `solution/new/${problem ?? "any"}/`,
  /** For one Problem or, with null, for the one the form itself asks for. */
  newSolution: (problem: number | null, repositoryUrl: string) =>
    `solution/new/${problem ?? "any"}/${encodeURIComponent(repositoryUrl)}/`,
  solutionEdit: (number: number) => `solution/${number}/edit/`,
} as const;

/**
 * The key of the draft of `form` for one Member. A Username is never given to somebody else
 * (ADR 0017), so another Member on the same tab never reads it.
 */
function draftKey(form: string, member: DraftOwner): string {
  return `${PREFIX}${form}${member.usernameFolded}`;
}

type DraftOwner = { usernameFolded: string };

/** What a page tells its form of the draft: its key, and whether the form opens with it. */
export type FormDraftSettings = { draftKey: string; restore: boolean };

/** The draft of a form that posts, which opens with it every time. */
export function postingDraft(
  form: string,
  member: DraftOwner,
): FormDraftSettings {
  return { draftKey: draftKey(form, member), restore: true };
}

/**
 * The draft of a form that edits, which opens with it only when the page's address carries the
 * `error` of a refusal, so that an old draft never hides the text as stored.
 */
export function editingDraft(
  form: string,
  member: DraftOwner,
  error: string | string[] | undefined,
): FormDraftSettings {
  return { draftKey: draftKey(form, member), restore: error !== undefined };
}

/** Spread on a hidden field that holds what the Member typed, which the draft fills in too. */
export const TYPED_BY_THE_MEMBER = { "data-typed": "" };

export type Draft = {
  /** The name and the value of each field, as the form would send them. */
  fields: [name: string, value: string][];
  /** The query string of the page a search last sent the form from, null when typed in since. */
  searchedFrom: string | null;
};

// Reading `sessionStorage` throws where the browser denies it, and writing where it is full.
function withStorage<Result>(
  work: (storage: Storage) => Result,
  otherwise: Result,
): Result {
  try {
    return work(window.sessionStorage);
  } catch {
    return otherwise;
  }
}

export function readDraft(key: string): Draft | null {
  return withStorage((storage) => {
    const stored = storage.getItem(key);
    return stored === null ? null : (JSON.parse(stored) as Draft);
  }, null);
}

export function hasDraft(key: string): boolean {
  return withStorage((storage) => storage.getItem(key) !== null, false);
}

/** Keeps `draft`, or nothing when it does not fit: an older text must not pass for this one. */
export function saveDraft(key: string, draft: Draft): void {
  const kept = withStorage((storage) => {
    storage.setItem(key, JSON.stringify(draft));
    return true;
  }, false);
  if (!kept) clearDraft(key);
}

export function clearDraft(key: string): void {
  withStorage((storage) => storage.removeItem(key), undefined);
}

export function clearEveryDraft(): void {
  withStorage((storage) => {
    Object.keys(storage)
      .filter((key) => key.startsWith(PREFIX))
      .forEach((key) => storage.removeItem(key));
    storage.removeItem(SENT_KEY);
  }, undefined);
}

/** Notes that the form of the draft `key` was sent to be stored, and its answer is awaited. */
export function markSent(key: string): void {
  withStorage((storage) => storage.setItem(SENT_KEY, key), undefined);
}

/**
 * On the page that answers that a post or an edit was stored: clears the draft last sent from this
 * tab, when its form's name begins with `form`. Reached again with Back, the page answers nothing
 * sent since.
 */
export function clearStoredDraft(form: string): void {
  const [navigation] = performance.getEntriesByType("navigation");
  const { type } = navigation as PerformanceNavigationTiming;
  if (type === "back_forward") return;
  withStorage((storage) => {
    const sent = storage.getItem(SENT_KEY);
    if (sent === null || !sent.startsWith(`${PREFIX}${form}`)) return;
    storage.removeItem(sent);
    storage.removeItem(SENT_KEY);
  }, undefined);
}
