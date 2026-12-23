//! Original hand-drawn-style map icons (pass 25).
//!
//! Hubert sent an Adobe Stock fantasy-map icon search as a style
//! reference. No stock assets were downloaded or copied; every
//! glyph below is original line work drawn for this app, in the
//! generic vocabulary of fantasy maps (mountains, castles, ships).
//! Glyphs are segment lists in icon-box coordinates (-0.5..0.5),
//! shared by raster, GUI and the contact sheet. The hand-drawn
//! look comes from `wobble`: each straight segment is subdivided
//! and offset perpendicular by a deterministic hash, so strokes
//! look inked rather than ruled, and identical in every renderer.

use image::{Rgb, RgbImage};

use crate::map::MapData;
use crate::render::{disc, line_w, relief_glyph, ReliefKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconKind {
    Mountain, SnowMountain, Hills, Conifer, Deciduous, Cactus, Dune, Swamp, Castle, Town, Village, Port, Tower, Monastery, Compass, Ship, Dragon, Anchor, Bridge, Ruin, Volcano, Canyon, Cliff, Cave, Waterfall, Lake, Island, Glacier, Crater, Plateau, Ravine, Peak, City, Hamlet, Farm, Inn, Market, Lighthouse, Windmill, Mine, Quarry, Camp, Fortress, Temple, Shrine, Library, PineForest, Oak, Palm, Flower, Mushroom, Fern, Wheat, Vine, Herb, Reed, Boulder, WaterfallPool, Wyvern, Griffin, Unicorn, Wolf, Bear, Stag, Boar, Eagle, Owl, Serpent, Kraken, Spider, Bat, Horse, Fish, Rune, Portal, Potion, Wand, Staff, CrystalBall, Spellbook, Flame, Frost, Lightning, Moon, StarMagic, Key, Chest, Coin, Gem, Crown, Ring, Amulet, TreasureMap, Lantern, Rope, Backpack, Scroll, Hourglass, Sword, Axe, Bow, Spear, Dagger, Mace, Shield, Helmet, Armour, Crossbow, Warhammer, Gauntlet, Boat, Cart, Wagon, Signpost, Tent, Campfire, Sail, Raft, Carriage, Road, Gold, Iron, Wood, Stone, Coal, Salt, Grain, Wool, Wine, Honey, Crystal, Pearl, Sun, Skull, Eye, Hand, Heart, Leaf, Wave, Banner, Crest, Keyhole, CompassStar,
}

impl IconKind {
    pub const ALL: [IconKind; 143] = [
        IconKind::Mountain,
        IconKind::SnowMountain,
        IconKind::Hills,
        IconKind::Conifer,
        IconKind::Deciduous,
        IconKind::Cactus,
        IconKind::Dune,
        IconKind::Swamp,
        IconKind::Castle,
        IconKind::Town,
        IconKind::Village,
        IconKind::Port,
        IconKind::Tower,
        IconKind::Monastery,
        IconKind::Compass,
        IconKind::Ship,
        IconKind::Dragon,
        IconKind::Anchor,
        IconKind::Bridge,
        IconKind::Ruin,
        IconKind::Volcano,
        IconKind::Canyon,
        IconKind::Cliff,
        IconKind::Cave,
        IconKind::Waterfall,
        IconKind::Lake,
        IconKind::Island,
        IconKind::Glacier,
        IconKind::Crater,
        IconKind::Plateau,
        IconKind::Ravine,
        IconKind::Peak,
        IconKind::City,
        IconKind::Hamlet,
        IconKind::Farm,
        IconKind::Inn,
        IconKind::Market,
        IconKind::Lighthouse,
        IconKind::Windmill,
        IconKind::Mine,
        IconKind::Quarry,
        IconKind::Camp,
        IconKind::Fortress,
        IconKind::Temple,
        IconKind::Shrine,
        IconKind::Library,
        IconKind::PineForest,
        IconKind::Oak,
        IconKind::Palm,
        IconKind::Flower,
        IconKind::Mushroom,
        IconKind::Fern,
        IconKind::Wheat,
        IconKind::Vine,
        IconKind::Herb,
        IconKind::Reed,
        IconKind::Boulder,
        IconKind::WaterfallPool,
        IconKind::Wyvern,
        IconKind::Griffin,
        IconKind::Unicorn,
        IconKind::Wolf,
        IconKind::Bear,
        IconKind::Stag,
        IconKind::Boar,
        IconKind::Eagle,
        IconKind::Owl,
        IconKind::Serpent,
        IconKind::Kraken,
        IconKind::Spider,
        IconKind::Bat,
        IconKind::Horse,
        IconKind::Fish,
        IconKind::Rune,
        IconKind::Portal,
        IconKind::Potion,
        IconKind::Wand,
        IconKind::Staff,
        IconKind::CrystalBall,
        IconKind::Spellbook,
        IconKind::Flame,
        IconKind::Frost,
        IconKind::Lightning,
        IconKind::Moon,
        IconKind::StarMagic,
        IconKind::Key,
        IconKind::Chest,
        IconKind::Coin,
        IconKind::Gem,
        IconKind::Crown,
        IconKind::Ring,
        IconKind::Amulet,
        IconKind::TreasureMap,
        IconKind::Lantern,
        IconKind::Rope,
        IconKind::Backpack,
        IconKind::Scroll,
        IconKind::Hourglass,
        IconKind::Sword,
        IconKind::Axe,
        IconKind::Bow,
        IconKind::Spear,
        IconKind::Dagger,
        IconKind::Mace,
        IconKind::Shield,
        IconKind::Helmet,
        IconKind::Armour,
        IconKind::Crossbow,
        IconKind::Warhammer,
        IconKind::Gauntlet,
        IconKind::Boat,
        IconKind::Cart,
        IconKind::Wagon,
        IconKind::Signpost,
        IconKind::Tent,
        IconKind::Campfire,
        IconKind::Sail,
        IconKind::Raft,
        IconKind::Carriage,
        IconKind::Road,
        IconKind::Gold,
        IconKind::Iron,
        IconKind::Wood,
        IconKind::Stone,
        IconKind::Coal,
        IconKind::Salt,
        IconKind::Grain,
        IconKind::Wool,
        IconKind::Wine,
        IconKind::Honey,
        IconKind::Crystal,
        IconKind::Pearl,
        IconKind::Sun,
        IconKind::Skull,
        IconKind::Eye,
        IconKind::Hand,
        IconKind::Heart,
        IconKind::Leaf,
        IconKind::Wave,
        IconKind::Banner,
        IconKind::Crest,
        IconKind::Keyhole,
        IconKind::CompassStar,
    ];
    pub const CATEGORIES: [&'static str; 10] = [
        "Terrain", "Settlements", "Nature", "Creatures", "Magic",
        "Items", "Weapons", "Travel", "Resources", "Symbols",
    ];
    pub fn name(&self) -> &'static str {
        match self {
            Self::Mountain => "Mountain",
            Self::SnowMountain => "Snow mountain",
            Self::Hills => "Hills",
            Self::Conifer => "Conifer forest",
            Self::Deciduous => "Deciduous forest",
            Self::Cactus => "Cactus",
            Self::Dune => "Dunes",
            Self::Swamp => "Swamp",
            Self::Castle => "Castle (capital)",
            Self::Town => "Town",
            Self::Village => "Village",
            Self::Port => "Port",
            Self::Tower => "Tower (fort)",
            Self::Monastery => "Monastery",
            Self::Compass => "Compass rose",
            Self::Ship => "Ship",
            Self::Dragon => "Dragon (here be…)",
            Self::Anchor => "Anchor",
            Self::Bridge => "Bridge",
            Self::Ruin => "Ruin",
            Self::Volcano => "Volcano",
            Self::Canyon => "Canyon",
            Self::Cliff => "Cliff",
            Self::Cave => "Cave",
            Self::Waterfall => "Waterfall",
            Self::Lake => "Lake",
            Self::Island => "Island",
            Self::Glacier => "Glacier",
            Self::Crater => "Crater",
            Self::Plateau => "Plateau",
            Self::Ravine => "Ravine",
            Self::Peak => "Peak",
            Self::City => "City",
            Self::Hamlet => "Hamlet",
            Self::Farm => "Farm",
            Self::Inn => "Inn",
            Self::Market => "Market",
            Self::Lighthouse => "Lighthouse",
            Self::Windmill => "Windmill",
            Self::Mine => "Mine",
            Self::Quarry => "Quarry",
            Self::Camp => "Camp",
            Self::Fortress => "Fortress",
            Self::Temple => "Temple",
            Self::Shrine => "Shrine",
            Self::Library => "Library",
            Self::PineForest => "Pine forest",
            Self::Oak => "Oak tree",
            Self::Palm => "Palm",
            Self::Flower => "Flower",
            Self::Mushroom => "Mushroom",
            Self::Fern => "Fern",
            Self::Wheat => "Wheat",
            Self::Vine => "Vine",
            Self::Herb => "Herbs",
            Self::Reed => "Reeds",
            Self::Boulder => "Boulder",
            Self::WaterfallPool => "Pool",
            Self::Wyvern => "Wyvern",
            Self::Griffin => "Griffin",
            Self::Unicorn => "Unicorn",
            Self::Wolf => "Wolf",
            Self::Bear => "Bear",
            Self::Stag => "Stag",
            Self::Boar => "Boar",
            Self::Eagle => "Eagle",
            Self::Owl => "Owl",
            Self::Serpent => "Serpent",
            Self::Kraken => "Kraken",
            Self::Spider => "Spider",
            Self::Bat => "Bat",
            Self::Horse => "Horse",
            Self::Fish => "Fish",
            Self::Rune => "Rune stone",
            Self::Portal => "Portal",
            Self::Potion => "Potion",
            Self::Wand => "Wand",
            Self::Staff => "Staff",
            Self::CrystalBall => "Crystal ball",
            Self::Spellbook => "Spellbook",
            Self::Flame => "Flame",
            Self::Frost => "Frost",
            Self::Lightning => "Lightning",
            Self::Moon => "Moon",
            Self::StarMagic => "Magic star",
            Self::Key => "Key",
            Self::Chest => "Treasure chest",
            Self::Coin => "Coins",
            Self::Gem => "Gem",
            Self::Crown => "Crown",
            Self::Ring => "Ring",
            Self::Amulet => "Amulet",
            Self::TreasureMap => "Treasure map",
            Self::Lantern => "Lantern",
            Self::Rope => "Rope",
            Self::Backpack => "Backpack",
            Self::Scroll => "Scroll",
            Self::Hourglass => "Hourglass",
            Self::Sword => "Sword",
            Self::Axe => "Axe",
            Self::Bow => "Bow",
            Self::Spear => "Spear",
            Self::Dagger => "Dagger",
            Self::Mace => "Mace",
            Self::Shield => "Shield",
            Self::Helmet => "Helmet",
            Self::Armour => "Armour",
            Self::Crossbow => "Crossbow",
            Self::Warhammer => "Warhammer",
            Self::Gauntlet => "Gauntlet",
            Self::Boat => "Boat",
            Self::Cart => "Cart",
            Self::Wagon => "Wagon",
            Self::Signpost => "Signpost",
            Self::Tent => "Tent",
            Self::Campfire => "Campfire",
            Self::Sail => "Sail",
            Self::Raft => "Raft",
            Self::Carriage => "Carriage",
            Self::Road => "Road",
            Self::Gold => "Gold",
            Self::Iron => "Iron ingot",
            Self::Wood => "Wood",
            Self::Stone => "Stone",
            Self::Coal => "Coal",
            Self::Salt => "Salt",
            Self::Grain => "Grain sack",
            Self::Wool => "Wool",
            Self::Wine => "Wine barrel",
            Self::Honey => "Honey",
            Self::Crystal => "Crystal",
            Self::Pearl => "Pearl shell",
            Self::Sun => "Sun",
            Self::Skull => "Skull",
            Self::Eye => "Eye",
            Self::Hand => "Hand",
            Self::Heart => "Heart",
            Self::Leaf => "Leaf",
            Self::Wave => "Wave",
            Self::Banner => "Banner",
            Self::Crest => "Crest",
            Self::Keyhole => "Keyhole",
            Self::CompassStar => "North star",
        }
    }
    /// Stable sidecar slug (never rename: user files carry these).
    pub fn slug(&self) -> &'static str {
        match self {
            Self::Mountain => "mountain",
            Self::SnowMountain => "snow-mountain",
            Self::Hills => "hills",
            Self::Conifer => "conifer",
            Self::Deciduous => "deciduous",
            Self::Cactus => "cactus",
            Self::Dune => "dune",
            Self::Swamp => "swamp",
            Self::Castle => "castle",
            Self::Town => "town",
            Self::Village => "village",
            Self::Port => "port",
            Self::Tower => "tower",
            Self::Monastery => "monastery",
            Self::Compass => "compass",
            Self::Ship => "ship",
            Self::Dragon => "dragon",
            Self::Anchor => "anchor",
            Self::Bridge => "bridge",
            Self::Ruin => "ruin",
            Self::Volcano => "volcano",
            Self::Canyon => "canyon",
            Self::Cliff => "cliff",
            Self::Cave => "cave",
            Self::Waterfall => "waterfall",
            Self::Lake => "lake",
            Self::Island => "island",
            Self::Glacier => "glacier",
            Self::Crater => "crater",
            Self::Plateau => "plateau",
            Self::Ravine => "ravine",
            Self::Peak => "peak",
            Self::City => "city",
            Self::Hamlet => "hamlet",
            Self::Farm => "farm",
            Self::Inn => "inn",
            Self::Market => "market",
            Self::Lighthouse => "lighthouse",
            Self::Windmill => "windmill",
            Self::Mine => "mine",
            Self::Quarry => "quarry",
            Self::Camp => "camp",
            Self::Fortress => "fortress",
            Self::Temple => "temple",
            Self::Shrine => "shrine",
            Self::Library => "library",
            Self::PineForest => "pine-forest",
            Self::Oak => "oak",
            Self::Palm => "palm",
            Self::Flower => "flower",
            Self::Mushroom => "mushroom",
            Self::Fern => "fern",
            Self::Wheat => "wheat",
            Self::Vine => "vine",
            Self::Herb => "herb",
            Self::Reed => "reed",
            Self::Boulder => "boulder",
            Self::WaterfallPool => "pool",
            Self::Wyvern => "wyvern",
            Self::Griffin => "griffin",
            Self::Unicorn => "unicorn",
            Self::Wolf => "wolf",
            Self::Bear => "bear",
            Self::Stag => "stag",
            Self::Boar => "boar",
            Self::Eagle => "eagle",
            Self::Owl => "owl",
            Self::Serpent => "serpent",
            Self::Kraken => "kraken",
            Self::Spider => "spider",
            Self::Bat => "bat",
            Self::Horse => "horse",
            Self::Fish => "fish",
            Self::Rune => "rune",
            Self::Portal => "portal",
            Self::Potion => "potion",
            Self::Wand => "wand",
            Self::Staff => "staff",
            Self::CrystalBall => "crystal-ball",
            Self::Spellbook => "spellbook",
            Self::Flame => "flame",
            Self::Frost => "frost",
            Self::Lightning => "lightning",
            Self::Moon => "moon",
            Self::StarMagic => "magic-star",
            Self::Key => "key",
            Self::Chest => "chest",
            Self::Coin => "coin",
            Self::Gem => "gem",
            Self::Crown => "crown",
            Self::Ring => "ring",
            Self::Amulet => "amulet",
            Self::TreasureMap => "treasure-map",
            Self::Lantern => "lantern",
            Self::Rope => "rope",
            Self::Backpack => "backpack",
            Self::Scroll => "scroll",
            Self::Hourglass => "hourglass",
            Self::Sword => "sword",
            Self::Axe => "axe",
            Self::Bow => "bow",
            Self::Spear => "spear",
            Self::Dagger => "dagger",
            Self::Mace => "mace",
            Self::Shield => "shield",
            Self::Helmet => "helmet",
            Self::Armour => "armour",
            Self::Crossbow => "crossbow",
            Self::Warhammer => "warhammer",
            Self::Gauntlet => "gauntlet",
            Self::Boat => "boat",
            Self::Cart => "cart",
            Self::Wagon => "wagon",
            Self::Signpost => "signpost",
            Self::Tent => "tent",
            Self::Campfire => "campfire",
            Self::Sail => "sail",
            Self::Raft => "raft",
            Self::Carriage => "carriage",
            Self::Road => "road",
            Self::Gold => "gold",
            Self::Iron => "iron",
            Self::Wood => "wood",
            Self::Stone => "stone",
            Self::Coal => "coal",
            Self::Salt => "salt",
            Self::Grain => "grain",
            Self::Wool => "wool",
            Self::Wine => "wine",
            Self::Honey => "honey",
            Self::Crystal => "crystal",
            Self::Pearl => "pearl",
            Self::Sun => "sun",
            Self::Skull => "skull",
            Self::Eye => "eye",
            Self::Hand => "hand",
            Self::Heart => "heart",
            Self::Leaf => "leaf",
            Self::Wave => "wave",
            Self::Banner => "banner",
            Self::Crest => "crest",
            Self::Keyhole => "keyhole",
            Self::CompassStar => "north-star",
        }
    }
    pub fn category(&self) -> &'static str {
        match self {
            Self::Mountain => "Terrain",
            Self::SnowMountain => "Terrain",
            Self::Hills => "Terrain",
            Self::Conifer => "Nature",
            Self::Deciduous => "Nature",
            Self::Cactus => "Nature",
            Self::Dune => "Terrain",
            Self::Swamp => "Nature",
            Self::Castle => "Settlements",
            Self::Town => "Settlements",
            Self::Village => "Settlements",
            Self::Port => "Settlements",
            Self::Tower => "Settlements",
            Self::Monastery => "Settlements",
            Self::Compass => "Symbols",
            Self::Ship => "Travel",
            Self::Dragon => "Creatures",
            Self::Anchor => "Travel",
            Self::Bridge => "Travel",
            Self::Ruin => "Settlements",
            Self::Volcano => "Terrain",
            Self::Canyon => "Terrain",
            Self::Cliff => "Terrain",
            Self::Cave => "Terrain",
            Self::Waterfall => "Terrain",
            Self::Lake => "Terrain",
            Self::Island => "Terrain",
            Self::Glacier => "Terrain",
            Self::Crater => "Terrain",
            Self::Plateau => "Terrain",
            Self::Ravine => "Terrain",
            Self::Peak => "Terrain",
            Self::City => "Settlements",
            Self::Hamlet => "Settlements",
            Self::Farm => "Settlements",
            Self::Inn => "Settlements",
            Self::Market => "Settlements",
            Self::Lighthouse => "Settlements",
            Self::Windmill => "Settlements",
            Self::Mine => "Settlements",
            Self::Quarry => "Settlements",
            Self::Camp => "Settlements",
            Self::Fortress => "Settlements",
            Self::Temple => "Settlements",
            Self::Shrine => "Settlements",
            Self::Library => "Settlements",
            Self::PineForest => "Nature",
            Self::Oak => "Nature",
            Self::Palm => "Nature",
            Self::Flower => "Nature",
            Self::Mushroom => "Nature",
            Self::Fern => "Nature",
            Self::Wheat => "Nature",
            Self::Vine => "Nature",
            Self::Herb => "Nature",
            Self::Reed => "Nature",
            Self::Boulder => "Nature",
            Self::WaterfallPool => "Nature",
            Self::Wyvern => "Creatures",
            Self::Griffin => "Creatures",
            Self::Unicorn => "Creatures",
            Self::Wolf => "Creatures",
            Self::Bear => "Creatures",
            Self::Stag => "Creatures",
            Self::Boar => "Creatures",
            Self::Eagle => "Creatures",
            Self::Owl => "Creatures",
            Self::Serpent => "Creatures",
            Self::Kraken => "Creatures",
            Self::Spider => "Creatures",
            Self::Bat => "Creatures",
            Self::Horse => "Creatures",
            Self::Fish => "Creatures",
            Self::Rune => "Magic",
            Self::Portal => "Magic",
            Self::Potion => "Magic",
            Self::Wand => "Magic",
            Self::Staff => "Magic",
            Self::CrystalBall => "Magic",
            Self::Spellbook => "Magic",
            Self::Flame => "Magic",
            Self::Frost => "Magic",
            Self::Lightning => "Magic",
            Self::Moon => "Magic",
            Self::StarMagic => "Magic",
            Self::Key => "Items",
            Self::Chest => "Items",
            Self::Coin => "Items",
            Self::Gem => "Items",
            Self::Crown => "Items",
            Self::Ring => "Items",
            Self::Amulet => "Items",
            Self::TreasureMap => "Items",
            Self::Lantern => "Items",
            Self::Rope => "Items",
            Self::Backpack => "Items",
            Self::Scroll => "Items",
            Self::Hourglass => "Items",
            Self::Sword => "Weapons",
            Self::Axe => "Weapons",
            Self::Bow => "Weapons",
            Self::Spear => "Weapons",
            Self::Dagger => "Weapons",
            Self::Mace => "Weapons",
            Self::Shield => "Weapons",
            Self::Helmet => "Weapons",
            Self::Armour => "Weapons",
            Self::Crossbow => "Weapons",
            Self::Warhammer => "Weapons",
            Self::Gauntlet => "Weapons",
            Self::Boat => "Travel",
            Self::Cart => "Travel",
            Self::Wagon => "Travel",
            Self::Signpost => "Travel",
            Self::Tent => "Travel",
            Self::Campfire => "Travel",
            Self::Sail => "Travel",
            Self::Raft => "Travel",
            Self::Carriage => "Travel",
            Self::Road => "Travel",
            Self::Gold => "Resources",
            Self::Iron => "Resources",
            Self::Wood => "Resources",
            Self::Stone => "Resources",
            Self::Coal => "Resources",
            Self::Salt => "Resources",
            Self::Grain => "Resources",
            Self::Wool => "Resources",
            Self::Wine => "Resources",
            Self::Honey => "Resources",
            Self::Crystal => "Resources",
            Self::Pearl => "Resources",
            Self::Sun => "Symbols",
            Self::Skull => "Symbols",
            Self::Eye => "Symbols",
            Self::Hand => "Symbols",
            Self::Heart => "Symbols",
            Self::Leaf => "Symbols",
            Self::Wave => "Symbols",
            Self::Banner => "Symbols",
            Self::Crest => "Symbols",
            Self::Keyhole => "Symbols",
            Self::CompassStar => "Symbols",
        }
    }
    pub fn from_slug(slug: &str) -> Option<IconKind> {
        IconKind::ALL.into_iter().find(|k| k.slug() == slug)
    }
    pub fn ink(&self) -> [u8; 3] {
        match self.category() {
            "Terrain" => [92, 70, 52],
            "Nature" => [52, 92, 52],
            "Creatures" => [140, 60, 48],
            "Magic" => [96, 64, 140],
            "Items" => [150, 116, 64],
            "Weapons" => [70, 74, 84],
            "Travel" => [52, 78, 110],
            "Resources" => [140, 104, 40],
            "Symbols" => [110, 64, 64],
            _ => [58, 48, 38],
        }
    }
}

