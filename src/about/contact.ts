/** Where players without a GitHub or PCKF account write to. */
export const FEEDBACK_MAIL = "bloogbase@transporthummel.de";

/** A new email to {@link FEEDBACK_MAIL}, its subject filled in. */
export function mailUrl(subject: string) {
  return `mailto:${FEEDBACK_MAIL}?subject=${encodeURIComponent(subject)}`;
}
