import { LOCK_GRACE, SETTLE_GRACE } from './constants.js';
import type { Entry, Showdown, Status } from './types.js';

/** Mirrors `Showdown::effective_status`: a showdown the keeper missed counts as void. */
export function effectiveStatus(showdown: Showdown, nowSec: number): Status {
  if (showdown.status === 'Open' && nowSec > showdown.lockTs + LOCK_GRACE) return 'Void';
  if (showdown.status === 'Live' && nowSec > showdown.endTs + SETTLE_GRACE) return 'Void';
  return showdown.status;
}

/** Mirrors `winner_payout`: stake back plus a pro-rata share of the losing side, rounded down. */
export function winnerPayout(stake: bigint, winningTotal: bigint, losingTotal: bigint): bigint {
  return stake + (stake * losingTotal) / winningTotal;
}

/** What `payout` will send to an entry's owner, or null while the showdown is not final. */
export function entryPayout(showdown: Showdown, entry: Entry, nowSec: number): bigint | null {
  switch (effectiveStatus(showdown, nowSec)) {
    case 'Open':
    case 'Live':
      return null;
    case 'Void':
      return entry.amount;
    case 'SettledA':
      return entry.side === 'A' ? winnerPayout(entry.amount, showdown.totalA, showdown.totalB) : 0n;
    case 'SettledB':
      return entry.side === 'B' ? winnerPayout(entry.amount, showdown.totalB, showdown.totalA) : 0n;
  }
}

export const isFinal = (status: Status): boolean => status !== 'Open' && status !== 'Live';
