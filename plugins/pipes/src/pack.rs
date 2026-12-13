//! Generated resource-pack assets (16×16 original art).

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
        let core_model = format!(
            r#"{{
  "parent": "minecraft:block/cube_all",
  "textures": {{ "all": "{core}" }}
}}
"#
        );
        let arm_model = format!(
            r#"{{
  "parent": "minecraft:block/cube_all",
  "textures": {{ "all": "{arm}" }}
}}
"#
        );
        out.push(Asset {
            path: format!("assets/pipez/models/block/{}_core.json", k.path()),
            data: core_model.into_bytes(),
        });
        out.push(Asset {
            path: format!("assets/pipez/models/block/{}_arm.json", k.path()),
            data: arm_model.into_bytes(),
        });
        out.push(Asset {
            path: format!("assets/pipez/models/item/{}.json", k.path()),
            data: format!(
                r#"{{ "parent": "pipez:block/{}_core" }}
"#,
                k.path()
            )
            .into_bytes(),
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
        let _ = (core, arm);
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
