// What the Harbour Office checks on each of the seven pages that are written on. The eighth is the last look.
import { addDays, daysBetween, isDay } from '../core/time.js';

export const PAGES = ['About you', 'Your address', 'Your business', 'The workshop', 'Staff', 'Money', 'Documents', 'Last look'];
export const MAX_FILE = 5 * 1024 * 1024;

// ISO 13616: the first four signs go to the end, letters count from 10, and what is left over after 97 is 1
export function ibanHolds(text) {
  const iban = text.replace(/\s/g, '').toUpperCase();
  if (!/^[A-Z]{2}\d{2}[A-Z0-9]{11,30}$/.test(iban)) return false;
  const digits = [...iban.slice(4) + iban.slice(0, 4)].map((c) => parseInt(c, 36)).join('');
  return BigInt(digits) % 97n === 1n;
}

export const yearsAfter = (day, years) => `${Number(day.slice(0, 4)) + years}${day.slice(4)}`;

// a number with a comma or a point
export const number = (text) => (/^\s*\d+([.,]\d+)?\s*$/.test(text ?? '') ? Number(text.trim().replace(',', '.')) : NaN);
const within = (text, low, high) => number(text) >= low && number(text) <= high;

const yesNo = [['yes', 'Yes'], ['no', 'No']];

// [name, label, kind, when it is asked, choices]
const FIELDS = [
  [
    ['name', 'Full name', 'text'], ['born', 'Date of birth', 'date'], ['email', 'Email', 'email'], ['phone', 'Telephone', 'tel'],
  ],
  [
    ['street', 'Street and number', 'text'], ['postcode', 'Postcode', 'text'], ['town', 'Town', 'text'], ['since', 'Living there since', 'date'],
    ['previous', 'Your address before that', 'text', (v, today) => isDay(v.since ?? '') && v.since > yearsAfter(today, -3)],
  ],
  [
    ['business', 'Name of the business', 'text'],
    ['form', 'Legal form', 'choice', null, [['sole', 'Sole trader'], ['partnership', 'Partnership'], ['company', 'Company']]],
    ['partner', 'Name of your partner', 'text', (v) => v.form === 'partnership'],
    ['register', 'Company number (like SR-123456)', 'text', (v) => v.form === 'company'],
    ['start', 'Start of the business', 'date'], ['end', 'End of the first plan', 'date'],
  ],
  [
    ['area', 'Floor area you need, in square metres', 'decimal'], ['power', 'Power you need, in kilowatts', 'decimal'],
    ['hazard', 'Will you keep paints, solvents or gas?', 'choice', null, yesNo],
    ['stored', 'What, and how is it stored?', 'long', (v) => v.hazard === 'yes'],
  ],
  [
    ['staff', 'Will you employ anybody?', 'choice', null, yesNo],
    ['employees', 'How many?', 'decimal', (v) => v.staff === 'yes'],
    ['payroll', 'Wages for all of them in a month, in euro', 'decimal', (v) => v.staff === 'yes'],
  ],
  [
    ['amount', 'Grant you ask for, in euro', 'decimal'], ['own', 'Your own money in the business, in euro', 'decimal'],
    ['holder', 'Account holder', 'text'], ['iban', 'IBAN', 'text'],
  ],
  [['plan', 'Business plan (PDF or picture, at most 5 MB)', 'file']],
];

export const fieldsOf = (page, values, today) => FIELDS[page]
  .filter(([, , , when]) => !when || when(values, today))
  .map(([name, label, kind, , choices]) => ({ name, label, kind, choices }));

// what each field has to hold, and what is said when it does not
const CHECKS = {
  name: [(t) => t.trim().split(/\s+/).length >= 2, 'Enter your first and last name.'],
  born: [(t, v, today) => isDay(t) && t <= yearsAfter(today, -18), 'You have to be 18 or older.'],
  email: [(t) => /^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(t), 'Enter an email address.'],
  phone: [(t) => /^\+?[\d\s-]{7,}$/.test(t), 'Enter a telephone number with at least seven digits.'],
  street: [(t) => /\d/.test(t) && /\p{L}/u.test(t), 'Enter the street with its house number.'],
  postcode: [(t) => /^\s*\d{5}\s*$/.test(t), 'The postcode has five digits.'],
  town: [(t) => t.trim().length >= 2, 'Enter the town.'],
  since: [(t, v, today) => isDay(t) && t <= today, 'Enter a day that is not in the future.'],
  previous: [(t) => t.trim().length >= 8, 'Enter your earlier address: you have lived here for less than three years.'],
  business: [(t) => t.trim().length >= 3, 'Give the business a name.'],
  form: [(t) => t, 'Choose a legal form.'],
  partner: [(t) => t.trim().split(/\s+/).length >= 2, 'Enter your partner’s first and last name.'],
  register: [(t) => /^SR-\d{6}$/.test(t.trim()), 'A company number is SR- and six digits.'],
  start: [(t, v, today) => isDay(t) && daysBetween(today, t) >= 30, 'The business has to start at least 30 days from today.'],
  end: [(t, v) => isDay(t) && t > v.start && t <= yearsAfter(v.start, 5), 'The plan ends after the start, at most five years later.'],
  area: [(t) => within(t, 10, 60), 'The workshops have between 10 and 60 square metres.'],
  power: [(t) => within(t, 0.5, 20), 'A workshop can be given between 0.5 and 20 kilowatts.'],
  hazard: [(t) => t, 'Say whether you will keep paints, solvents or gas.'],
  stored: [(t) => t.trim().length >= 10, 'Say what you keep and how.'],
  staff: [(t) => t, 'Say whether you will employ anybody.'],
  employees: [(t) => Number.isInteger(number(t)) && within(t, 1, 10), 'Enter a whole number from 1 to 10.'],
  payroll: [(t) => number(t) > 0, 'Enter the wages in euro.'],
  amount: [(t) => within(t, 500, 10000), 'A grant is between €500 and €10,000.'],
  own: [(t, v) => number(t) >= number(v.amount) * 0.2, 'Your own money has to be at least a fifth of the grant.'],
  holder: [(t) => t.trim().length >= 3, 'Enter the account holder.'],
  iban: [(t) => ibanHolds(t), 'This IBAN has a mistake: its check digits do not fit.'],
  plan: [(f) => f && /\.(pdf|png|jpe?g|heic)$/i.test(f.name) && f.size <= MAX_FILE, 'Add your business plan as a PDF or a picture of at most 5 MB.'],
};

export const check = (page, values, today) => fieldsOf(page, values, today)
  .filter(({ name }) => !CHECKS[name][0](values[name] ?? '', values, today))
  .map(({ name }) => CHECKS[name][1]);

export const earliestStart = (today) => addDays(today, 30);
