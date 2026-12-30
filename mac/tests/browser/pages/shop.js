import { get, note, set } from "./page.js";

export const goods = [
  { id: "mug-red", name: "Red mug", price: 9 },
  { id: "mug-blue", name: "Blue mug", price: 9 },
  { id: "teapot-steel", name: "Steel teapot", price: 34 },
  { id: "teapot-clay", name: "Clay teapot", price: 27 },
  { id: "spoon", name: "Tea spoon", price: 4 },
  { id: "kettle", name: "Golden kettle", price: 79, isSoldOut: true },
];
export const basket = () => get("basket", {});
export const add = (id) => {
  set("basket", { ...basket(), [id]: (basket()[id] ?? 0) + 1 });
  note(`Put into the basket: ${goods.find((thing) => thing.id === id).name}`);
};
export const lines = () => goods.filter((thing) => basket()[thing.id]).map((thing) => `${basket()[thing.id]} x ${thing.name}`);
export const delivery = { standard: { name: "Standard delivery", price: 4 }, express: { name: "Express delivery", price: 12 } };
export const total = () => goods.reduce((sum, thing) => sum + thing.price * (basket()[thing.id] ?? 0), 0) + (delivery[get("way", "")]?.price ?? 0);
