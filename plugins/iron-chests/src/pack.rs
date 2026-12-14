//! Generated resource-pack assets (16×16 original art).
//!
//! Chest blockstates render the body only. A separate lid model (latch included)
//! is listed in `pumpkinslop/lids.json` for the client overlay. Lid `down` sits
//! at y=10. Body interior is a well: floor at y=9 plus 1px inward rim walls up
//! to y=10, so nothing is coplanar with the lid when closed.
//! Textures are original PumpkinSlop pixel art in the style of Iron Chests —
//! not copies of the GPL-3.0 Iron Chests PNGs.

use tech_common::chest::{Tier, UPGRADES, UpgradeFrom};
use tech_common::png::{
    chest_16, chest_bottom_16, chest_inside_16, chest_side_16, chest_top_16, upgrade_16,
};

/// One pack file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    /// Path inside the zip.
    pub path: String,
    /// File bytes.
    pub data: Vec<u8>,
}

/// All pack files.
#[must_use]
pub fn assets() -> Vec<Asset> {
    let mut out = Vec::new();
    out.push(Asset {
        path: "pack.mcmeta".into(),
        data: br#"{
  "pack": {
    "description": "Iron Chests (PumpkinSlop)",
    "min_format": [97, 1],
    "max_format": 97
  }
}
"#
        .to_vec(),
    });
    let mut lang = String::from("{\n");
    let mut first = true;
    for t in Tier::ALL {
        if !first {
            lang.push_str(",\n");
        }
        first = false;
        lang.push_str(&format!(
            "  \"block.ironchests.{0}\": \"{1}\",\n  \"item.ironchests.{0}\": \"{1}\"",
            t.path(),
            t.display()
        ));
    }
    for u in UPGRADES {
        lang.push_str(",\n");
        lang.push_str(&format!(
            "  \"item.ironchests.{}\": \"{}\"",
            u.path, u.display
        ));
    }
    lang.push_str("\n}\n");
    out.push(Asset {
        path: "assets/ironchests/lang/en_us.json".into(),
        data: lang.into_bytes(),
    });
    out.push(Asset {
        path: "assets/ironchests/pumpkinslop/tab.json".into(),
        data: br#"{"title":"Iron Chests","icon":"ironchests:iron_chest"}"#.to_vec(),
    });
    out.push(Asset {
        path: "assets/ironchests/pumpkinslop/lids.json".into(),
        data: lids_json().into_bytes(),
    });
    for t in Tier::ALL {
        let tex = format!("ironchests:block/{}", t.path());
        out.push(Asset {
            path: format!("assets/ironchests/blockstates/{}.json", t.path()),
            data: chest_blockstate(t.path()).into_bytes(),
        });
        out.push(Asset {
            path: format!("assets/ironchests/models/block/{}.json", t.path()),
            data: chest_body_model(&tex).into_bytes(),
        });
        out.push(Asset {
            path: format!("assets/ironchests/models/block/{}_lid.json", t.path()),
            data: chest_lid_model(&tex).into_bytes(),
        });
        out.push(Asset {
            path: format!("assets/ironchests/models/item/{}.json", t.path()),
            data: chest_item_model(&tex).into_bytes(),
        });
        out.push(Asset {
            path: format!("assets/ironchests/items/{}.json", t.path()),
            data: format!(
                r#"{{ "model": {{ "type": "minecraft:model", "model": "ironchests:item/{}" }} }}
"#,
                t.path()
            )
            .into_bytes(),
        });
        let crystal = matches!(t, Tier::Crystal);
        let c = t.color();
        out.push(Asset {
            path: format!("assets/ironchests/textures/block/{}.png", t.path()),
            data: chest_16(c, crystal),
        });
        out.push(Asset {
            path: format!("assets/ironchests/textures/block/{}_side.png", t.path()),
            data: chest_side_16(c, crystal),
        });
        out.push(Asset {
            path: format!("assets/ironchests/textures/block/{}_top.png", t.path()),
            data: chest_top_16(c, crystal),
        });
        out.push(Asset {
            path: format!("assets/ironchests/textures/block/{}_bottom.png", t.path()),
            data: chest_bottom_16(c, crystal),
        });
        out.push(Asset {
            path: format!("assets/ironchests/textures/block/{}_inside.png", t.path()),
            data: chest_inside_16(c),
        });
    }
    for u in UPGRADES {
        let im = format!(
            r#"{{
  "parent": "minecraft:item/generated",
  "textures": {{ "layer0": "ironchests:item/{}" }}
}}
"#,
            u.path
        );
        out.push(Asset {
            path: format!("assets/ironchests/models/item/{}.json", u.path),
            data: im.into_bytes(),
        });
        out.push(Asset {
            path: format!("assets/ironchests/items/{}.json", u.path),
            data: format!(
                r#"{{ "model": {{ "type": "minecraft:model", "model": "ironchests:item/{}" }} }}
"#,
                u.path
            )
            .into_bytes(),
        });
        out.push(Asset {
            path: format!("assets/ironchests/textures/item/{}.png", u.path),
            data: upgrade_16(upgrade_from_color(u.from), u.to.color()),
        });
    }
    out
}

