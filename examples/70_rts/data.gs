// What everything costs, needs and can do. To change the balance, change this file.

// `versus` is how much of the damage gets through to each sort of armor. `barrel` is how far
// the end of the barrel is from the middle, `up` how high it is, and `turn` how fast it can
// be aimed, in radians a second.
const RIFLE = {
    range: 5, damage: 6, reload: 0.6, shot: "bullet", speed: 340, barrel: 8, up: 5, turn: 14,
    versus: { soldier: 1, vehicle: 0.3, building: 0.25 },
};
const ROCKET = {
    range: 6.5, damage: 24, reload: 1.8, shot: "missile", speed: 180, barrel: 6, up: 7, turn: 14,
    versus: { soldier: 0.3, vehicle: 1, building: 0.8 },
};
const MACHINE_GUN = {
    range: 5, damage: 7, reload: 0.35, shot: "bullet", speed: 380, barrel: 6, up: 6, turn: 7,
    versus: { soldier: 1, vehicle: 0.4, building: 0.2 },
};
const CANNON = {
    range: 6, damage: 28, reload: 1.5, shot: "shell", speed: 300, barrel: 14, up: 6, turn: 3,
    versus: { soldier: 0.4, vehicle: 1, building: 1 },
};
const LOOKOUT_GUN = {
    range: 7.5, damage: 7, reload: 0.3, shot: "bullet", speed: 380, barrel: 9, up: 29, turn: 5,
    versus: { soldier: 1, vehicle: 0.35, building: 0.2 },
};

// `power` is what a building makes, or takes if it is below zero. `size`, `sight` and `range`
// are in cells. `turret` is the picture of what turns on top. Units come out of the `door`
// into the cell below the column that it names.
export const BUILDINGS = {
    yard: {
        name: "Construction Yard", size: [4, 4], cost: 0, health: 1200, power: 20, sight: 10,
    },
    power: {
        name: "Power Plant", size: [3, 3], cost: 300, health: 400, power: 100, sight: 6,
        needs: ["yard"],
    },
    refinery: {
        name: "Refinery", size: [5, 3], cost: 1200, health: 700, power: -40, sight: 7,
        needs: ["yard", "power"], door: { column: 1, y: 9, width: 26, height: 15 },
    },
    barracks: {
        name: "Barracks", size: [3, 3], cost: 300, health: 500, power: -20, sight: 7,
        needs: ["yard", "power"], door: { column: 1, y: 13, width: 9, height: 12 },
    },
    factory: {
        name: "War Factory", size: [5, 3], cost: 1000, health: 800, power: -40, sight: 7,
        needs: ["yard", "refinery"], door: { column: 2, y: 13, width: 28, height: 17 },
    },
    turret: {
        name: "Gun Turret", size: [1, 1], cost: 400, health: 400, power: -20, sight: 9,
        needs: ["yard", "barracks"], weapon: CANNON, turret: "gun",
    },
    sandbags: {
        name: "Sandbags", size: [1, 1], cost: 20, health: 120, power: 0, sight: 2,
        needs: ["yard", "barracks"], isFence: true,
    },
    wall: {
        name: "Stone Wall", size: [1, 1], cost: 60, health: 400, power: 0, sight: 2,
        needs: ["yard", "barracks"], isFence: true,
    },
    gate: {
        name: "Gate", size: [1, 1], cost: 150, health: 400, power: 0, sight: 3,
        needs: ["yard", "barracks"], isFence: true,
    },
    tower: {
        name: "Guard Tower", size: [1, 1], cost: 250, health: 250, power: 0, sight: 11,
        needs: ["yard", "barracks"], weapon: LOOKOUT_GUN, turret: "gunner",
    },
};

// `speed` is in pixels a second and `turn` in radians a second. `needs` is the building that a
// unit comes out of.
export const UNITS = {
    rifle: {
        name: "Rifleman", needs: ["barracks"], cost: 100, health: 50, speed: 28, turn: 14,
        sight: 7, armor: "soldier", weapon: RIFLE,
    },
    rocket: {
        name: "Rocket Soldier", needs: ["barracks"], cost: 250, health: 45, speed: 24, turn: 14,
        sight: 8, armor: "soldier", weapon: ROCKET,
    },
    buggy: {
        name: "Buggy", needs: ["factory"], cost: 400, health: 120, speed: 72, turn: 5,
        sight: 10, armor: "vehicle", weapon: MACHINE_GUN, turret: "buggyTurret",
    },
    tank: {
        name: "Tank", needs: ["factory"], cost: 700, health: 300, speed: 42, turn: 2.8,
        sight: 8, armor: "vehicle", weapon: CANNON, turret: "tankTurret",
    },
    harvester: {
        name: "Harvester", needs: ["factory"], cost: 900, health: 400, speed: 42, turn: 2.8,
        sight: 6, armor: "vehicle",
    },
};

export function dataOf(kind) { return BUILDINGS[kind] ?? UNITS[kind]; }

// How many credits of work are done in a second.
export const BUILD_SPEED = 80;
