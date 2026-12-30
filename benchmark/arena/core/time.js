// Dates are strings, "2027-03-01", and are reckoned in UTC, so that no time zone and no summer time can move them.
const DAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

const utc = (day) => new Date(`${day}T00:00:00Z`);

export const isDay = (text) => /^\d{4}-\d{2}-\d{2}$/.test(text) && !Number.isNaN(utc(text).getTime()) && utc(text).toISOString().startsWith(text);
export const addDays = (day, n) => new Date(utc(day).getTime() + n * 86400000).toISOString().slice(0, 10);
export const daysBetween = (from, to) => Math.round((utc(to) - utc(from)) / 86400000);
export const weekday = (day) => utc(day).getUTCDay();
export const longDay = (day) => `${DAYS[weekday(day)]} ${utc(day).getUTCDate()} ${MONTHS[utc(day).getUTCMonth()]} ${day.slice(0, 4)}`;
export const clock = (minutes) => `${String(Math.floor(minutes / 60) % 24).padStart(2, '0')}:${String(minutes % 60).padStart(2, '0')}`;
// minutes from the start of `from` to the given time of `day`
export const minutesFrom = (from, day, minutes) => daysBetween(from, day) * 1440 + minutes;
