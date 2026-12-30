// All prices are whole cents. Only what is shown has a point in it.
export const euro = (cents) => `${cents < 0 ? '−' : ''}€${(Math.abs(cents) / 100).toFixed(2)}`;
