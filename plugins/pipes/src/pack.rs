//! Generated resource-pack assets (16×16 original art).
//!
//! Block models follow the Refined Storage 2 cable layout (MIT): a 6×6 core at
//! 5..11 and a 6-wide arm from the core to the block face. The existing
//! multipart `x`/`y` rotations (same as vanilla `end_rod`) turn the up-arm
//! toward each side. Textures are original PumpkinSlop art — Pipez is ARR.

use tech_common::pipe::{ITEMS, PipeKind};
use tech_common::png::{item_16, pipe_16};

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
    "description": "Pipez (PumpkinSlop)",
    "min_format": [97, 1],
    "max_format": 97
  }
}
"#
        .to_vec(),
    });
    let mut lang = String::from("{\n");
    let mut first = true;
    for k in PipeKind::ALL {
        if !first {
            lang.push_str(",\n");
        }
        first = false;
        lang.push_str(&format!(
            "  \"block.pipez.{0}\": \"{1}\",\n  \"item.pipez.{0}\": \"{1}\"",
            k.path(),
            k.display()
        ));
    }
    for i in ITEMS {
        lang.push_str(",\n");
        lang.push_str(&format!("  \"item.pipez.{}\": \"{}\"", i.path, i.display));
    }
    lang.push_str("\n}\n");
    out.push(Asset {
        path: "assets/pipez/lang/en_us.json".into(),
        data: lang.into_bytes(),
    });
    out.push(Asset {
        path: "assets/pipez/pumpkinslop/tab.json".into(),
        data: br#"{"title":"Pipes","icon":"pipez:item_pipe"}"#.to_vec(),
    });
    for k in PipeKind::ALL {
        let core = format!("pipez:block/{}_core", k.path());
        let arm = format!("pipez:block/{}_arm", k.path());
        let mut variants = String::from("{\n  \"multipart\": [\n");
        variants.push_str(&format!(
            "    {{ \"apply\": {{ \"model\": \"pipez:block/{}_core\" }} }}",
            k.path()
        ));
        for (side, rot) in [
            ("north", "\"x\": 90"),
            ("south", "\"x\": 90, \"y\": 180"),
            ("west", "\"x\": 90, \"y\": 270"),
            ("east", "\"x\": 90, \"y\": 90"),
            ("up", ""),
            ("down", "\"x\": 180"),
        ] {
            variants.push_str(",\n");
            let apply = if rot.is_empty() {
                format!("{{ \"model\": \"pipez:block/{}_arm\" }}", k.path())
            } else {
                format!("{{ \"model\": \"pipez:block/{}_arm\", {rot} }}", k.path())
            };
            variants.push_str(&format!(
                "    {{ \"when\": {{ \"{side}\": \"true\" }}, \"apply\": {apply} }}"
            ));
        }
        variants.push_str("\n  ]\n}\n");
        out.push(Asset {
            path: format!("assets/pipez/blockstates/{}.json", k.path()),
            data: variants.into_bytes(),
        });
        out.push(Asset {
            path: format!("assets/pipez/models/block/{}_core.json", k.path()),
            data: core_model(&core).into_bytes(),
        });
        out.push(Asset {
            path: format!("assets/pipez/models/block/{}_arm.json", k.path()),
            data: arm_model(&arm).into_bytes(),
        });
        out.push(Asset {
            path: format!("assets/pipez/models/item/{}.json", k.path()),
            data: item_pipe_model(&core, &arm).into_bytes(),
        });
        out.push(Asset {
            path: format!("assets/pipez/items/{}.json", k.path()),
            data: format!(
                r#"{{ "model": {{ "type": "minecraft:model", "model": "pipez:item/{}" }} }}
"#,
                k.path()
            )
            .into_bytes(),
        });
        out.push(Asset {
            path: format!("assets/pipez/textures/block/{}_core.png", k.path()),
            data: pipe_16(k.color()),
        });
        let mut arm_c = k.color();
        arm_c[0] = arm_c[0].saturating_sub(30);
        out.push(Asset {
            path: format!("assets/pipez/textures/block/{}_arm.png", k.path()),
            data: pipe_16(arm_c),
        });
    }
    for i in ITEMS {
        out.push(Asset {
            path: format!("assets/pipez/models/item/{}.json", i.path),
            data: format!(
                r#"{{
  "parent": "minecraft:item/generated",
  "textures": {{ "layer0": "pipez:item/{}" }}
}}
"#,
                i.path
            )
            .into_bytes(),
        });
        out.push(Asset {
            path: format!("assets/pipez/items/{}.json", i.path),
            data: format!(
                r#"{{ "model": {{ "type": "minecraft:model", "model": "pipez:item/{}" }} }}
"#,
                i.path
            )
            .into_bytes(),
        });
        out.push(Asset {
            path: format!("assets/pipez/textures/item/{}.png", i.path),
            data: item_16(i.color),
        });
    }
    out
}

