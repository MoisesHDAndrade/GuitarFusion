export const DEFAULT_RACK_ORDER = [
  "gate", "compressor", "overdrive", "distortion", "fuzz", "eq", "chorus", "delay", "reverb",
];

export function normalizeRackOrder(order) {
  if (!Array.isArray(order) || order.length !== DEFAULT_RACK_ORDER.length ||
      new Set(order).size !== DEFAULT_RACK_ORDER.length ||
      order.some((effect) => !DEFAULT_RACK_ORDER.includes(effect))) {
    return [...DEFAULT_RACK_ORDER];
  }
  return [...order];
}

export function moveRackEffect(order, effect, position) {
  const next = normalizeRackOrder(order);
  const current = next.indexOf(effect);
  if (current < 0) return next;
  next.splice(current, 1);
  next.splice(Math.max(0, Math.min(position, next.length)), 0, effect);
  return next;
}