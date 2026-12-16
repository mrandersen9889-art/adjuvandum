/**
 * Kids' corner (Phase 10): whether the window is showing the children's screen. The
 * backend holds the same fact (and refuses every other command while it is on), so a
 * reload comes back to the kids' screen through Status.kids; this store just switches
 * the window at once.
 */
export const kidsMode = $state({ on: false });
