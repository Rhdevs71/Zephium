/**
 * The task a focus round is for, kept per profile in the chrome webview's
 * own storage so it outlives a relaunch and the card closing. It is an
 * association the person picked, not a record: the task itself lives in
 * Tasks, and only its id and title are kept here so the card and the focus
 * cover can name it without opening the Tasks listing.
 *
 * `round` names the session the task was seen running in. When that session
 * is gone, the round has ended and the card offers to mark the task done
 * or keep it for the next round; until then the pick simply stands.
 */
export type FocusTask = {
  id: string;
  title: string;
  /** The focus session this task was last seen running in, if any. */
  round: string | null;
  /** The round ended and the done-or-keep choice is still owed. */
  finished: boolean;
};

const ROOT = "basunanda.focus-task.";
const MAX_TITLE = 512;

let current = $state.raw<{ profile: string; task: FocusTask | null } | null>(null);

function storage(): Storage | null {
  try {
    return globalThis.localStorage ?? null;
  } catch {
    return null;
  }
}

function read(profile: string): FocusTask | null {
  const store = storage();
  if (!store) return null;
  try {
    const raw = store.getItem(ROOT + profile);
    if (raw === null) return null;
    const kept: unknown = JSON.parse(raw);
    if (
      typeof kept === "object" &&
      kept !== null &&
      "id" in kept &&
      "title" in kept &&
      typeof kept.id === "string" &&
      kept.id.length > 0 &&
      kept.id.length <= 128 &&
      typeof kept.title === "string" &&
      kept.title.length > 0 &&
      kept.title.length <= MAX_TITLE
    ) {
      const round =
        "round" in kept && typeof kept.round === "string" && kept.round.length <= 64
          ? kept.round
          : null;
      return {
        id: kept.id,
        title: kept.title,
        round,
        finished: "finished" in kept && kept.finished === true && round !== null,
      };
    }
    store.removeItem(ROOT + profile);
  } catch {
    // Unreadable storage: no task is picked.
  }
  return null;
}

/** The task picked for `profile`, or null when none is. */
export function focusTask(profile: string): FocusTask | null {
  if (current?.profile !== profile) current = { profile, task: read(profile) };
  return current.task;
}

function write(profile: string, task: FocusTask | null) {
  current = { profile, task };
  const store = storage();
  if (!store) return;
  try {
    if (task === null) store.removeItem(ROOT + profile);
    else store.setItem(ROOT + profile, JSON.stringify(task));
  } catch {
    // Full or blocked storage: the pick stands for this document only.
  }
}

/** Picks `task` for the next round, or clears the pick with null. */
export function pickFocusTask(profile: string, task: { id: string; title: string } | null) {
  write(
    profile,
    task === null
      ? null
      : { id: task.id, title: task.title.slice(0, MAX_TITLE), round: null, finished: false },
  );
}

/**
 * Follows the running session: a picked task seen in a round remembers it,
 * and that round no longer running means it ended, so the done-or-keep
 * choice is owed. `round` is the running session's identity, or null.
 */
export function followFocusRound(profile: string, round: string | null) {
  const task = focusTask(profile);
  if (!task || task.finished) return;
  if (round !== null && task.round !== round) write(profile, { ...task, round });
  else if (round === null && task.round !== null) write(profile, { ...task, finished: true });
}

/** Keeps the task for the next round after a finished one. */
export function keepFocusTask(profile: string) {
  const task = focusTask(profile);
  if (task) write(profile, { ...task, round: null, finished: false });
}

/** Lets the pick go, once the task is done or no longer wanted. */
export function clearFocusTask(profile: string) {
  write(profile, null);
}