const WOOD_STAIN: [u8; 3] = [0x6B, 0x4A, 0x2A];

fn upgrade_from_color(from: UpgradeFrom) -> [u8; 3] {
    match from {
        UpgradeFrom::Wood => WOOD_STAIN,
        UpgradeFrom::Tier(t) => t.color(),
    }
}

/// Lid hinge: back top edge of the north-facing body (`z=15`, `y=10`).
const LID_PIVOT: [i32; 3] = [8, 10, 15];
const LID_AXIS: &str = "x";
const LID_MAX_ANGLE: i32 = 90;

fn face(tex: &str, u0: i32, v0: i32, u1: i32, v1: i32) -> String {
    format!(r#"{{ "uv": [{u0}, {v0}, {u1}, {v1}], "texture": "{tex}" }}"#)
}

fn textures_json(base: &str) -> String {
    format!(
        r#"{{
    "particle": "{base}",
    "front": "{base}",
    "side": "{base}_side",
    "top": "{base}_top",
    "bottom": "{base}_bottom",
    "inside": "{base}_inside"
  }}"#
    )
}

/// Outer shell to y=10 (no `up` — that plane is the lid), recessed floor at
/// y=9, and 1px inward rim walls y=9..10 so an open chest is solid.
fn body_elements() -> String {
    format!(
        r#"{{
      "from": [1, 0, 1],
      "to": [15, 10, 15],
      "faces": {{
        "north": {nbody},
        "south": {sbody},
        "east": {sbody},
        "west": {sbody},
        "down": {bdown}
      }}
    }},
    {{
      "from": [1, 0, 1],
      "to": [15, 9, 15],
      "faces": {{
        "up": {floor}
      }}
    }},
    {{
      "from": [1, 9, 1],
      "to": [15, 10, 2],
      "faces": {{
        "south": {rim},
        "up": {rim}
      }}
    }},
    {{
      "from": [1, 9, 14],
      "to": [15, 10, 15],
      "faces": {{
        "north": {rim},
        "up": {rim}
      }}
    }},
    {{
      "from": [1, 9, 2],
      "to": [2, 10, 14],
      "faces": {{
        "east": {rim},
        "up": {rim_ew}
      }}
    }},
    {{
      "from": [14, 9, 2],
      "to": [15, 10, 14],
      "faces": {{
        "west": {rim},
        "up": {rim_ew}
      }}
    }}"#,
        nbody = face("#front", 1, 6, 15, 16),
        sbody = face("#side", 1, 6, 15, 16),
        bdown = face("#bottom", 1, 1, 15, 15),
        floor = face("#inside", 1, 1, 15, 15),
        rim = face("#inside", 1, 1, 15, 2),
        rim_ew = face("#inside", 1, 1, 2, 14),
    )
}

/// Lid sits on y=10. All six faces, no cullface — the lid rotates, so every
/// face must stay drawn. Latch includes south so it is solid when open.
fn lid_elements() -> String {
    format!(
        r#"{{
      "from": [1, 10, 1],
      "to": [15, 14, 15],
      "faces": {{
        "north": {nlid},
        "south": {slid},
        "east": {slid},
        "west": {slid},
        "up": {ltop},
        "down": {linside}
      }}
    }},
    {{
      "from": [7, 7, 0],
      "to": [9, 11, 1],
      "faces": {{
        "north": {latch_n},
        "south": {latch_n},
        "east": {latch_e},
        "west": {latch_w},
        "up": {latch_u},
        "down": {latch_d}
      }}
    }}"#,
        nlid = face("#front", 1, 2, 15, 6),
        slid = face("#side", 1, 2, 15, 6),
        ltop = face("#top", 1, 1, 15, 15),
        linside = face("#inside", 1, 1, 15, 15),
        latch_n = face("#front", 7, 4, 9, 9),
        latch_e = face("#front", 7, 4, 8, 9),
        latch_w = face("#front", 8, 4, 9, 9),
        latch_u = face("#front", 7, 4, 9, 5),
        latch_d = face("#front", 7, 8, 9, 9),
    )
}

