// What everything costs, needs and can do. To change the balance, change this file.

// `versus` is how much of the damage gets through to each sort of armor.
const RIFLE = {
    range: 4, damage: 6, reload: 0.6, shot: "bullet", speed: 170,
    versus: { soldier: 1, vehicle: 0.3, building: 0.3 },
};
const ROCKET = {
    range: 5.5, damage: 24, reload: 1.8, shot: "rocket", speed: 90,
    versus: { soldier: 0.3, vehicle: 1, building: 0.8 },
};
const MACHINE_GUN = {
    range: 4, damage: 7, reload: 0.35, shot: "bullet", speed: 190,
    versus: { soldier: 1, vehicle: 0.4, building: 0.25 },
};
const CANNON = {
    range: 5, damage: 28, reload: 1.5, shot: "bullet", speed: 150,
    versus: { soldier: 0.4, vehicle: 1, building: 1 },
};

// `power` is what a building makes, or takes if it is below zero. `size`, `sight` and
// `range` are in cells.
export const BUILDINGS = {
    yard: {
        name: "Construction Yard", size: [3, 3], cost: 0, health: 1200, power: 20, sight: 7,
    },
    power: {
        name: "Power Plant", size: [2, 2], cost: 300, health: 400, power: 100, sight: 4,
        needs: ["yard"],
    },
    refinery: {
        name: "Refinery", size: [3, 2], cost: 1200, health: 700, power: -40, sight: 5,
        needs: ["yard", "power"],
    },
    barracks: {
        name: "Barracks", size: [2, 2], cost: 300, health: 500, power: -20, sight: 5,
        needs: ["yard", "power"],
    },
    factory: {
        name: "War Factory", size: [3, 2], cost: 1000, health: 800, power: -40, sight: 5,
        needs: ["yard", "refinery"],
    },
    turret: {
        name: "Gun Turret", size: [1, 1], cost: 400, health: 400, power: -20, sight: 7,
        needs: ["yard", "barracks"], weapon: CANNON,
    },
};

// `speed` is in pixels a second, and `needs` is the building that a unit comes out of.
export const UNITS = {
    rifle: {
        name: "Rifleman", needs: ["barracks"], cost: 100, health: 50, speed: 14, sight: 5,
        armor: "soldier", weapon: RIFLE,
    },
    rocket: {
        name: "Rocket Soldier", needs: ["barracks"], cost: 250, health: 45, speed: 12, sight: 6,
        armor: "soldier", weapon: ROCKET,
    },
    buggy: {
        name: "Buggy", needs: ["factory"], cost: 400, health: 120, speed: 34, sight: 7,
        armor: "vehicle", weapon: MACHINE_GUN,
    },
    tank: {
        name: "Tank", needs: ["factory"], cost: 700, health: 300, speed: 20, sight: 6,
        armor: "vehicle", weapon: CANNON,
    },
    harvester: {
        name: "Harvester", needs: ["factory"], cost: 900, health: 400, speed: 20, sight: 4,
        armor: "vehicle",
    },
};

export function dataOf(kind) { return BUILDINGS[kind] ?? UNITS[kind]; }

// How many credits of work are done in a second.
export const BUILD_SPEED = 80;