/// Segment + disc glyph for an icon, icon-box coordinates.
pub fn glyph(kind: IconKind)
    -> (Vec<((f64, f64), (f64, f64))>, Vec<((f64, f64), f64)>)
{
    let s = |a: (f64, f64), b: (f64, f64)| (a, b);
    if let Some(g) = extra_glyph(kind) { return g; }
    match kind {
        IconKind::Mountain => relief_glyph(ReliefKind::Mount, 1),
        IconKind::SnowMountain => relief_glyph(ReliefKind::MountSnow, 1),
        IconKind::Hills => relief_glyph(ReliefKind::Hill, 1),
        IconKind::Conifer => relief_glyph(ReliefKind::Conifer, 1),
        IconKind::Deciduous => relief_glyph(ReliefKind::Deciduous, 1),
        IconKind::Cactus => relief_glyph(ReliefKind::Cactus, 1),
        IconKind::Dune => relief_glyph(ReliefKind::Dune, 1),
        IconKind::Swamp => relief_glyph(ReliefKind::Swamp, 1),
        IconKind::Castle => (vec![
            // Two towers + keep, battlements, gate, pennant.
            s((-0.42, 0.46), (-0.42, -0.18)), s((-0.42, -0.18), (-0.30, -0.18)),
            s((-0.30, -0.18), (-0.30, -0.30)), s((-0.30, -0.30), (-0.18, -0.30)),
            s((-0.18, -0.30), (-0.18, -0.18)), s((-0.18, -0.18), (-0.06, -0.18)),
            s((-0.06, -0.18), (-0.06, -0.42)), s((-0.06, -0.42), (0.06, -0.42)),
            s((0.06, -0.42), (0.06, -0.18)), s((0.18, -0.18), (0.18, -0.30)),
            s((0.18, -0.30), (0.30, -0.30)), s((0.30, -0.30), (0.30, -0.18)),
            s((0.30, -0.18), (0.42, -0.18)), s((0.42, -0.18), (0.42, 0.46)),
            s((-0.46, 0.46), (0.46, 0.46)),
            s((-0.10, 0.46), (-0.10, 0.16)), s((-0.10, 0.16), (0.0, 0.06)),
            s((0.0, 0.06), (0.10, 0.16)), s((0.10, 0.16), (0.10, 0.46)),
            s((0.0, -0.42), (0.0, -0.62)), s((0.0, -0.62), (0.20, -0.55)),
            s((0.20, -0.55), (0.0, -0.48)),
            s((-0.30, 0.02), (-0.30, 0.18)), s((0.30, 0.02), (0.30, 0.18)),
        ], vec![]),
        IconKind::Town => (vec![
            // Two houses, roofs, doors, chimney smoke curl.
            s((-0.44, 0.46), (-0.44, 0.02)), s((-0.44, 0.02), (-0.18, -0.24)),
            s((-0.18, -0.24), (0.08, 0.02)), s((0.08, 0.02), (0.08, 0.46)),
            s((-0.48, 0.46), (0.48, 0.46)),
            s((-0.24, 0.46), (-0.24, 0.18)), s((-0.12, 0.46), (-0.12, 0.18)),
            s((-0.24, 0.18), (-0.12, 0.18)),
            s((0.08, 0.14), (0.30, -0.08)), s((0.30, -0.08), (0.46, 0.14)),
            s((0.46, 0.14), (0.46, 0.46)),
            s((0.22, 0.46), (0.22, 0.28)), s((0.34, 0.46), (0.34, 0.28)),
            s((-0.02, -0.10), (-0.02, -0.30)), s((0.06, -0.10), (0.06, -0.30)),
        ], vec![]),
        IconKind::Village => (vec![
            s((-0.30, 0.44), (-0.30, 0.04)), s((-0.30, 0.04), (0.0, -0.28)),
            s((0.0, -0.28), (0.30, 0.04)), s((0.30, 0.04), (0.30, 0.44)),
            s((-0.38, 0.44), (0.38, 0.44)),
            s((-0.08, 0.44), (-0.08, 0.14)), s((0.08, 0.44), (0.08, 0.14)),
            s((-0.08, 0.14), (0.08, 0.14)),
        ], vec![]),
        IconKind::Port => (vec![
            // House + anchor + waves.
            s((-0.40, 0.18), (-0.40, -0.10)), s((-0.40, -0.10), (-0.16, -0.36)),
            s((-0.16, -0.36), (0.08, -0.10)), s((0.08, -0.10), (0.08, 0.18)),
            s((-0.24, 0.18), (-0.24, -0.04)), s((-0.08, 0.18), (-0.08, -0.04)),
            s((0.30, -0.30), (0.30, 0.16)),
            s((0.14, -0.14), (0.46, -0.14)),
            s((0.30, 0.16), (0.12, 0.02)), s((0.30, 0.16), (0.48, 0.02)),
            s((-0.46, 0.36), (-0.30, 0.28)), s((-0.30, 0.28), (-0.14, 0.36)),
            s((-0.14, 0.36), (0.02, 0.28)), s((0.02, 0.28), (0.18, 0.36)),
            s((0.18, 0.36), (0.34, 0.28)), s((0.34, 0.28), (0.48, 0.36)),
        ], vec![((0.30, -0.38), 0.07)]),
        IconKind::Tower => (vec![
            s((-0.20, 0.46), (-0.16, -0.28)), s((0.20, 0.46), (0.16, -0.28)),
            s((-0.26, -0.28), (-0.26, -0.44)), s((-0.26, -0.44), (-0.10, -0.44)),
            s((-0.10, -0.44), (-0.10, -0.34)), s((-0.10, -0.34), (0.10, -0.34)),
            s((0.10, -0.34), (0.10, -0.44)), s((0.10, -0.44), (0.26, -0.44)),
            s((0.26, -0.44), (0.26, -0.28)), s((-0.26, -0.28), (0.26, -0.28)),
            s((-0.30, 0.46), (0.30, 0.46)),
            s((0.0, -0.10), (0.0, 0.08)),
            s((-0.08, 0.46), (-0.08, 0.24)), s((0.08, 0.46), (0.08, 0.24)),
            s((-0.08, 0.24), (0.0, 0.16)), s((0.0, 0.16), (0.08, 0.24)),
        ], vec![]),
        IconKind::Monastery => (vec![
            s((-0.36, 0.46), (-0.36, 0.02)), s((-0.36, 0.02), (0.0, -0.26)),
            s((0.0, -0.26), (0.36, 0.02)), s((0.36, 0.02), (0.36, 0.46)),
            s((-0.42, 0.46), (0.42, 0.46)),
            s((0.0, -0.26), (0.0, -0.52)), s((-0.10, -0.42), (0.10, -0.42)),
            s((-0.08, 0.46), (-0.08, 0.16)), s((0.08, 0.46), (0.08, 0.16)),
            s((-0.08, 0.16), (0.0, 0.06)), s((0.0, 0.06), (0.08, 0.16)),
        ], vec![]),
        IconKind::Compass => {
            let mut v = Vec::new();
            for i in 0..8 {
                let a = i as f64 * std::f64::consts::FRAC_PI_4;
                let r = if i % 2 == 0 { 0.48 } else { 0.30 };
                let tip = (r * a.sin(), -r * a.cos());
                let b1 = a + 0.32;
                let b2 = a - 0.32;
                v.push(s(tip, (0.10 * b1.sin(), -0.10 * b1.cos())));
                v.push(s(tip, (0.10 * b2.sin(), -0.10 * b2.cos())));
            }
            (v, vec![((0.0, 0.0), 0.055)])
        }
        IconKind::Ship => (vec![
            s((-0.46, 0.18), (-0.30, 0.42)), s((-0.30, 0.42), (0.34, 0.42)),
            s((0.34, 0.42), (0.48, 0.10)), s((0.48, 0.10), (0.30, 0.18)),
            s((-0.46, 0.18), (0.30, 0.18)),
            s((0.0, 0.18), (0.0, -0.50)),
            s((0.0, -0.48), (0.34, -0.08)), s((0.34, -0.08), (0.0, -0.08)),
            s((0.0, -0.36), (-0.28, -0.04)), s((-0.28, -0.04), (0.0, -0.04)),
            s((0.0, -0.50), (0.18, -0.44)), s((0.18, -0.44), (0.0, -0.38)),
            s((-0.40, 0.52), (-0.24, 0.46)), s((-0.24, 0.46), (-0.08, 0.52)),
            s((0.10, 0.52), (0.26, 0.46)), s((0.26, 0.46), (0.42, 0.52)),
        ], vec![]),
        IconKind::Dragon => (vec![
            // Pass 32 original side-profile dragon: horned
            // head, S-neck, great bat wing with finger struts
            // and scalloped trailing edge, clawed legs, long
            // tail ending in an arrow barb.
            s((0.28, -0.34), (0.46, -0.24)), s((0.46, -0.24), (0.32, -0.16)),
            s((0.32, -0.16), (0.20, -0.18)), // jaw
            s((0.28, -0.34), (0.18, -0.48)), s((0.18, -0.48), (0.30, -0.40)), // horn
            s((0.20, -0.18), (0.12, 0.02)), s((0.12, 0.02), (0.18, 0.20)), // chest
            s((0.10, -0.12), (-0.16, -0.46)), s((-0.16, -0.46), (-0.46, -0.40)),
            s((-0.46, -0.40), (-0.30, -0.14)), s((-0.30, -0.14), (-0.42, -0.02)),
            s((-0.42, -0.02), (-0.16, 0.04)), s((-0.16, 0.04), (-0.24, 0.18)),
            s((-0.24, 0.18), (0.02, 0.12)), // wing scallops
            s((0.10, -0.12), (-0.24, -0.28)), s((-0.24, -0.28), (-0.46, -0.40)),
            s((0.18, 0.20), (0.24, 0.40)), s((0.24, 0.40), (0.34, 0.44)),
            s((0.04, 0.16), (-0.02, 0.40)), s((-0.02, 0.40), (0.08, 0.44)), // legs/claws
            s((0.18, 0.20), (-0.10, 0.16)), // torso
            s((-0.06, 0.16), (-0.12, 0.38)), s((-0.12, 0.38), (-0.02, 0.42)),
            s((0.08, 0.18), (0.10, 0.38)), // 4 legs total (vs wyvern 2)
            s((0.02, 0.12), (-0.24, 0.30)), s((-0.24, 0.30), (-0.44, 0.36)), // tail
            s((-0.44, 0.36), (-0.50, 0.24)), s((-0.50, 0.24), (-0.36, 0.28)),
            s((-0.36, 0.28), (-0.38, 0.46)), s((-0.38, 0.46), (-0.44, 0.36)), // barb
        ], vec![((0.32, -0.27), 0.034)]),
        IconKind::Anchor => (vec![
            s((0.0, -0.34), (0.0, 0.38)),
            s((-0.24, -0.16), (0.24, -0.16)),
            s((0.0, 0.38), (-0.36, 0.14)), s((0.0, 0.38), (0.36, 0.14)),
            s((-0.36, 0.14), (-0.40, -0.04)), s((0.36, 0.14), (0.40, -0.04)),
        ], vec![((0.0, -0.42), 0.08)]),
        IconKind::Bridge => (vec![
            s((-0.48, 0.02), (-0.24, -0.14)), s((-0.24, -0.14), (0.24, -0.14)),
            s((0.24, -0.14), (0.48, 0.02)),
            s((-0.36, 0.02), (-0.36, 0.34)), s((0.36, 0.02), (0.36, 0.34)),
            s((-0.14, -0.08), (-0.14, 0.30)), s((0.14, -0.08), (0.14, 0.30)),
            s((-0.14, 0.30), (0.0, 0.18)), s((0.0, 0.18), (0.14, 0.30)),
            s((-0.46, 0.46), (-0.30, 0.40)), s((-0.30, 0.40), (-0.14, 0.46)),
            s((0.14, 0.46), (0.30, 0.40)), s((0.30, 0.40), (0.46, 0.46)),
        ], vec![]),
        IconKind::Ruin => (vec![
            s((-0.36, 0.46), (-0.36, -0.30)), s((-0.36, -0.30), (-0.18, -0.18)),
            s((-0.18, -0.18), (-0.18, 0.46)),
            s((0.10, 0.46), (0.10, -0.06)), s((0.10, -0.06), (0.28, -0.20)),
            s((0.28, -0.20), (0.28, 0.46)),
            s((-0.44, 0.46), (0.44, 0.46)),
            s((-0.27, 0.02), (-0.27, 0.20)), s((0.19, 0.14), (0.19, 0.30)),
        ], vec![]),
        _ => (vec![], vec![]), // extra_glyph handled above
    }
}

