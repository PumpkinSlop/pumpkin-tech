//! Generated resource-pack assets (16×16 original art).
//!
//! Chest block models use vanilla chest proportions (14×14 body inset, lid
//! seam, north latch). Textures are original PumpkinSlop pixel art in the
//! style of Iron Chests — not copies of the GPL-3.0 Iron Chests PNGs.

use tech_common::chest::{Tier, UPGRADES, UpgradeFrom};
use tech_common::png::{chest_16, chest_bottom_16, chest_side_16, chest_top_16, upgrade_16};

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
    for t in Tier::ALL {
        let tex = format!("ironchests:block/{}", t.path());
        let blockstate = format!(
            r#"{{
  "variants": {{
    "facing=north": {{ "model": "ironchests:block/{0}" }},
    "facing=east": {{ "model": "ironchests:block/{0}", "y": 90 }},
    "facing=south": {{ "model": "ironchests:block/{0}", "y": 180 }},
    "facing=west": {{ "model": "ironchests:block/{0}", "y": 270 }}
  }}
}}
"#,
            t.path()
        );
        out.push(Asset {
            path: format!("assets/ironchests/blockstates/{}.json", t.path()),
            data: blockstate.into_bytes(),
        });
        out.push(Asset {
            path: format!("assets/ironchests/models/block/{}.json", t.path()),
            data: chest_block_model(&tex).into_bytes(),
        });
        out.push(Asset {
            path: format!("assets/ironchests/models/item/{}.json", t.path()),
            data: chest_item_model(t.path()).into_bytes(),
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

fn face(tex: &str, u0: i32, v0: i32, u1: i32, v1: i32) -> String {
    format!(r#"{{ "uv": [{u0}, {v0}, {u1}, {v1}], "texture": "{tex}" }}"#)
}

/// Vanilla chest proportions: 14×10 body, 14×5 lid, 2×4 latch on north.
fn chest_block_model(base: &str) -> String {
    let front = base;
    let side = format!("{base}_side");
    let top = format!("{base}_top");
    let bottom = format!("{base}_bottom");
    format!(
        r#"{{
  "parent": "minecraft:block/block",
  "ambientocclusion": true,
  "textures": {{
    "particle": "{front}",
    "front": "{front}",
    "side": "{side}",
    "top": "{top}",
    "bottom": "{bottom}"
  }},
  "elements": [
    {{
      "from": [1, 0, 1],
      "to": [15, 10, 15],
      "faces": {{
        "north": {nbody},
        "south": {sbody},
        "east": {sbody},
        "west": {sbody},
        "up": {bup},
        "down": {bdown}
      }}
    }},
    {{
      "from": [1, 9, 1],
      "to": [15, 14, 15],
      "faces": {{
        "north": {nlid},
        "south": {slid},
        "east": {slid},
        "west": {slid},
        "up": {ltop},
        "down": {ltop}
      }}
    }},
    {{
      "from": [7, 7, 0],
      "to": [9, 11, 1],
      "faces": {{
        "north": {latch_n},
        "east": {latch_e},
        "west": {latch_w},
        "up": {latch_u},
        "down": {latch_d}
      }}
    }}
  ]
}}
"#,
        nbody = face("#front", 1, 6, 15, 16),
        sbody = face("#side", 1, 6, 15, 16),
        bup = face("#bottom", 1, 1, 15, 15),
        bdown = face("#bottom", 1, 1, 15, 15),
        nlid = face("#front", 1, 1, 15, 6),
        slid = face("#side", 1, 1, 15, 6),
        ltop = face("#top", 1, 1, 15, 15),
        latch_n = face("#front", 7, 4, 9, 9),
        latch_e = face("#front", 7, 4, 8, 9),
        latch_w = face("#front", 8, 4, 9, 9),
        latch_u = face("#front", 7, 4, 9, 5),
        latch_d = face("#front", 7, 8, 9, 9),
    )
}

fn chest_item_model(path: &str) -> String {
    format!(
        r#"{{
  "parent": "ironchests:block/{path}",
  "gui_light": "side",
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
"#
    )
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
        assert_eq!(els.len(), 3);
        assert_eq!(els[0]["from"], serde_json::json!([1, 0, 1]));
        assert_eq!(els[0]["to"], serde_json::json!([15, 10, 15]));
        assert_eq!(els[1]["from"], serde_json::json!([1, 9, 1]));
        assert_eq!(els[1]["to"], serde_json::json!([15, 14, 15]));
        assert_eq!(els[2]["from"], serde_json::json!([7, 7, 0]));
        let item: serde_json::Value = serde_json::from_slice(
            &asset(&a, "assets/ironchests/models/item/gold_chest.json").data,
        )
        .unwrap();
        assert_eq!(item["parent"], "ironchests:block/gold_chest");
        assert!(item["display"]["gui"]["rotation"].is_array());
        let bs: serde_json::Value = serde_json::from_slice(
            &asset(&a, "assets/ironchests/blockstates/copper_chest.json").data,
        )
        .unwrap();
        assert_eq!(bs["variants"]["facing=east"]["y"], 90);
    }
}
