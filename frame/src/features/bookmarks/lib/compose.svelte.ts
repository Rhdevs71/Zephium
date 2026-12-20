/** What the panel was asked to start: a link by address, a folder, or
 *  Bookmark All Tabs naming its folder. Consumed once, by the panel that
 *  is showing. */
type Kind = "link" | "folder" | "all";

let pending = $state<Kind | null>(null);

export const requested = () => pending;

export function request(kind: Kind) {
  pending = kind;
}

export function take(): Kind | null {
  const kind = pending;
  pending = null;
  return kind;
}
