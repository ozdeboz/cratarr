// A cover's zones (#9, 0.19.6; the owner, by question, 2026-12-14: "Why do we need an order? The 5 zones are self
// explanatory"): its four corners and its middle, where a card puts a chip (lib/library/cardLayout) and a cover's Play
// stands (lib/crates/CoverPlay). The middle draws a larger button. Pure.
export const SPOTS = ['upperLeft', 'upperRight', 'lowerLeft', 'lowerRight', 'middle'] as const;
export type Spot = (typeof SPOTS)[number];