fn faces(tex: &str, skip: &[&str]) -> String {
    const NAMES: [&str; 6] = ["north", "east", "south", "west", "up", "down"];
    let mut parts = Vec::new();
    for name in NAMES {
        if skip.contains(&name) {
            continue;
        }
        parts.push(format!(
            r#"      "{name}": {{ "uv": [0, 0, 16, 16], "texture": "{tex}" }}"#
        ));
    }
    parts.join(",\n")
}

fn element(from: [i32; 3], to: [i32; 3], tex: &str, skip: &[&str]) -> String {
    format!(
        r#"    {{
      "from": [{}, {}, {}],
      "to": [{}, {}, {}],
      "faces": {{
{}
      }}
    }}"#,
        from[0],
        from[1],
        from[2],
        to[0],
        to[1],
        to[2],
        faces(tex, skip)
    )
}

/// 6×6 core at 5..11. RS2 cable core (MIT), original textures.
fn core_model(tex: &str) -> String {
    format!(
        r#"{{
  "ambientocclusion": false,
  "textures": {{
    "particle": "{tex}",
    "0": "{tex}"
  }},
  "elements": [
{}
  ]
}}
"#,
        element([5, 5, 5], [11, 11, 11], "#0", &[])
    )
}

/// 6-wide arm from the core to y=16 (up). Multipart `x`/`y` rotate it.
fn arm_model(tex: &str) -> String {
    format!(
        r#"{{
  "ambientocclusion": false,
  "textures": {{
    "particle": "{tex}",
    "0": "{tex}"
  }},
  "elements": [
{}
  ]
}}
"#,
        element([5, 11, 5], [11, 16, 11], "#0", &["down"])
    )
}

/// Inventory: core plus east/west arms and a GUI isometric display.
fn item_pipe_model(core: &str, arm: &str) -> String {
    format!(
        r#"{{
  "parent": "minecraft:block/block",
  "gui_light": "front",
  "ambientocclusion": false,
  "display": {{
    "gui": {{
      "rotation": [30, 225, 0],
      "translation": [0, 0, 0],
      "scale": [0.9, 0.9, 0.9]
    }}
  }},
  "textures": {{
    "particle": "{core}",
    "0": "{core}",
    "1": "{arm}"
  }},
  "elements": [
{},
{},
{}
  ]
}}
"#,
        element([5, 5, 5], [11, 11, 11], "#0", &[]),
        element([0, 5, 5], [5, 11, 11], "#1", &["east"]),
        element([11, 5, 5], [16, 11, 11], "#1", &["west"])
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

    fn json(pack: &[Asset], path: &str) -> serde_json::Value {
        serde_json::from_slice(&asset(pack, path).data).expect(path)
    }

    #[test]
    fn pack_has_three_pipes_and_wrench() {
        let a = assets();
        assert!(
            a.iter()
                .any(|x| x.path == "assets/pipez/textures/block/item_pipe_core.png")
        );
        assert!(
            a.iter()
                .any(|x| x.path == "assets/pipez/textures/item/wrench.png")
        );
    }

    #[test]
    fn pack_has_tab_and_element_models() {
        let a = assets();
        let tab = json(&a, "assets/pipez/pumpkinslop/tab.json");
        assert_eq!(tab["title"], "Pipes");
        assert_eq!(tab["icon"], "pipez:item_pipe");

        let core = json(&a, "assets/pipez/models/block/fluid_pipe_core.json");
        let core_from = &core["elements"][0]["from"];
        assert_eq!(core_from, &serde_json::json!([5, 5, 5]));
        assert_eq!(core["elements"][0]["to"], serde_json::json!([11, 11, 11]));
        assert!(core.get("parent").is_none());

        let arm = json(&a, "assets/pipez/models/block/energy_pipe_arm.json");
        assert_eq!(arm["elements"][0]["from"], serde_json::json!([5, 11, 5]));
        assert_eq!(arm["elements"][0]["to"], serde_json::json!([11, 16, 11]));

        let item = json(&a, "assets/pipez/models/item/item_pipe.json");
        assert_eq!(item["elements"].as_array().map(Vec::len), Some(3));
        assert!(item["display"]["gui"]["rotation"].is_array());

        let bs = json(&a, "assets/pipez/blockstates/item_pipe.json");
        let mp = bs["multipart"].as_array().expect("multipart");
        assert_eq!(mp.len(), 7);
        assert_eq!(mp[1]["when"]["north"], "true");
        assert_eq!(mp[1]["apply"]["x"], 90);
        assert!(mp[1]["apply"].get("y").is_none());
    }
}
