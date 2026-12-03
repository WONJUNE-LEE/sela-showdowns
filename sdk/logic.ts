import { LOCK_GRACE, SETTLE_GRACE } from './constants.js';
import type { Showdown, Status } from './types.js';

/** Mirrors `Showdown::effective_status`: a showdown the keeper missed counts as void. */
export function effectiveStatus(showdown: Showdown, nowSec: number): Status {
  if (showdown.status === 'Open' && nowSec > showdown.lockTs + LOCK_GRACE) return 'Void';
  if (showdown.status === 'Live' && nowSec > showdown.endTs + SETTLE_GRACE) return 'Void';
  return showdown.status;
}

export const isFinal = (status: Status): boolean => status !== 'Open' && status !== 'Live';
