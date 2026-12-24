export interface Planet {
  id: string;
  name: string;
  kind: "rocky" | "giant";
  radiusKm: number;
  moons: number;
}

const PLANETS: Planet[] = [
  { id: "earth", name: "Earth", kind: "rocky", radiusKm: 6371, moons: 1 },
  { id: "mars", name: "Mars", kind: "rocky", radiusKm: 3390, moons: 2 },
  { id: "jupiter", name: "Jupiter", kind: "giant", radiusKm: 69911, moons: 95 },
];

export async function loadPlanets(kind: string): Promise<Planet[]> {
  await Promise.resolve();
  return PLANETS.filter((p) => kind === "all" || p.kind === kind);
}

export function findPlanet(name: string): Planet | undefined {
  return PLANETS.find((p) => p.name.toLowerCase() === name.trim().toLowerCase());
}