/// Pass 29: expanded original library (in the spirit of
/// game-icons.net's breadth, Hubert's request — no paths copied,
/// every glyph composed here from lines/arcs/discs in the same
/// wobbled-ink style as the original 20).
struct B { segs: Vec<((f64,f64),(f64,f64))>, discs: Vec<((f64,f64),f64)> }
impl B {
    fn l(&mut self, x1: f64, y1: f64, x2: f64, y2: f64) { self.segs.push(((x1,y1),(x2,y2))); }
    fn p(&mut self, pts: &[(f64,f64)]) { for w in pts.windows(2) { self.l(w[0].0,w[0].1,w[1].0,w[1].1); } }
    fn d(&mut self, x: f64, y: f64, r: f64) { self.discs.push(((x,y),r)); }
    fn c(&mut self, x: f64, y: f64, r: f64) { self.arc(x,y,r,0.0,std::f64::consts::TAU); }
    fn arc(&mut self, x: f64, y: f64, r: f64, a0: f64, a1: f64) {
        let n = 14;
        for i in 0..n {
            let t0 = a0 + (a1-a0)*i as f64/n as f64;
            let t1 = a0 + (a1-a0)*(i+1) as f64/n as f64;
            self.l(x+r*t0.cos(), y+r*t0.sin(), x+r*t1.cos(), y+r*t1.sin());
        }
    }
    fn rect(&mut self, x: f64, y: f64, w: f64, h: f64) {
        self.p(&[(x,y),(x+w,y),(x+w,y+h),(x,y+h),(x,y)]);
    }
}
fn extra_glyph(kind: IconKind)
    -> Option<(Vec<((f64,f64),(f64,f64))>, Vec<((f64,f64),f64)>)>
{
    let mut b = B { segs: Vec::new(), discs: Vec::new() };
    match kind {
        IconKind::Volcano => { b.p(&[(-0.42,0.38),(-0.14,-0.18),(-0.05,-0.30),(0.08,-0.30),(0.16,-0.16),(0.42,0.38)]);b.p(&[(-0.05,-0.30),(0.02,-0.12),(-0.03,0.05),(0.05,0.22)]);b.arc(0.,-0.38,0.10,3.4,6.0); }
        IconKind::Canyon => {
            // Pass 32 critic fix: perspective rim opening
            // into a V, asymmetric walls, river on floor.
            b.p(&[(-0.48,-0.30),(-0.16,-0.40),(0.30,-0.36),(0.48,-0.22),(0.20,0.02),(0.26,0.38)]);
            b.p(&[(-0.48,-0.30),(-0.28,-0.02),(-0.34,0.16),(-0.20,0.38)]);
            b.p(&[(-0.16,-0.40),(-0.08,-0.12),(-0.14,0.12),(-0.04,0.38)]);
            b.p(&[(0.30,-0.36),(0.16,-0.10),(0.22,0.14),(0.12,0.38)]);
            b.p(&[(-0.02,-0.08),(0.05,0.12),(-0.01,0.38)]); // river
            b.l(-0.20,0.38,0.26,0.38);
        }
        IconKind::Cliff => {
            // Pass 32: plateau lip with grass tufts, one
            // bold jagged face, two strata ledges, talus.
            b.p(&[(-0.48,-0.28),(0.10,-0.32),(0.20,-0.14),(0.10,0.02),(0.22,0.12),(0.16,0.28),(0.28,0.40)]);
            b.p(&[(-0.42,-0.28),(-0.38,-0.42)]); b.p(&[(-0.18,-0.30),(-0.14,-0.44)]);
            b.p(&[(0.02,-0.31),(0.06,-0.43)]);
            b.l(-0.48,0.14,0.16,0.28); b.p(&[(0.14,-0.30),(0.24,-0.12),(0.14,0.04),(0.26,0.14),(0.20,0.30),(0.30,0.40)]);
            b.p(&[(0.28,0.40),(0.38,0.26),(0.48,0.40)]);
            b.l(-0.48,0.40,0.48,0.40);
        }
        IconKind::Cave => { b.p(&[(-0.42,0.38),(-0.42,-0.05),(-0.20,-0.35),(0.20,-0.35),(0.42,-0.05),(0.42,0.38)]);b.p(&[(-0.18,0.38),(-0.18,0.02),(0.,-0.18),(0.18,0.02),(0.18,0.38)]); }
        IconKind::Waterfall => { b.l(-0.42,-0.32,-0.08,-0.32);b.l(0.14,-0.32,0.42,-0.32);b.p(&[(-0.08,-0.32),(-0.05,0.18),(-0.12,0.34)]);b.p(&[(0.03,-0.32),(0.06,0.18),(0.,0.34)]);b.p(&[(0.14,-0.32),(0.12,0.18),(0.16,0.34)]);b.arc(0.,0.38,0.22,3.3,6.1); }
        IconKind::Lake => { b.arc(0.,0.,0.36,0.,6.28);b.p(&[(-0.22,0.05),(-0.10,-0.04),(0.,0.05),(0.12,-0.04),(0.22,0.05)]); }
        IconKind::Island => { b.p(&[(-0.30,0.22),(-0.12,-0.08),(0.,-0.20),(0.14,-0.06),(0.30,0.22)]);b.arc(0.,0.28,0.40,3.4,6.0);b.l(0.,-0.20,0.,-0.38);b.p(&[(0.,-0.38),(-0.16,-0.32),(-0.22,-0.20)]);b.p(&[(0.,-0.38),(0.16,-0.34),(0.22,-0.22)]); }
        IconKind::Glacier => { b.p(&[(-0.40,0.36),(-0.28,-0.22),(-0.08,-0.38),(0.10,-0.24),(0.24,-0.34),(0.40,0.36)]);b.p(&[(-0.12,-0.30),(-0.05,-0.05),(-0.14,0.16)]);b.p(&[(0.14,-0.28),(0.08,0.),(0.16,0.20)]); }
        IconKind::Crater => { b.arc(0.,0.05,0.38,0.,6.28);b.arc(0.,0.05,0.18,0.,6.28);b.l(-0.34,-0.24,-0.22,-0.12);b.l(0.34,-0.24,0.22,-0.12); }
        IconKind::Plateau => { b.p(&[(-0.42,0.36),(-0.30,-0.22),(0.30,-0.22),(0.42,0.36)]);b.l(-0.30,-0.02,0.30,-0.02);b.l(-0.36,0.16,0.36,0.16); }
        IconKind::Ravine => { b.p(&[(-0.42,-0.36),(-0.12,-0.36),(-0.04,-0.05),(-0.14,0.36)]);b.p(&[(0.42,-0.36),(0.12,-0.36),(0.04,-0.05),(0.14,0.36)]);b.p(&[(0.,-0.20),(-0.05,0.02),(0.,0.24)]); }
        IconKind::Peak => { b.p(&[(-0.42,0.38),(0.,-0.42),(0.42,0.38)]);b.p(&[(-0.14,-0.14),(0.,-0.05),(0.14,-0.14)]);b.l(-0.42,0.38,0.42,0.38); }
        IconKind::City => { b.rect(-0.36,-0.05,0.22,0.42);b.rect(-0.10,-0.32,0.24,0.69);b.rect(0.18,-0.12,0.20,0.49);b.d(-0.25,0.08,0.03);b.d(0.02,-0.15,0.03);b.d(0.02,0.05,0.03);b.d(0.28,0.05,0.03); }
        IconKind::Hamlet => { b.p(&[(-0.34,0.05),(-0.16,-0.14),(0.02,0.05)]);b.rect(-0.28,0.05,0.24,0.30);b.p(&[(0.08,0.16),(0.22,0.02),(0.36,0.16)]);b.rect(0.13,0.16,0.18,0.20); }
        IconKind::Farm => { b.rect(-0.30,-0.02,0.45,0.38);b.p(&[(-0.38,-0.02),(-0.08,-0.30),(0.22,-0.02)]);b.l(-0.20,0.36,-0.20,0.12);b.l(0.05,0.36,0.05,0.12);b.l(-0.20,0.12,0.05,0.12);b.p(&[(0.26,0.36),(0.30,0.12),(0.38,0.36)]); }
        IconKind::Inn => { b.rect(-0.34,-0.02,0.68,0.38);b.p(&[(-0.42,-0.02),(0.,-0.34),(0.42,-0.02)]);b.rect(-0.08,0.12,0.16,0.24);b.l(0.24,-0.30,0.24,-0.08);b.rect(0.16,-0.08,0.16,0.12); }
        IconKind::Market => { b.p(&[(-0.42,-0.10),(-0.30,-0.34),(0.30,-0.34),(0.42,-0.10)]);b.l(-0.42,-0.10,0.42,-0.10);b.l(-0.32,-0.10,-0.32,0.36);b.l(0.32,-0.10,0.32,0.36);b.l(-0.32,0.16,0.32,0.16);b.d(-0.15,0.02,0.05);b.d(0.05,0.02,0.05);b.d(0.20,0.02,0.04); }
        IconKind::Lighthouse => { b.p(&[(-0.14,0.38),(-0.09,-0.18),(0.09,-0.18),(0.14,0.38)]);b.rect(-0.13,-0.34,0.26,0.16);b.l(-0.11,-0.02,0.11,-0.02);b.l(-0.13,0.18,0.13,0.18);b.l(0.18,-0.28,0.40,-0.38);b.l(0.18,-0.20,0.40,-0.12);b.l(-0.18,-0.28,-0.40,-0.38); }
        IconKind::Windmill => { b.p(&[(-0.16,0.40),(-0.09,-0.05),(0.09,-0.05),(0.16,0.40)]);b.l(0.,-0.12,0.30,-0.40);b.l(0.,-0.12,-0.30,-0.40);b.l(0.,-0.12,0.30,0.14);b.l(0.,-0.12,-0.30,0.14);b.d(0.,-0.12,0.04); }
        IconKind::Mine => { b.p(&[(-0.42,0.38),(-0.20,-0.28),(0.20,-0.28),(0.42,0.38)]);b.p(&[(-0.16,0.38),(-0.16,0.05),(0.,-0.10),(0.16,0.05),(0.16,0.38)]);b.l(-0.30,-0.38,-0.08,-0.16);b.p(&[(-0.36,-0.30),(-0.24,-0.42),(-0.14,-0.34)]); }
        IconKind::Quarry => { b.p(&[(-0.42,0.36),(-0.42,-0.10),(-0.14,-0.10),(-0.14,0.08),(0.12,0.08),(0.12,0.24),(0.42,0.24),(0.42,0.36)]);b.l(-0.42,0.36,0.42,0.36);b.d(0.28,0.02,0.05); }
        IconKind::Camp => { b.p(&[(-0.40,0.36),(0.,-0.34),(0.40,0.36)]);b.p(&[(-0.14,0.36),(0.,-0.02),(0.14,0.36)]);b.l(-0.44,0.36,0.44,0.36); }
        IconKind::Fortress => { b.rect(-0.38,-0.18,0.76,0.54);b.l(-0.38,-0.18,-0.38,-0.34);b.l(-0.22,-0.34,-0.22,-0.18);b.l(-0.06,-0.34,-0.06,-0.18);b.l(0.10,-0.34,0.10,-0.18);b.l(0.26,-0.34,0.26,-0.18);b.l(0.38,-0.34,0.38,-0.18);b.p(&[(-0.10,0.36),(-0.10,0.08),(0.,-0.02),(0.10,0.08),(0.10,0.36)]); }
        IconKind::Temple => { b.p(&[(-0.42,-0.18),(0.,-0.40),(0.42,-0.18)]);b.l(-0.42,-0.18,0.42,-0.18);b.l(-0.30,-0.10,-0.30,0.28);b.l(-0.10,-0.10,-0.10,0.28);b.l(0.10,-0.10,0.10,0.28);b.l(0.30,-0.10,0.30,0.28);b.l(-0.42,0.36,0.42,0.36); }
        IconKind::Shrine => { b.p(&[(-0.30,0.36),(-0.30,-0.05),(0.,-0.34),(0.30,-0.05),(0.30,0.36)]);b.c(0.,0.05,0.13);b.d(0.,0.05,0.04);b.l(-0.38,0.36,0.38,0.36); }
        IconKind::Library => { b.rect(-0.36,-0.28,0.72,0.64);b.l(-0.36,-0.28,0.,-0.40);b.l(0.36,-0.28,0.,-0.40);b.l(0.,-0.28,0.,0.36);b.l(-0.24,-0.08,-0.08,-0.08);b.l(-0.24,0.08,-0.08,0.08);b.l(0.08,-0.08,0.24,-0.08);b.l(0.08,0.08,0.24,0.08); }
        IconKind::PineForest => { b.p(&[(-0.28,0.18),(-0.16,-0.28),(-0.04,0.18)]);b.l(-0.16,0.18,-0.16,0.36);b.p(&[(-0.02,0.22),(0.12,-0.36),(0.26,0.22)]);b.l(0.12,0.22,0.12,0.38);b.p(&[(0.20,0.26),(0.30,-0.10),(0.40,0.26)]); }
        IconKind::Oak => { b.c(0.,-0.16,0.26);b.p(&[(-0.05,0.05),(-0.08,0.38)]);b.p(&[(0.05,0.05),(0.10,0.38)]);b.l(-0.20,0.38,0.22,0.38);b.d(-0.12,-0.20,0.03);b.d(0.12,-0.08,0.03); }
        IconKind::Palm => { b.p(&[(0.,0.40),(-0.04,0.05),(0.,-0.22)]);b.p(&[(0.,-0.22),(-0.24,-0.34),(-0.40,-0.22)]);b.p(&[(0.,-0.22),(-0.10,-0.42),(-0.26,-0.42)]);b.p(&[(0.,-0.22),(0.18,-0.40),(0.34,-0.34)]);b.p(&[(0.,-0.22),(0.28,-0.24),(0.40,-0.08)]); }
        IconKind::Flower => { b.c(0.,-0.18,0.09);b.c(-0.16,-0.26,0.09);b.c(0.16,-0.26,0.09);b.c(-0.14,-0.04,0.09);b.c(0.14,-0.04,0.09);b.p(&[(0.,-0.02),(0.,0.38)]);b.p(&[(0.,0.18),(-0.20,0.10),(-0.24,0.24),(0.,0.26)]); }
        IconKind::Mushroom => { b.arc(0.,-0.02,0.34,3.14,6.28);b.l(-0.34,-0.02,0.34,-0.02);b.p(&[(-0.12,-0.02),(-0.14,0.36),(0.14,0.36),(0.12,-0.02)]);b.d(-0.16,-0.16,0.04);b.d(0.12,-0.22,0.03); }
        IconKind::Fern => { b.p(&[(0.,0.40),(0.,-0.38)]);b.p(&[(0.,-0.22),(-0.24,-0.34)]);b.p(&[(0.,-0.22),(0.24,-0.34)]);b.p(&[(0.,-0.02),(-0.30,-0.12)]);b.p(&[(0.,-0.02),(0.30,-0.12)]);b.p(&[(0.,0.18),(-0.26,0.10)]);b.p(&[(0.,0.18),(0.26,0.10)]); }
        IconKind::Wheat => { b.l(0.,0.40,0.,-0.36);b.p(&[(0.,-0.36),(-0.16,-0.22),(0.,-0.14)]);b.p(&[(0.,-0.36),(0.16,-0.22),(0.,-0.14)]);b.p(&[(0.,-0.14),(-0.18,0.),(0.,0.08)]);b.p(&[(0.,-0.14),(0.18,0.),(0.,0.08)]);b.p(&[(0.,0.08),(-0.16,0.20),(0.,0.28)]);b.p(&[(0.,0.08),(0.16,0.20),(0.,0.28)]); }
        IconKind::Vine => { b.p(&[(-0.30,0.40),(-0.10,0.10),(0.14,-0.12),(0.05,-0.38)]);b.c(-0.22,0.16,0.11);b.c(0.18,0.02,0.11);b.c(-0.02,-0.26,0.10);b.d(0.24,-0.28,0.04);b.d(0.32,-0.18,0.04);b.d(0.22,-0.10,0.04); }
        IconKind::Herb => { b.p(&[(0.,0.40),(-0.05,0.05),(-0.22,-0.28)]);b.p(&[(0.,0.40),(0.,0.),(0.,-0.38)]);b.p(&[(0.,0.40),(0.06,0.05),(0.24,-0.26)]);b.c(-0.24,-0.30,0.07);b.c(0.,-0.40,0.07);b.c(0.26,-0.28,0.07); }
        IconKind::Reed => { b.l(-0.22,0.38,-0.26,-0.30);b.l(0.,0.38,0.,-0.40);b.l(0.22,0.38,0.26,-0.28);b.c(-0.27,-0.34,0.06);b.c(0.,-0.42,0.06);b.c(0.27,-0.32,0.06);b.arc(0.,0.40,0.38,3.4,6.0); }
        IconKind::Boulder => { b.p(&[(-0.38,0.32),(-0.34,-0.08),(-0.10,-0.30),(0.22,-0.24),(0.38,0.05),(0.32,0.32)]);b.p(&[(-0.10,-0.30),(-0.02,-0.02),(0.16,0.10)]);b.l(-0.42,0.36,0.42,0.36); }
        IconKind::WaterfallPool => { b.arc(0.,0.12,0.38,0.,6.28);b.p(&[(-0.24,0.12),(-0.12,0.04),(0.,0.12),(0.12,0.04),(0.24,0.12)]);b.p(&[(-0.16,0.26),(-0.05,0.19),(0.06,0.26),(0.16,0.19)]); }
        IconKind::Wyvern => {
            // Pass 32: unmistakably two-legged — beaked head,
            // one great bat wing, small body, two dangling
            // legs and a long barbed tail (was a triangle).
            b.p(&[(0.30,-0.34),(0.46,-0.26),(0.32,-0.18),(0.20,-0.20)]); // beak/head
            b.p(&[(0.20,-0.20),(0.10,-0.02),(0.14,0.16)]); // neck/chest
            b.p(&[(0.10,-0.10),(-0.12,-0.40),(-0.44,-0.44),(-0.30,-0.16),(-0.40,-0.06),(-0.16,0.02),(-0.24,0.16),(0.02,0.10)]); // wing scallops
            b.p(&[(0.10,-0.10),(-0.20,-0.24),(-0.44,-0.44)]); // wing arm
            b.p(&[(-0.20,-0.24),(-0.16,-0.10)]); // wing claw (arms are wings)
            b.p(&[(0.14,0.16),(0.02,0.30),(0.10,0.42)]); // leg 1
            b.p(&[(0.02,0.14),(-0.08,0.28),(-0.02,0.42)]); // leg 2
            b.p(&[(0.10,0.42),(0.18,0.46)]); b.p(&[(-0.02,0.42),(0.06,0.46)]);
            b.p(&[(0.02,0.10),(-0.22,0.28),(-0.42,0.34)]); // tail
            b.p(&[(-0.42,0.34),(-0.48,0.22),(-0.34,0.26),(-0.36,0.42),(-0.42,0.34)]); // barb
            b.d(0.28,-0.26,0.032);
        }
        IconKind::Griffin => {
            // Pass 32: eagle head with hooked beak and ear
            // tuft, layered feather wing, lion body, front
            // talons, hind paws, tufted tail.
            b.p(&[(0.18,-0.38),(0.34,-0.34),(0.30,-0.22),(0.44,-0.16),(0.30,-0.10),(0.22,-0.16)]); // head+beak
            b.p(&[(0.18,-0.38),(0.12,-0.48),(0.24,-0.42)]); // ear tuft
            b.p(&[(0.22,-0.16),(0.16,0.02),(0.20,0.20)]); // chest
            b.p(&[(0.08,-0.14),(-0.18,-0.42),(-0.44,-0.40),(-0.28,-0.18),(-0.40,-0.10),(-0.18,0.00),(-0.28,0.10),(-0.02,0.08)]); // wing
            b.p(&[(0.20,0.20),(0.24,0.40)]); b.p(&[(0.08,0.18),(0.06,0.40)]); // front legs
            b.p(&[(0.24,0.40),(0.32,0.44)]); b.p(&[(0.06,0.40),(0.14,0.44)]); // talons
            b.p(&[(-0.02,0.08),(-0.20,0.14),(-0.24,0.40)]); // hind leg
            b.p(&[(-0.24,0.40),(-0.14,0.42)]); b.p(&[(-0.10,0.14),(-0.14,0.40)]); // 4 legs
            b.arc(-0.16,-0.16,0.16,3.6,5.6); b.arc(-0.08,-0.08,0.14,3.6,5.6); // feathers
            b.p(&[(-0.20,0.14),(-0.40,0.02),(-0.44,-0.16)]); // tail
            b.p(&[(-0.44,-0.16),(-0.50,-0.28),(-0.36,-0.26),(-0.38,-0.12)]); // tuft
            b.d(0.27,-0.28,0.032);
        }
        IconKind::Unicorn => { b.p(&[(-0.30,0.42),(-0.22,-0.02),(-0.02,-0.30),(0.10,-0.42),(0.16,-0.24),(0.40,-0.06),(0.34,0.12),(0.08,0.10),(0.02,0.42)]);b.l(0.14,-0.28,0.34,-0.48);b.d(0.10,-0.16,0.03);b.p(&[(-0.22,-0.02),(-0.38,-0.20),(-0.30,0.10)]); }
        IconKind::Wolf => { b.p(&[(-0.36,0.34),(-0.30,-0.08),(-0.38,-0.34),(-0.16,-0.22),(-0.02,-0.40),(0.08,-0.20),(0.36,-0.08),(0.42,0.08),(0.18,0.16),(0.10,0.34)]);b.d(0.02,-0.10,0.035);b.p(&[(0.18,0.16),(0.28,0.30)]); }
        IconKind::Bear => { b.c(-0.18,-0.26,0.09);b.c(0.18,-0.26,0.09);b.arc(0.,-0.08,0.28,0.,6.28);b.c(0.,0.08,0.13);b.d(-0.10,-0.14,0.03);b.d(0.10,-0.14,0.03);b.d(0.,0.04,0.04); }
        IconKind::Stag => { b.p(&[(-0.14,0.38),(-0.14,-0.02),(0.,-0.18),(0.14,-0.02),(0.14,0.38)]);b.p(&[(-0.08,-0.14),(-0.30,-0.34),(-0.36,-0.18)]);b.p(&[(-0.18,-0.24),(-0.34,-0.28)]);b.p(&[(0.08,-0.14),(0.30,-0.34),(0.36,-0.18)]);b.p(&[(0.18,-0.24),(0.34,-0.28)]);b.d(-0.06,0.02,0.03);b.d(0.06,0.02,0.03); }
        IconKind::Boar => { b.arc(-0.02,0.02,0.30,0.,6.28);b.c(0.30,0.10,0.12);b.p(&[(0.22,0.18),(0.34,0.34),(0.40,0.18)]);b.d(0.10,-0.08,0.03);b.p(&[(-0.20,-0.24),(-0.10,-0.38),(0.02,-0.26)]); }
        IconKind::Eagle => { b.p(&[(0.,-0.30),(-0.42,-0.38),(-0.28,-0.08),(-0.08,-0.14)]);b.p(&[(0.,-0.30),(0.42,-0.38),(0.28,-0.08),(0.08,-0.14)]);b.p(&[(-0.08,-0.14),(0.,0.20),(0.08,-0.14)]);b.p(&[(0.,0.20),(-0.14,0.38),(0.,0.32),(0.14,0.38)]);b.c(0.,-0.32,0.08); }
        IconKind::Owl => { b.arc(0.,0.,0.30,0.,6.28);b.c(-0.12,-0.10,0.09);b.c(0.12,-0.10,0.09);b.d(-0.12,-0.10,0.03);b.d(0.12,-0.10,0.03);b.p(&[(-0.05,0.04),(0.,0.12),(0.05,0.04)]);b.p(&[(-0.24,-0.24),(-0.30,-0.40)]);b.p(&[(0.24,-0.24),(0.30,-0.40)]); }
        IconKind::Serpent => { b.p(&[(-0.38,0.32),(-0.10,0.12),(0.16,0.26),(0.10,-0.02),(-0.14,-0.14),(0.08,-0.30),(0.30,-0.34)]);b.c(0.34,-0.34,0.08);b.l(0.40,-0.34,0.48,-0.38);b.d(0.32,-0.36,0.025); }
        IconKind::Kraken => { b.arc(0.,-0.16,0.24,3.14,6.28);b.l(-0.24,-0.16,0.24,-0.16);b.p(&[(-0.20,-0.16),(-0.34,0.08),(-0.20,0.28)]);b.p(&[(-0.07,-0.16),(-0.12,0.12),(0.,0.34)]);b.p(&[(0.07,-0.16),(0.12,0.12),(0.,0.34)]);b.p(&[(0.20,-0.16),(0.34,0.08),(0.20,0.28)]);b.d(-0.09,-0.24,0.03);b.d(0.09,-0.24,0.03); }
        IconKind::Spider => { b.c(0.,0.08,0.16);b.c(0.,-0.16,0.10);b.p(&[(-0.12,-0.02),(-0.36,-0.26)]);b.p(&[(-0.15,0.08),(-0.42,0.02)]);b.p(&[(-0.12,0.20),(-0.36,0.38)]);b.p(&[(0.12,-0.02),(0.36,-0.26)]);b.p(&[(0.15,0.08),(0.42,0.02)]);b.p(&[(0.12,0.20),(0.36,0.38)]); }
        IconKind::Bat => { b.c(0.,-0.05,0.11);b.p(&[(-0.08,-0.10),(-0.42,-0.30),(-0.34,-0.02),(-0.22,-0.12),(-0.14,0.08),(-0.05,0.02)]);b.p(&[(0.08,-0.10),(0.42,-0.30),(0.34,-0.02),(0.22,-0.12),(0.14,0.08),(0.05,0.02)]);b.p(&[(-0.05,-0.14),(-0.08,-0.28)]);b.p(&[(0.05,-0.14),(0.08,-0.28)]); }
        IconKind::Horse => { b.p(&[(-0.30,0.42),(-0.22,-0.02),(-0.02,-0.30),(0.10,-0.42),(0.16,-0.24),(0.40,-0.06),(0.34,0.12),(0.08,0.10),(0.02,0.42)]);b.d(0.10,-0.16,0.03);b.p(&[(-0.22,-0.02),(-0.38,-0.20),(-0.30,0.10)]); }
        IconKind::Fish => { b.p(&[(-0.40,0.),(-0.12,-0.22),(0.20,-0.18),(0.38,0.),(0.20,0.18),(-0.12,0.22),(-0.40,0.)]);b.p(&[(-0.40,0.),(-0.48,-0.20)]);b.p(&[(-0.40,0.),(-0.48,0.20)]);b.d(0.24,-0.04,0.035);b.arc(-0.02,0.,0.16,4.2,5.6); }
        IconKind::Rune => { b.p(&[(-0.24,0.40),(-0.28,-0.20),(0.,-0.40),(0.28,-0.20),(0.24,0.40)]);b.l(0.,-0.24,0.,0.24);b.l(0.,-0.12,0.16,-0.24);b.l(0.,0.02,0.16,-0.10); }
        IconKind::Portal => { b.arc(0.,0.,0.36,0.,6.28);b.arc(0.,0.,0.24,0.,6.28);b.p(&[(0.,-0.24),(0.10,0.),(0.,0.24),(-0.10,0.),(0.,-0.24)]);b.d(0.,0.,0.04); }
        IconKind::Potion => { b.rect(-0.08,-0.40,0.16,0.12);b.p(&[(-0.08,-0.28),(-0.24,-0.02),(-0.20,0.30),(0.,0.40),(0.20,0.30),(0.24,-0.02),(0.08,-0.28)]);b.arc(0.,0.14,0.18,3.5,5.9);b.d(-0.06,0.18,0.035);b.d(0.08,0.26,0.03); }
        IconKind::Wand => { b.l(-0.34,0.38,0.22,-0.18);b.p(&[(0.22,-0.42),(0.28,-0.26),(0.44,-0.24),(0.32,-0.14),(0.36,0.02),(0.22,-0.08),(0.08,0.02),(0.12,-0.14),(0.,-0.24),(0.16,-0.26),(0.22,-0.42)]); }
        IconKind::Staff => { b.l(-0.18,0.42,0.10,-0.24);b.c(0.16,-0.32,0.13);b.d(0.16,-0.32,0.04);b.p(&[(0.04,-0.20),(-0.06,-0.08)]); }
        IconKind::CrystalBall => { b.c(0.,-0.10,0.28);b.p(&[(-0.16,0.14),(-0.24,0.34),(0.24,0.34),(0.16,0.14)]);b.l(-0.30,0.40,0.30,0.40);b.arc(-0.08,-0.18,0.12,3.6,5.2); }
        IconKind::Spellbook => { b.p(&[(-0.38,-0.28),(-0.12,-0.36),(0.,-0.26),(0.12,-0.36),(0.38,-0.28),(0.38,0.32),(0.12,0.24),(0.,0.34),(-0.12,0.24),(-0.38,0.32),(-0.38,-0.28)]);b.l(0.,-0.26,0.,0.34);b.c(-0.19,0.,0.09);b.p(&[(0.19,-0.10),(0.22,0.),(0.19,0.10),(0.16,0.),(0.19,-0.10)]); }
        IconKind::Flame => { b.p(&[(0.,-0.42),(0.22,-0.12),(0.30,0.14),(0.14,0.36),(-0.14,0.36),(-0.30,0.14),(-0.18,-0.10),(-0.04,-0.02),(0.,-0.42)]);b.p(&[(0.,-0.08),(0.12,0.12),(0.05,0.28),(-0.08,0.24),(-0.08,0.05),(0.,-0.08)]); }
        IconKind::Frost => { b.l(0.,-0.42,0.,0.42);b.l(-0.36,-0.21,0.36,0.21);b.l(-0.36,0.21,0.36,-0.21);b.p(&[(0.,-0.42),(-0.10,-0.30)]);b.p(&[(0.,-0.42),(0.10,-0.30)]);b.p(&[(0.,0.42),(-0.10,0.30)]);b.p(&[(0.,0.42),(0.10,0.30)]); }
        IconKind::Lightning => { b.p(&[(0.10,-0.44),(-0.22,0.06),(0.02,0.06),(-0.14,0.44),(0.30,-0.10),(0.04,-0.10),(0.10,-0.44)]); }
        IconKind::Moon => { b.arc(0.,0.,0.36,1.2,5.1);b.arc(0.16,0.,0.30,1.7,4.6);b.d(0.28,-0.28,0.035); }
        IconKind::StarMagic => { b.p(&[(0.,-0.44),(0.10,-0.12),(0.42,-0.12),(0.16,0.08),(0.26,0.40),(0.,0.20),(-0.26,0.40),(-0.16,0.08),(-0.42,-0.12),(-0.10,-0.12),(0.,-0.44)]); }
        IconKind::Key => { b.c(-0.24,-0.16,0.16);b.l(-0.12,-0.04,0.34,0.34);b.l(0.20,0.20,0.34,0.08);b.l(0.30,0.30,0.42,0.18); }
        IconKind::Chest => { b.rect(-0.38,-0.08,0.76,0.42);b.arc(0.,-0.08,0.38,3.14,6.28);b.l(-0.38,-0.08,0.38,-0.08);b.rect(-0.07,-0.14,0.14,0.20);b.d(0.,-0.02,0.035); }
        IconKind::Coin => { b.c(-0.12,0.08,0.26);b.c(0.16,-0.14,0.22);b.p(&[(-0.12,-0.08),(-0.12,0.24)]);b.arc(-0.12,0.02,0.11,4.0,6.0); }
        IconKind::Gem => { b.p(&[(-0.34,-0.20),(-0.14,-0.38),(0.14,-0.38),(0.34,-0.20),(0.,0.40),(-0.34,-0.20)]);b.l(-0.34,-0.20,0.34,-0.20);b.l(-0.14,-0.38,0.,0.40);b.l(0.14,-0.38,0.,0.40); }
        IconKind::Crown => { b.p(&[(-0.40,0.30),(-0.40,-0.18),(-0.18,0.02),(0.,-0.34),(0.18,0.02),(0.40,-0.18),(0.40,0.30)]);b.l(-0.40,0.30,0.40,0.30);b.d(-0.20,0.16,0.04);b.d(0.,0.16,0.04);b.d(0.20,0.16,0.04); }
        IconKind::Ring => { b.c(0.,0.14,0.24);b.p(&[(-0.14,-0.16),(0.,-0.40),(0.14,-0.16),(0.,-0.04),(-0.14,-0.16)]); }
        IconKind::Amulet => { b.arc(0.,-0.18,0.30,3.4,6.0);b.c(0.,0.16,0.20);b.d(0.,0.16,0.06); }
        IconKind::TreasureMap => { b.p(&[(-0.40,-0.30),(-0.14,-0.20),(0.12,-0.32),(0.40,-0.22),(0.40,0.30),(0.12,0.20),(-0.14,0.32),(-0.40,0.22),(-0.40,-0.30)]);b.l(-0.14,-0.20,-0.14,0.32);b.l(0.12,-0.32,0.12,0.20);b.l(0.18,-0.02,0.32,0.12);b.l(0.32,-0.02,0.18,0.12); }
        IconKind::Lantern => { b.arc(0.,-0.30,0.12,3.14,6.28);b.rect(-0.20,-0.22,0.40,0.52);b.l(-0.20,-0.06,0.20,-0.06);b.l(-0.20,0.14,0.20,0.14);b.c(0.,0.04,0.08);b.l(-0.14,0.36,0.14,0.36); }
        IconKind::Rope => { b.arc(0.,0.,0.34,0.,6.28);b.arc(0.,0.,0.22,0.,6.28);b.arc(0.,0.,0.10,0.,6.28);b.p(&[(0.30,0.18),(0.42,0.38)]); }
        IconKind::Backpack => { b.p(&[(-0.28,0.40),(-0.28,-0.12),(-0.12,-0.34),(0.12,-0.34),(0.28,-0.12),(0.28,0.40)]);b.rect(-0.18,0.08,0.36,0.24);b.arc(0.,-0.30,0.12,3.14,6.28); }
        IconKind::Scroll => { b.rect(-0.26,-0.32,0.52,0.64);b.c(-0.26,-0.32,0.09);b.c(0.26,0.32,0.09);b.l(-0.14,-0.12,0.14,-0.12);b.l(-0.14,0.04,0.14,0.04);b.l(-0.14,0.20,0.06,0.20); }
        IconKind::Hourglass => { b.l(-0.28,-0.40,0.28,-0.40);b.l(-0.28,0.40,0.28,0.40);b.p(&[(-0.20,-0.40),(0.20,-0.40),(0.,0.),(-0.20,0.40),(0.20,0.40)]);b.p(&[(-0.12,0.28),(0.,0.12),(0.12,0.28)]); }
        IconKind::Sword => { b.p(&[(0.34,-0.42),(0.38,-0.10),(-0.08,0.30),(-0.18,0.20),(0.22,-0.28),(0.34,-0.42)]);b.l(-0.22,0.10,-0.02,0.30);b.l(-0.14,0.24,-0.34,0.42);b.d(-0.36,0.44,0.04); }
        IconKind::Axe => { b.l(-0.30,0.42,0.18,-0.24);b.p(&[(0.02,-0.38),(0.38,-0.34),(0.42,-0.02),(0.14,0.10),(0.10,-0.16),(0.02,-0.38)]); }
        IconKind::Bow => { b.arc(0.30,0.0,0.42,2.35,3.95);b.l(-0.02,-0.36,-0.02,0.36);b.l(-0.02,0.0,0.42,0.0);b.p(&[(0.42,0.0),(0.28,-0.08)]);b.p(&[(0.42,0.0),(0.28,0.08)]); }
        IconKind::Spear => { b.l(-0.34,0.42,0.20,-0.20);b.p(&[(0.20,-0.20),(0.38,-0.42),(0.36,-0.12),(0.20,-0.20)]); }
        IconKind::Dagger => { b.p(&[(0.30,-0.40),(0.32,-0.08),(-0.04,0.24),(-0.14,0.14),(0.16,-0.28),(0.30,-0.40)]);b.l(-0.18,0.06,-0.02,0.22);b.l(-0.10,0.18,-0.28,0.36); }
        IconKind::Mace => { b.l(-0.34,0.42,0.08,-0.08);b.c(0.20,-0.20,0.18);b.l(0.20,-0.44,0.20,-0.36);b.l(0.42,-0.20,0.34,-0.20);b.l(0.36,-0.36,0.28,-0.28);b.l(0.04,-0.36,0.12,-0.28); }
        IconKind::Shield => { b.p(&[(-0.32,-0.36),(0.32,-0.36),(0.32,0.02),(0.,0.42),(-0.32,0.02),(-0.32,-0.36)]);b.l(0.,-0.36,0.,0.42);b.l(-0.32,-0.08,0.32,-0.08); }
        IconKind::Helmet => { b.arc(0.,0.02,0.32,3.14,6.28);b.l(-0.32,0.02,0.32,0.02);b.l(-0.32,0.02,-0.26,0.36);b.l(0.32,0.02,0.26,0.36);b.l(0.,-0.30,0.,0.30);b.p(&[(-0.10,-0.34),(0.,-0.46),(0.10,-0.34)]); }
        IconKind::Armour => { b.p(&[(-0.18,-0.36),(0.18,-0.36),(0.34,-0.14),(0.26,0.36),(-0.26,0.36),(-0.34,-0.14),(-0.18,-0.36)]);b.arc(0.,-0.34,0.14,0.2,2.9);b.l(-0.26,-0.02,0.26,-0.02);b.l(-0.26,0.18,0.26,0.18); }
        IconKind::Crossbow => { b.l(0.,-0.38,0.,0.42);b.arc(0.,-0.18,0.38,3.6,5.8);b.l(-0.34,-0.30,0.,-0.08);b.l(0.34,-0.30,0.,-0.08);b.p(&[(0.,-0.44),(-0.06,-0.30),(0.,-0.34),(0.06,-0.30),(0.,-0.44)]); }
        IconKind::Warhammer => { b.l(-0.32,0.42,0.14,-0.14);b.rect(-0.02,-0.40,0.42,0.24);b.l(0.38,-0.40,0.46,-0.28);b.l(0.38,-0.16,0.46,-0.28); }
        IconKind::Gauntlet => { b.p(&[(-0.20,0.40),(-0.20,-0.10),(-0.08,-0.34),(0.04,-0.12),(0.12,-0.38),(0.20,-0.10),(0.30,-0.30),(0.34,0.05),(0.24,0.40)]);b.l(-0.20,0.18,0.28,0.18); }
        IconKind::Boat => { b.p(&[(-0.42,0.12),(-0.26,0.34),(0.28,0.34),(0.42,0.12)]);b.l(0.,0.12,0.,-0.36);b.p(&[(0.,-0.36),(0.28,-0.02),(0.,-0.02)]);b.arc(0.,0.42,0.34,3.5,5.9); }
        IconKind::Cart => { b.rect(-0.36,-0.18,0.56,0.30);b.c(-0.20,0.28,0.13);b.c(0.16,0.28,0.13);b.l(0.20,-0.04,0.44,-0.20);b.l(-0.36,-0.18,-0.20,0.12);b.l(0.20,-0.18,0.04,0.12); }
        IconKind::Wagon => { b.arc(-0.02,-0.08,0.34,3.14,6.28);b.l(-0.36,-0.08,0.32,-0.08);b.c(-0.24,0.28,0.12);b.c(0.20,0.28,0.12);b.l(0.32,-0.02,0.46,-0.16); }
        IconKind::Signpost => { b.l(0.,-0.42,0.,0.42);b.p(&[(-0.04,-0.34),(0.30,-0.34),(0.42,-0.24),(0.30,-0.14),(-0.04,-0.14)]);b.p(&[(0.04,-0.02),(-0.30,-0.02),(-0.42,0.08),(-0.30,0.18),(0.04,0.18)]); }
        IconKind::Tent => { b.p(&[(-0.44,0.36),(0.,-0.36),(0.44,0.36)]);b.p(&[(-0.16,0.36),(0.,-0.02),(0.16,0.36)]);b.l(0.,-0.36,0.,-0.46);b.p(&[(0.,-0.46),(0.16,-0.40),(0.,-0.34)]); }
        IconKind::Campfire => { b.p(&[(0.,-0.38),(0.18,-0.10),(0.10,0.14),(-0.12,0.14),(-0.18,-0.08),(0.,-0.38)]);b.l(-0.36,0.34,0.36,0.20);b.l(-0.36,0.20,0.36,0.34); }
        IconKind::Sail => { b.l(-0.05,0.40,-0.05,-0.42);b.p(&[(-0.05,-0.42),(0.38,0.18),(-0.05,0.18)]);b.p(&[(-0.05,-0.30),(-0.36,0.18),(-0.05,0.18)]);b.p(&[(-0.42,0.30),(0.42,0.30),(0.28,0.42),(-0.28,0.42)]); }
        IconKind::Raft => { b.l(-0.42,0.18,0.42,0.18);b.l(-0.42,0.30,0.42,0.30);b.l(-0.28,0.18,-0.28,0.30);b.l(0.,0.18,0.,0.30);b.l(0.28,0.18,0.28,0.30);b.l(0.05,0.18,0.05,-0.34);b.p(&[(0.05,-0.34),(0.30,-0.02),(0.05,-0.02)]); }
        IconKind::Carriage => { b.rect(-0.34,-0.30,0.58,0.42);b.c(-0.20,0.28,0.12);b.c(0.16,0.28,0.12);b.l(0.24,-0.10,0.44,-0.22);b.rect(-0.22,-0.20,0.20,0.20); }
        IconKind::Road => { b.p(&[(-0.14,0.42),(-0.05,-0.42)]);b.p(&[(0.14,0.42),(0.05,-0.42)]);b.l(0.,0.34,0.,0.20);b.l(0.,0.08,0.,-0.06);b.l(0.,-0.18,0.,-0.32);b.l(-0.42,0.42,0.42,0.42); }
        IconKind::Gold => { b.c(-0.14,0.10,0.24);b.c(0.16,-0.12,0.20);b.d(-0.14,0.10,0.05);b.d(0.16,-0.12,0.04); }
        IconKind::Iron => { b.p(&[(-0.34,0.24),(-0.20,-0.12),(0.20,-0.12),(0.34,0.24)]);b.l(-0.34,0.24,0.34,0.24);b.p(&[(-0.20,-0.12),(-0.34,-0.30),(0.06,-0.30),(0.20,-0.12)]); }
        IconKind::Wood => { b.c(-0.20,0.12,0.18);b.c(0.18,0.12,0.18);b.c(0.,-0.16,0.18);b.c(-0.20,0.12,0.07);b.c(0.18,0.12,0.07);b.c(0.,-0.16,0.07); }
        IconKind::Stone => { b.p(&[(-0.38,0.28),(-0.30,-0.16),(0.02,-0.34),(0.34,-0.10),(0.38,0.28)]);b.p(&[(-0.30,-0.16),(-0.04,0.02),(0.20,0.28)]);b.p(&[(0.02,-0.34),(0.08,-0.02),(0.34,-0.10)]); }
        IconKind::Coal => { b.p(&[(-0.34,0.30),(-0.36,-0.08),(-0.08,-0.30),(0.24,-0.22),(0.38,0.12),(0.24,0.34)]);b.d(-0.08,0.,0.05);b.d(0.16,0.14,0.04); }
        IconKind::Salt => { b.p(&[(-0.40,0.36),(-0.14,-0.28),(0.,-0.40),(0.18,-0.24),(0.40,0.36)]);b.d(-0.10,0.10,0.03);b.d(0.10,0.18,0.03);b.d(0.,-0.08,0.03); }
        IconKind::Grain => { b.p(&[(-0.24,0.40),(-0.30,0.02),(-0.12,-0.22),(0.12,-0.22),(0.30,0.02),(0.24,0.40)]);b.l(-0.14,-0.22,0.14,-0.22);b.p(&[(0.,-0.22),(0.,-0.42)]);b.p(&[(0.,-0.42),(-0.14,-0.30)]);b.p(&[(0.,-0.42),(0.14,-0.30)]); }
        IconKind::Wool => { b.arc(-0.14,0.02,0.22,0.,6.28);b.arc(0.14,0.02,0.22,0.,6.28);b.arc(0.,-0.18,0.22,0.,6.28);b.d(-0.22,-0.06,0.03);b.d(0.18,0.12,0.03); }
        IconKind::Wine => { b.p(&[(-0.24,-0.38),(0.24,-0.38),(0.32,0.),(0.24,0.38),(-0.24,0.38),(-0.32,0.),(-0.24,-0.38)]);b.l(-0.28,-0.16,0.28,-0.16);b.l(-0.28,0.16,0.28,0.16);b.d(0.,0.,0.04); }
        IconKind::Honey => { b.p(&[(-0.22,-0.24),(0.22,-0.24),(0.30,0.10),(0.16,0.38),(-0.16,0.38),(-0.30,0.10),(-0.22,-0.24)]);b.rect(-0.16,-0.38,0.32,0.14);b.p(&[(-0.14,-0.02),(-0.05,0.08),(0.05,-0.02),(0.14,0.08)]); }
        IconKind::Crystal => { b.p(&[(-0.18,0.40),(-0.24,-0.18),(0.,-0.42),(0.24,-0.18),(0.18,0.40)]);b.l(0.,-0.42,0.,0.40);b.l(-0.24,-0.18,0.24,-0.18);b.p(&[(0.18,0.40),(0.34,0.02),(0.44,0.40)]); }
        IconKind::Pearl => { b.arc(0.,0.08,0.36,3.14,6.28);b.l(-0.36,0.08,0.36,0.08);b.c(0.,0.20,0.13);b.p(&[(-0.36,0.08),(-0.20,-0.24)]);b.p(&[(0.36,0.08),(0.20,-0.24)]);b.p(&[(0.,0.08),(0.,-0.28)]); }
        IconKind::Sun => { b.c(0.,0.,0.20);b.l(0.,-0.44,0.,-0.30);b.l(0.,0.30,0.,0.44);b.l(-0.44,0.,-0.30,0.);b.l(0.30,0.,0.44,0.);b.l(-0.32,-0.32,-0.22,-0.22);b.l(0.32,-0.32,0.22,-0.22);b.l(-0.32,0.32,-0.22,0.22);b.l(0.32,0.32,0.22,0.22); }
        IconKind::Skull => { b.arc(0.,-0.08,0.30,0.,6.28);b.rect(-0.16,0.14,0.32,0.22);b.c(-0.12,-0.08,0.08);b.c(0.12,-0.08,0.08);b.p(&[(0.,0.04),(-0.05,0.16),(0.05,0.16)]);b.l(-0.08,0.24,-0.08,0.36);b.l(0.08,0.24,0.08,0.36); }
        IconKind::Eye => { b.p(&[(-0.44,0.),(-0.16,-0.24),(0.16,-0.24),(0.44,0.),(0.16,0.24),(-0.16,0.24),(-0.44,0.)]);b.c(0.,0.,0.13);b.d(0.,0.,0.05); }
        IconKind::Hand => { b.p(&[(-0.18,0.42),(-0.20,-0.05),(-0.30,-0.28),(-0.16,-0.34),(-0.10,-0.10),(-0.06,-0.42),(0.04,-0.42),(0.06,-0.12),(0.12,-0.38),(0.22,-0.34),(0.20,-0.05),(0.34,-0.20),(0.38,0.02),(0.24,0.42)]); }
        IconKind::Heart => { b.p(&[(0.,0.40),(-0.36,0.02),(-0.34,-0.24),(-0.14,-0.36),(0.,-0.18),(0.14,-0.36),(0.34,-0.24),(0.36,0.02),(0.,0.40)]); }
        IconKind::Leaf => { b.p(&[(-0.34,0.34),(-0.30,-0.10),(0.,-0.38),(0.36,-0.36),(0.34,0.02),(0.02,0.30),(-0.34,0.34)]);b.p(&[(-0.34,0.34),(0.20,-0.22)]); }
        IconKind::Wave => { b.p(&[(-0.44,0.10),(-0.28,-0.12),(-0.10,0.10),(0.08,-0.12),(0.26,0.10),(0.44,-0.08)]);b.p(&[(-0.44,0.32),(-0.28,0.12),(-0.10,0.32),(0.08,0.12),(0.26,0.32),(0.44,0.14)]); }
        IconKind::Banner => { b.l(-0.28,-0.44,-0.28,0.44);b.p(&[(-0.28,-0.40),(0.36,-0.32),(0.22,-0.12),(0.36,0.08),(-0.28,0.14)]);b.c(-0.02,-0.14,0.09); }
        IconKind::Crest => { b.p(&[(-0.30,-0.38),(0.30,-0.38),(0.30,0.02),(0.,0.42),(-0.30,0.02),(-0.30,-0.38)]);b.p(&[(-0.18,-0.20),(0.,-0.30),(0.18,-0.20),(0.,0.18),(-0.18,-0.20)]); }
        IconKind::Keyhole => { b.c(0.,-0.14,0.16);b.p(&[(-0.08,-0.02),(-0.14,0.36),(0.14,0.36),(0.08,-0.02)]); }
        IconKind::CompassStar => { b.p(&[(0.,-0.46),(0.08,-0.08),(0.46,0.),(0.08,0.08),(0.,0.46),(-0.08,0.08),(-0.46,0.),(-0.08,-0.08),(0.,-0.46)]);b.d(0.,0.,0.04); }
        _ => return None,
    }
    Some((b.segs, b.discs))
}

