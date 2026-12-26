// What the player's next state means for the source being played. A source can die before the call that opens it has
// returned (a refused connection takes milliseconds), so a failure is remembered whenever it is reported.

export interface Watched {
  active: boolean;
  state?: { status: string; buffering: boolean } | null;
}

export type Move =
  /** Another source is being opened; nothing to do until it has. */
  | "wait"
  /** The source may be stalling: start the clock. */
  | "waiting"
  | "healthy"
  | "takeOver"
  /** The person closed the player. */
  | "close";

export function watch(failed: boolean, switching: boolean, view: Watched): { failed: boolean; move: Move } {
  const state = view.active ? view.state : null;
  const dead = failed || state?.status === "error";
  if (switching) return { failed: dead, move: "wait" };
  if (state) {
    const waiting = state.status === "loading" || (state.status === "playing" && state.buffering);
    return { failed: dead, move: waiting ? "waiting" : "healthy" };
  }
  // The shell ends a failed player itself; only then is it free for the next source.
  return { failed: dead, move: dead ? "takeOver" : "close" };
}
