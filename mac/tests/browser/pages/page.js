// What all three pages share: what was done, kept in the browser, one line for each thing.
export const get = (key, otherwise) => JSON.parse(localStorage.getItem(key) ?? JSON.stringify(otherwise));
export const set = (key, value) => localStorage.setItem(key, JSON.stringify(value));
export const note = (line) => set("done", [...get("done", []), line]);