fn hash01(seed: u64) -> f64 {
    let mut z = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

/// Subdivide a segment into inked sub-segments with a small
/// deterministic perpendicular wobble (ends stay exact so glyph
/// corners meet). `seed` varies per icon instance.
pub fn wobble(a: (f64, f64), b: (f64, f64), seed: u64)
    -> Vec<((f64, f64), (f64, f64))>
{
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 0.12 { return vec![(a, b)]; }
    let n = ((len / 0.16).ceil() as usize).clamp(2, 6);
    let (px, py) = (-dy / len, dx / len);
    let mut pts = vec![a];
    for i in 1..n {
        let t = i as f64 / n as f64;
        let off = (hash01(seed ^ (i as u64).wrapping_mul(0x51_7c_c1_b7)) - 0.5)
            * 0.045 * (std::f64::consts::PI * t).sin();
        pts.push((a.0 + dx * t + px * off, a.1 + dy * t + py * off));
    }
    pts.push(b);
    pts.windows(2).map(|w| (w[0], w[1])).collect()
}

/// Draw an icon into a raster image. `size` = icon box px,
/// `hand` = wobbled ink strokes (else ruled lines).
pub fn draw_icon(img: &mut RgbImage, kind: IconKind, cx: f64, cy: f64,
                 size: f64, ink: [u8; 3], hand: bool, seed: u64) {
    let (segs, discs) = glyph(kind);
    draw_glyph(img, &segs, &discs, cx, cy, size, ink, hand, seed);
}

pub fn draw_glyph(img: &mut RgbImage,
                  segs: &[((f64, f64), (f64, f64))],
                  discs: &[((f64, f64), f64)],
                  cx: f64, cy: f64, size: f64, ink: [u8; 3],
                  hand: bool, seed: u64) {
    let width = (size * 0.055).clamp(0.8, 3.2);
    for (i, (a, b)) in segs.iter().enumerate() {
        let pieces = if hand {
            wobble(*a, *b, seed ^ (i as u64).wrapping_mul(0x9E37))
        } else { vec![(*a, *b)] };
        for (p, q) in pieces {
            line_w(img, (cx + p.0 * size, cy + p.1 * size),
                   (cx + q.0 * size, cy + q.1 * size), ink, width);
        }
    }
    for (c, rad) in discs {
        disc(img, cx + c.0 * size, cy + c.1 * size, rad * size, ink);
    }
}

/// Which icon a burg gets in hand-drawn mode. Coastal towns read
/// as ports; group decides the rest.
pub fn burg_icon(map: &MapData, burg: &crate::map::Burg) -> IconKind {
    if burg.capital { return IconKind::Castle; }
    match burg.group.as_str() {
        "fort" => IconKind::Tower,
        "monastery" => IconKind::Monastery,
        "village" | "hamlet" => IconKind::Village,
        _ => {
            let coastal = map.cells.get(burg.cell).map(|c| {
                c.neighbors.iter().any(|&n| !map.cells[n].is_land())
            }).unwrap_or(false);
            if coastal { IconKind::Port } else { IconKind::Town }
        }
    }
}

/// Contact sheet: every icon large + at map size, parchment,
/// labelled, with a scale bar (pass 24: scale everywhere).
pub fn contact_sheet(map_name: &str, width_km: f64, height_km: f64) -> RgbImage {
    contact_sheet_filtered(map_name, width_km, height_km, None)
}
pub fn contact_sheet_category(map_name: &str, width_km: f64, height_km: f64,
                              category: &str) -> RgbImage {
    contact_sheet_filtered(map_name, width_km, height_km, Some(category))
}
fn contact_sheet_filtered(map_name: &str, width_km: f64, height_km: f64,
                          category: Option<&str>) -> RgbImage {
    let kinds: Vec<IconKind> = IconKind::ALL.into_iter()
        .filter(|k| category.is_none_or(|c| k.category() == c)).collect();
    let cols = 8u32;
    let rows = (kinds.len() as u32).div_ceil(cols);
    let (tw, th) = (220u32, 200u32);
    let mut img = RgbImage::from_pixel(cols * tw, rows * th + 90,
        Rgb([243, 236, 218]));
    for (i, kind) in kinds.iter().enumerate() {
        let (col, row) = (i as u32 % cols, i as u32 / cols);
        let (x0, y0) = (col * tw, row * th);
        for x in x0..x0 + tw {
            img.put_pixel(x, y0, Rgb([198, 186, 158]));
        }
        for y in y0..y0 + th {
            img.put_pixel(x0, y, Rgb([198, 186, 158]));
        }
        let cx = x0 as f64 + tw as f64 / 2.0;
        draw_icon(&mut img, *kind, cx - 40.0, y0 as f64 + 78.0, 105.0,
                  kind.ink(), true, i as u64 * 7919);
        draw_icon(&mut img, *kind, cx + 62.0, y0 as f64 + 78.0, 32.0,
                  kind.ink(), true, i as u64 * 104729);
        draw_icon(&mut img, *kind, cx + 62.0, y0 as f64 + 118.0, 16.0,
                  kind.ink(), true, i as u64 * 1299709);
        crate::labels::draw_scene_label_dark(&mut img, kind.name(),
            (cx, y0 as f64 + 162.0));
    }
    let by = (rows * th + 30) as f64;
    crate::labels::draw_scene_label_dark(&mut img,
        &format!("FantasyGenerator hand-drawn icons ({} original, no stock/game-icons paths copied) · {} {:.0}×{:.0} km", kinds.len(),
                 map_name, width_km, height_km),
        ((cols * tw) as f64 / 2.0, by));
    // Scale bar: 200 km at contact-sheet nominal scale.
    crate::labels::draw_scale_bar_light(&mut img, 200.0, "200 km (nominal)");
    img
}


/// One user-placed decorative icon (pass 26). FG-only layer:
/// Hubert skipped Azgaar markers, so these never enter the .map;
/// they persist in a JSON sidecar beside it and render into
/// PNG/SVG exports. Coordinates are map units; size is the icon
/// box in map units (zoom-independent, like a printed map).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedIcon {
    pub id: u32,
    pub kind: IconKind,
    pub x: f64,
    pub y: f64,
    pub size: f64,
}
impl PlacedIcon {
    pub fn clamped(mut self, width: f64, height: f64) -> Self {
        self.x = if self.x.is_finite() { self.x.clamp(0.0, width) } else { width / 2.0 };
        self.y = if self.y.is_finite() { self.y.clamp(0.0, height) } else { height / 2.0 };
        self.size = if self.size.is_finite() { self.size.clamp(8.0, 220.0) } else { 36.0 };
        self
    }
}