fn chest_blockstate(path: &str) -> String {
    let y = |facing: &str| match facing {
        "east" => ", \"y\": 90",
        "south" => ", \"y\": 180",
        "west" => ", \"y\": 270",
        _ => "",
    };
    let mut variants = String::new();
    let mut first = true;
    for facing in ["north", "east", "south", "west"] {
        for open in ["false", "true"] {
            if !first {
                variants.push_str(",\n");
            }
            first = false;
            variants.push_str(&format!(
                r#"    "facing={facing},open={open}": {{ "model": "ironchests:block/{path}"{rot} }}"#,
                rot = y(facing)
            ));
        }
    }
    format!("{{\n  \"variants\": {{\n{variants}\n  }}\n}}\n")
}

/// Body only. Both `open=true` and `open=false` use this.
fn chest_body_model(base: &str) -> String {
    format!(
        r#"{{
  "parent": "minecraft:block/block",
  "ambientocclusion": true,
  "textures": {textures},
  "elements": [
    {body}
  ]
}}
"#,
        textures = textures_json(base),
        body = body_elements(),
    )
}

fn chest_lid_model(base: &str) -> String {
    format!(
        r#"{{
  "parent": "minecraft:block/block",
  "ambientocclusion": true,
  "textures": {textures},
  "elements": [
    {lid}
  ]
}}
"#,
        textures = textures_json(base),
        lid = lid_elements(),
    )
}

fn chest_item_model(base: &str) -> String {
    format!(
        r#"{{
  "parent": "minecraft:block/block",
  "gui_light": "side",
  "textures": {textures},
  "elements": [
    {body},
    {lid}
  ],
  "display": {{
    "gui": {{
      "rotation": [30, 225, 0],
      "translation": [0, 0, 0],
      "scale": [0.625, 0.625, 0.625]
    }},
    "ground": {{
      "rotation": [0, 0, 0],
      "translation": [0, 3, 0],
      "scale": [0.25, 0.25, 0.25]
    }},
    "fixed": {{
      "rotation": [0, 0, 0],
      "translation": [0, 0, 0],
      "scale": [0.5, 0.5, 0.5]
    }},
    "thirdperson_righthand": {{
      "rotation": [75, 45, 0],
      "translation": [0, 2.5, 0],
      "scale": [0.375, 0.375, 0.375]
    }},
    "firstperson_righthand": {{
      "rotation": [0, 45, 0],
      "scale": [0.4, 0.4, 0.4]
    }}
  }}
}}
"#,
        textures = textures_json(base),
        body = body_elements(),
        lid = lid_elements(),
    )
}

