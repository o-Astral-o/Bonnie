use std::path::{Path, PathBuf};
use std::str::from_utf8;
use quick_xml::events::Event;
use quick_xml::Reader;
use crate::asset::Asset;
use crate::asset::AssetKind::XML;
use crate::prelude::{BonnieResult, StringPathExt};
use crate::prelude::ttpf_support::load_ttpf;

pub fn game_root(path: &Path) -> BonnieResult<PathBuf> {
    // Recursively search backwards for `appxmanifest.xml`
    let mut path = path.to_path_buf();
    while path.parent().unwrap() != path {
        if path.join("appxmanifest.xml").is_file() {
            return Ok(path);
        }
        path = path.parent().unwrap().to_path_buf();
    }
    Ok(Err("Couldn't find appmanifest.xml")?)
}

pub fn parse_metadata(path: &Path, assets: &mut Vec<Asset>) -> BonnieResult<()> {
    // Get root directory
    let root = game_root(path)?;

    let mut found = Vec::new();
    for asset in assets.iter() {
        let XML(_) = &asset.kind else { continue };
        let reader = asset.location.create_reader()?;
        let bytes = reader.get_ref().as_slice();
        let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
        let Ok(string) = from_utf8(bytes) else { continue };
        let Some(references) = grab_ttpf_references(string) else { continue };
        for reference in references {

            let filename = if reference.starts_with("$") {
                reference.split_once("/").unwrap().1.to_string()
            }
            else { reference };

            let relative = "data".as_path().join(filename);
            let full = root.join(relative).with_extension("ttpf");
            if full.exists() {
                found.extend(load_ttpf(&full)?);
            }
        }
    }

    assets.append(&mut found);

    Ok(())
}

#[derive(Clone, Copy, PartialEq)]
enum Field {
    None,
    FileName,
    FileType
}

pub fn grab_ttpf_references(xml: &str) -> Option<Vec<String>> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut found = Vec::new();
    let mut inside = Field::None;
    let mut file_name: Option<String> = None;
    let mut file_type: Option<String> = None;

    loop {
        match reader.read_event().ok()? {
            Event::Start(ref e) => {
                inside = match e.local_name().as_ref() {
                    "filename" => Field::FileName,
                    "fileType" => Field::FileType,
                    _ => Field::None
                }
            }
            Event::Text(ref t) => {
                let text = t.xml10_content().into_owned();
                match inside {
                    Field::FileName => file_name = Some(text),
                    Field::FileType => file_type = Some(text),
                    Field::None => { }
                }
            }
            Event::End(e) => match e.local_name().as_ref() {
                "filename" | "fileType" => inside = Field::None,
                _ => {
                    if file_type.as_deref() == Some("TILED_TEXTURE_FILE") {
                        if let Some(name) = file_name.take() {
                            found.push(name);
                        }
                    }
                    file_name = None;
                    file_type = None;
                }
            },
            Event::Eof => break,
            _ => {}
        }
    }


    Some(found)
}