/// Sidecar path for a .map: `ARE.map` -> `ARE.map.fg-decor.json`
/// (appended, so it can never collide with another map's file).
pub fn sidecar_path(map_path: &std::path::Path) -> std::path::PathBuf {
    let mut s = map_path.as_os_str().to_os_string();
    s.push(".fg-decor.json");
    std::path::PathBuf::from(s)
}

pub fn decor_to_json(map_name: &str, icons: &[PlacedIcon]) -> String {
    let arr: Vec<serde_json::Value> = icons.iter().map(|i| serde_json::json!({
        "id": i.id, "kind": i.kind.slug(),
        "x": (i.x * 100.0).round() / 100.0,
        "y": (i.y * 100.0).round() / 100.0,
        "size": (i.size * 10.0).round() / 10.0,
    })).collect();
    serde_json::json!({
        "fantasyGeneratorDecor": 1,
        "map": map_name,
        "note": "FG-only decorative icons; not part of the Azgaar .map. Keep beside it.",
        "icons": arr,
    }).to_string()
}

/// Parse a sidecar. Unknown kinds are skipped (forward-compat),
/// bad JSON is an error the caller surfaces, never a bricked map.
pub fn decor_from_json(text: &str, width: f64, height: f64)
    -> Result<(Vec<PlacedIcon>, usize), String>
{
    let v: serde_json::Value = serde_json::from_str(text)
        .map_err(|e| format!("decor sidecar unparseable: {e}"))?;
    if v["fantasyGeneratorDecor"].as_u64().unwrap_or(1) > 1 {
        return Err("decor sidecar is from a newer FantasyGenerator".into());
    }
    let Some(arr) = v["icons"].as_array() else {
        return Err("decor sidecar has no icons array".into());
    };
    let mut out = Vec::new();
    let mut skipped = 0usize;
    let mut seen = std::collections::HashSet::new();
    for (n, e) in arr.iter().enumerate() {
        let Some(kind) = e["kind"].as_str().and_then(IconKind::from_slug) else {
            skipped += 1; continue;
        };
        let (Some(x), Some(y)) = (e["x"].as_f64(), e["y"].as_f64()) else {
            skipped += 1; continue;
        };
        let mut id = e["id"].as_u64().unwrap_or(0) as u32;
        if id == 0 || !seen.insert(id) {
            id = (n as u32) + 1;
            while !seen.insert(id) { id += 1; }
        }
        out.push(PlacedIcon { id, kind, x, y,
            size: e["size"].as_f64().unwrap_or(36.0) }.clamped(width, height));
    }
    Ok((out, skipped))
}

