// Everything is kept here and nowhere else. Each change reads what is stored and writes it back, so two tabs do not undo each other.
const KEY = 'arena';
export const FIRST_DAY = '2027-03-01';
export const FIRST_HOUR = 9;

const fresh = (day, hour, parts) => ({ day, hour, log: [], parts });

export function read() {
  const kept = localStorage.getItem(KEY);
  return kept ? JSON.parse(kept) : fresh(FIRST_DAY, FIRST_HOUR, {});
}

const write = (all) => localStorage.setItem(KEY, JSON.stringify(all));

// `parts` holds what is not as at the start: a basket somebody has filled, a form that was begun.
export const reset = (day, hour, parts) => write(fresh(day, hour, parts));

export const today = () => read().day;
export const nowMinutes = () => read().hour * 60;
const stamp = (all) => `${all.day} ${String(all.hour).padStart(2, '0')}:00`;
export const madeUpNow = () => stamp(read());

// The part of one place. `seed(day)` is what the made-up account holds before anybody touched it.
export function part(name, seed) {
  const all = read();
  return all.parts[name] ?? seed(all.day);
}

// `change(data, say)` alters the part; `say(sentence, data)` puts a line on the receipt.
export function update(name, seed, change) {
  const all = read();
  const data = all.parts[name] ?? seed(all.day);
  const say = (what, detail) => all.log.push({ at: new Date().toISOString(), today: stamp(all), place: name, what, data: detail });
  const result = change(data, say);
  all.parts[name] = data;
  write(all);
  return result;
}
