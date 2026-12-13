//! Generated resource-pack assets (16×16 original art).

use tech_common::chest::{Tier, UPGRADES};
use tech_common::png::{chest_16, item_16};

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
        let model = format!(
            r#"{{
  "parent": "minecraft:block/orientable",
  "textures": {{
    "top": "{tex}",
    "front": "{tex}",
    "side": "{tex}"
  }}
}}
"#
        );
        out.push(Asset {
            path: format!("assets/ironchests/models/block/{}.json", t.path()),
            data: model.into_bytes(),
        });
        let item_model = format!(
            r#"{{ "parent": "ironchests:block/{}" }}
"#,
            t.path()
        );
        out.push(Asset {
            path: format!("assets/ironchests/models/item/{}.json", t.path()),
            data: item_model.into_bytes(),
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
        out.push(Asset {
            path: format!("assets/ironchests/textures/block/{}.png", t.path()),
            data: chest_16(t.color(), matches!(t, Tier::Crystal)),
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
            data: item_16(u.color),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_has_all_tiers_and_upgrades() {
        let a = assets();
        for t in Tier::ALL {
            let p = format!("assets/ironchests/textures/block/{}.png", t.path());
            assert!(a.iter().any(|x| x.path == p), "{p}");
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
}