/// SVG group for one placed icon: wobbled ink paths, same glyph
/// + seed as raster/GUI so exports match the editor.
pub fn svg_icon(icon: &PlacedIcon) -> String {
    let ink = icon.kind.ink();
    let (segs, discs) = glyph(icon.kind);
    let mut o = format!(
        "<g data-decor=\"{}\" stroke=\"#{:02x}{:02x}{:02x}\" stroke-width=\"{:.2}\" fill=\"none\" stroke-linecap=\"round\">\n",
        icon.kind.slug(), ink[0], ink[1], ink[2],
        (icon.size * 0.055).clamp(0.8, 3.2));
    // Pale halo disc first (matches atlas PNG readability).
    o.push_str(&format!(
        "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{:.1}\" fill=\"#faf7ee\" fill-opacity=\"0.85\" stroke=\"none\"/>\n",
        icon.x, icon.y, icon.size * 0.52));
    for (i, (a, b)) in segs.iter().enumerate() {
        let seed = (icon.id as u64).wrapping_mul(2654435761)
            ^ (i as u64).wrapping_mul(0x9E37);
        let pieces = wobble(*a, *b, seed);
        let pts: Vec<String> = pieces.iter()
            .map(|(p, _)| format!("{:.1},{:.1}",
                icon.x + p.0 * icon.size, icon.y + p.1 * icon.size))
            .chain(pieces.last().map(|(_, q)| format!("{:.1},{:.1}",
                icon.x + q.0 * icon.size, icon.y + q.1 * icon.size)))
            .collect();
        o.push_str(&format!("<polyline points=\"{}\"/>\n", pts.join(" ")));
    }
    for (c, rad) in &discs {
        o.push_str(&format!(
            "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{:.1}\" fill=\"#{:02x}{:02x}{:02x}\" stroke=\"none\"/>\n",
            icon.x + c.0 * icon.size, icon.y + c.1 * icon.size,
            rad * icon.size, ink[0], ink[1], ink[2]));
    }
    o.push_str("</g>\n");
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn icons_all_have_glyphs_and_wobble_keeps_ends() {
        for kind in IconKind::ALL {
            let (segs, _) = glyph(kind);
            assert!(segs.len() >= 3, "{} too few segments", kind.name());
            for (a, b) in &segs {
                let pieces = wobble(*a, *b, 42);
                assert_eq!(pieces.first().unwrap().0, *a);
                assert_eq!(pieces.last().unwrap().1, *b);
            }
        }
        let sheet = contact_sheet("ARE", 1066.0, 1598.0);
        assert_eq!(sheet.width(), 1760);
    }

    #[test]
    fn decor_sidecar_round_trip_and_svg() {
        let icons = vec![
            PlacedIcon { id: 1, kind: IconKind::Dragon, x: 700.25, y: 900.5, size: 64.0 },
            PlacedIcon { id: 7, kind: IconKind::Ship, x: 120.0, y: 640.0, size: 40.0 },
        ];
        let json = decor_to_json("ARE", &icons);
        let (back, skipped) = decor_from_json(&json, 960.0, 1440.0).unwrap();
        assert_eq!(skipped, 0);
        assert_eq!(back, icons);
        // Unknown kind skipped, out-of-bounds clamped, dup ids fixed.
        let messy = r#"{"icons":[
            {"id":1,"kind":"ufo","x":1,"y":2,"size":30},
            {"id":1,"kind":"castle","x":99999,"y":-5,"size":9999},
            {"id":1,"kind":"ruin","x":10,"y":10}]}"#;
        let (parsed, skipped) = decor_from_json(messy, 960.0, 1440.0).unwrap();
        assert_eq!(skipped, 1);
        assert_eq!(parsed.len(), 2);
        assert_eq!((parsed[0].x, parsed[0].y, parsed[0].size), (960.0, 0.0, 220.0));
        assert_ne!(parsed[0].id, parsed[1].id);
        assert!(decor_from_json("not json", 960.0, 1440.0).is_err());
        assert_eq!(sidecar_path(std::path::Path::new("ARE.map"))
            .file_name().unwrap(), "ARE.map.fg-decor.json");
        let svg = svg_icon(&icons[0]);
        assert!(svg.contains("data-decor=\"dragon\"") && svg.contains("<polyline"));
        for k in IconKind::ALL { assert_eq!(IconKind::from_slug(k.slug()), Some(k)); }
        assert!(IconKind::ALL.len() >= 100, "library {}", IconKind::ALL.len());
        let mut slugs: Vec<_> = IconKind::ALL.iter().map(|k| k.slug()).collect();
        slugs.sort(); slugs.dedup();
        assert_eq!(slugs.len(), IconKind::ALL.len(), "unique slugs");
        for cat in IconKind::CATEGORIES {
            let n = IconKind::ALL.iter().filter(|k| k.category() == cat).count();
            assert!(n >= 8, "{cat} only {n}");
        }
        for k in IconKind::ALL {
            let (segs, discs) = glyph(k);
            assert!(segs.len() >= 3, "{} glyph", k.name());
            for ((x, y), _) in segs.iter().flat_map(|(a, b)| [(a, 0.0), (b, 0.0)])
                .chain(discs.iter().map(|(c, r)| (c, *r))) {
                assert!(x.abs() <= 0.65 && y.abs() <= 0.65,
                    "{} out of box {x},{y}", k.name());
            }
        }
    }
}
