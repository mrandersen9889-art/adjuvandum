// Money in the household's currency (author, 2026-11-30 and 2026-12-01). The household chooses its
// currency once (Settings › Currency); an entry can be in another one when needed. Amounts are written
// the same way the reports write them: "$12.50" in the household's currency, "CAD 12.50" in any other.
import { api, type Currency } from '../api';

const USD: Currency = { code: 'USD', name: 'US dollar', symbol: '$', digits: 2, usedIn: 'United States' };

export const money = $state<{ household: string; list: Currency[] }>({ household: 'USD', list: [USD] });
let asked = false;

export function loadMoney(force = false): void {
  if (asked && !force) return;
  asked = true;
  api
    .currencies()
    .then((c) => {
      money.household = c.household;
      money.list = c.list;
    })
    .catch(() => {
      asked = false;
    });
}

export function currencyOf(code?: string | null): Currency {
  const c = (code || money.household).toUpperCase();
  return money.list.find((x) => x.code === c) ?? { ...USD, code: c, name: c, symbol: '' };
}

/** "US dollars", for labels: "Cost (US dollars)". */
export function currencyWords(code?: string | null): string {
  const n = currencyOf(code).name;
  if (n === 'Euro') return 'euros';
  if (n.endsWith(' krone')) return n.replace(/krone$/, 'kroner');
  if (n.endsWith(' colón')) return n.replace(/colón$/, 'colones');
  return `${n}s`;
}

function amount(cents: number): string {
  const whole = Math.floor(Math.abs(cents) / 100).toLocaleString('en-US');
  return `${cents < 0 ? '-' : ''}${whole}.${String(Math.abs(cents) % 100).padStart(2, '0')}`;
}

/** Cents, written in the household's currency with its symbol, or with the code for any other. */
export function fmtMoney(cents: number, code?: string | null): string {
  const c = (code || money.household).toUpperCase();
  if (c === money.household) {
    const a = amount(Math.round(cents));
    const sym = currencyOf(c).symbol;
    return a.startsWith('-') ? `-${sym}${a.slice(1)}` : `${sym}${a}`;
  }
  return `${c} ${amount(Math.round(cents))}`;
}

/** Whole units (a goal's money, a gift) written the same way. */
export const fmtUnits = (units: number, code?: string | null) => fmtMoney(Math.round(units * 100), code);

/** Cents from a typed amount ("12.5" → 1250); null when blank or not a number. */
export function toCents(v: string | number | null | undefined): number | null {
  if (v === null || v === undefined || String(v).trim() === '') return null;
  const n = Number(v);
  return Number.isFinite(n) && n >= 0 ? Math.round(n * 100) : null;
}

/** The currency to send with an entry: null when it is the household's. */
export const otherCurrency = (code: string | null | undefined) => (!code || code.toUpperCase() === money.household ? null : code.toUpperCase());