fn lids_json() -> String {
    let mut blocks = serde_json::Map::new();
    for t in Tier::ALL {
        blocks.insert(
            t.block_id().to_string(),
            serde_json::json!({
                "lid": format!("ironchests:block/{}_lid", t.path()),
                "pivot": LID_PIVOT,
                "axis": LID_AXIS,
                "max_angle": LID_MAX_ANGLE,
            }),
        );
    }
    serde_json::to_string(&serde_json::json!({ "blocks": blocks })).expect("lids.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset<'a>(pack: &'a [Asset], path: &str) -> &'a Asset {
        pack.iter()
            .find(|x| x.path == path)
            .unwrap_or_else(|| panic!("missing {path}"))
    }

    #[test]
    fn pack_has_all_tiers_and_upgrades() {
        let a = assets();
        for t in Tier::ALL {
            let p = format!("assets/ironchests/textures/block/{}.png", t.path());
            assert!(a.iter().any(|x| x.path == p), "{p}");
            let side = format!("assets/ironchests/textures/block/{}_side.png", t.path());
            assert!(a.iter().any(|x| x.path == side), "{side}");
            let inside = format!("assets/ironchests/textures/block/{}_inside.png", t.path());
            assert!(a.iter().any(|x| x.path == inside), "{inside}");
        }
        assert!(
            a.iter()
                .any(|x| x.path == "assets/ironchests/textures/item/wood_iron_upgrade.png")
        );
        assert!(a.iter().any(|x| x.path == "pack.mcmeta"));
        let tab = a
            .iter()
            .find(|x| x.path == "assets/ironchests/pumpkinslop/tab.json")
            .expect("tab.json");
        let v: serde_json::Value = serde_json::from_slice(&tab.data).unwrap();
        assert_eq!(v["title"], "Iron Chests");
        assert_eq!(v["icon"], "ironchests:iron_chest");
    }

    #[test]
    fn chest_model_is_elements_not_orientable() {
        let a = assets();
        let m: serde_json::Value = serde_json::from_slice(
            &asset(&a, "assets/ironchests/models/block/iron_chest.json").data,
        )
        .unwrap();
        assert_eq!(m["parent"], "minecraft:block/block");
        let els = m["elements"].as_array().expect("elements");
        assert_eq!(els.len(), 6, "shell + floor + 4 rim walls");
        assert_eq!(els[0]["from"], serde_json::json!([1, 0, 1]));
        assert_eq!(els[0]["to"], serde_json::json!([15, 10, 15]));
        assert!(
            els[0]["faces"].get("up").is_none(),
            "outer shell must not meet lid at y=10"
        );
        for dir in ["north", "south", "east", "west", "down"] {
            let f = &els[0]["faces"][dir];
            assert!(f.is_object(), "body {dir}");
            assert!(f.get("cullface").is_none(), "body {dir} must not cull");
        }
        assert_eq!(els[1]["to"], serde_json::json!([15, 9, 15]));
        assert_eq!(els[1]["faces"]["up"]["texture"], "#inside");
        assert!(els[1]["faces"].get("up").unwrap().get("cullface").is_none());
        for wall in &els[2..] {
            assert_eq!(wall["to"][1], 10, "rim reaches y=10");
            let up = &wall["faces"]["up"];
            assert!(up.is_object(), "rim up caps the well lip");
            assert_eq!(up["texture"], "#inside");
            assert!(up.get("cullface").is_none());
            assert!(
                wall["faces"]
                    .as_object()
                    .unwrap()
                    .values()
                    .all(|f| f.get("cullface").is_none()),
                "rim must not cull"
            );
        }
        let inward = ["south", "north", "east", "west"];
        for (wall, dir) in els[2..].iter().zip(inward) {
            assert_eq!(wall["faces"][dir]["texture"], "#inside");
        }
        let lid: serde_json::Value = serde_json::from_slice(
            &asset(&a, "assets/ironchests/models/block/iron_chest_lid.json").data,
        )
        .unwrap();
        let lels = lid["elements"].as_array().expect("lid elements");
        assert_eq!(lels.len(), 2);
        assert_eq!(lels[0]["from"], serde_json::json!([1, 10, 1]));
        assert_eq!(lels[0]["to"], serde_json::json!([15, 14, 15]));
        for dir in ["north", "south", "east", "west", "up", "down"] {
            let f = &lels[0]["faces"][dir];
            assert!(f.is_object(), "lid {dir}");
            assert!(f.get("cullface").is_none(), "lid {dir} must not cull");
        }
        assert_eq!(lels[0]["faces"]["down"]["texture"], "#inside");
        assert_eq!(lels[1]["from"], serde_json::json!([7, 7, 0]));
        for dir in ["north", "south", "east", "west", "up", "down"] {
            let f = &lels[1]["faces"][dir];
            assert!(f.is_object(), "latch {dir}");
            assert!(f.get("cullface").is_none(), "latch {dir} must not cull");
        }
        let item: serde_json::Value = serde_json::from_slice(
            &asset(&a, "assets/ironchests/models/item/gold_chest.json").data,
        )
        .unwrap();
        assert_eq!(item["elements"].as_array().unwrap().len(), 8);
        assert!(item["display"]["gui"]["rotation"].is_array());
        let bs: serde_json::Value = serde_json::from_slice(
            &asset(&a, "assets/ironchests/blockstates/copper_chest.json").data,
        )
        .unwrap();
        assert_eq!(bs["variants"]["facing=east,open=false"]["y"], 90);
        assert_eq!(
            bs["variants"]["facing=east,open=true"]["model"],
            "ironchests:block/copper_chest"
        );
    }

    #[test]
    fn lids_json_has_every_tier() {
        let a = assets();
        let lids: serde_json::Value =
            serde_json::from_slice(&asset(&a, "assets/ironchests/pumpkinslop/lids.json").data)
                .unwrap();
        for t in Tier::ALL {
            let e = &lids["blocks"][t.block_id()];
            assert_eq!(e["lid"], format!("ironchests:block/{}_lid", t.path()));
            assert_eq!(e["pivot"], serde_json::json!([8, 10, 15]));
            assert_eq!(e["axis"], "x");
            assert_eq!(e["max_angle"], 90);
        }
    }
}
