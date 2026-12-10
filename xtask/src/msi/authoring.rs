use super::*;
fn key(name: &str) -> String {
    format!("N{}", hex::encode(&Sha256::digest(name.as_bytes())[..12]))
}
fn xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
pub(super) fn author(files: &BTreeMap<String, PathBuf>, family: &str) -> Result<String> {
    let mut out = String::from("<Wix xmlns=\"http://wixtoolset.org/schemas/v4/wxs\"><Fragment>");
    let mut dirs = BTreeMap::new();
    for key in files.keys() {
        let mut parent = Path::new(key).parent();
        while let Some(dir) = parent.filter(|p| !p.as_os_str().is_empty()) {
            dirs.insert(dir.to_owned(), ());
            parent = dir.parent();
        }
    }
    let directory_id = |p: &Path| {
        if p.as_os_str().is_empty() {
            "INSTALLFOLDER".to_owned()
        } else {
            key(&p.to_string_lossy().replace('\\', "/"))
        }
    };
    for dir in dirs.keys() {
        let parent = directory_id(dir.parent().unwrap());
        let id = directory_id(dir);
        let name = xml(dir
            .file_name()
            .and_then(OsStr::to_str)
            .context("Invalid MSI directory")?);
        out += &format!(
            "<DirectoryRef Id=\"{parent}\"><Directory Id=\"{id}\" Name=\"{name}\" /></DirectoryRef>"
        );
    }
    out += "<ComponentGroup Id=\"ClientPayload\">";
    for (relative, path) in files {
        let id = key(relative);
        let digest = Sha256::digest(format!("{family}/{relative}").as_bytes());
        let mut bytes: [u8; 16] = digest[..16].try_into()?;
        bytes[6] = (bytes[6] & 0x0f) | 0x80;
        bytes[8] = (bytes[8] & 0x3f) | 0x80;
        let guid = uuid::Uuid::from_bytes(bytes);
        let dir = directory_id(Path::new(relative).parent().unwrap());
        let name = xml(Path::new(relative)
            .file_name()
            .and_then(OsStr::to_str)
            .context("Invalid MSI filename")?);
        let source = xml(path
            .to_str()
            .context("Invalid MSI source path")?
            .trim_start_matches(r"\\?\"));
        out += &format!(
            "<Component Directory=\"{dir}\" Id=\"C{id}\" Guid=\"{guid}\" Bitness=\"always64\"><File Id=\"F{id}\" Name=\"{name}\" Source=\"{source}\"/><RegistryValue Root=\"HKCU\" Key=\"Software\\$(InstallName)\\Installer\\Files\" Name=\"{id}\" Type=\"integer\" Value=\"1\" KeyPath=\"yes\"/></Component>"
        );
    }
    out += "</ComponentGroup></Fragment></Wix>";
    Ok(out)
}
