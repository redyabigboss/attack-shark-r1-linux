use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

pub const REPO: &str = "redyabigboss/attack-shark-r1-linux";
pub const APPIMAGE_ASSET: &str = "AttackSharkR1Linux-x86_64.AppImage";
pub const SUMS_ASSET: &str = "SHA256SUMS";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

const API_URL: &str = "https://api.github.com/repos/redyabigboss/attack-shark-r1-linux/releases/latest";
const MIN_ASSET_SIZE: u64 = 512 * 1024;

#[derive(Debug)]
pub struct UpdateError(pub String);

impl std::fmt::Display for UpdateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for UpdateError {}

impl From<std::io::Error> for UpdateError {
    fn from(value: std::io::Error) -> Self {
        Self(value.to_string())
    }
}

type Result<T> = std::result::Result<T, UpdateError>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub tag: String,
    pub version: String,
    pub notes: String,
}

#[derive(Clone, Debug)]
pub struct Staged {
    pub path: PathBuf,
    pub version: String,
}

fn fail<T>(message: &str) -> Result<T> {
    Err(UpdateError(message.to_string()))
}

fn json_string(text: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let at = text.find(&needle)? + needle.len();
    let rest = text[at..]
        .trim_start()
        .strip_prefix(':')?
        .trim_start()
        .strip_prefix('"')?;
    let end = rest.find('"')?;
    let value = &rest[..end];
    if value.contains('\\') {
        return None;
    }
    Some(value.to_string())
}

fn parse_version(text: &str) -> Option<Vec<u64>> {
    let trimmed = text.trim().trim_start_matches(['v', 'V']);
    let end = trimmed
        .find(|ch: char| !ch.is_ascii_digit() && ch != '.')
        .unwrap_or(trimmed.len());
    let core = &trimmed[..end];
    if core.is_empty() {
        return None;
    }
    core.split('.')
        .map(|part| part.parse::<u64>().ok())
        .collect()
}

pub fn is_newer(remote: &str, local: &str) -> bool {
    let (Some(mut a), Some(mut b)) = (parse_version(remote), parse_version(local)) else {
        return false;
    };
    let len = a.len().max(b.len());
    a.resize(len, 0);
    b.resize(len, 0);
    a > b
}

fn safe_tag(tag: &str) -> bool {
    !tag.is_empty()
        && tag.len() <= 64
        && tag
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_' | b'+'))
}

fn run(program: &str, args: &[&str]) -> Result<std::process::Output> {
    Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| UpdateError(format!("{program}: {error}")))
}

fn fetch_text(url: &str) -> Result<String> {
    let output = run(
        "curl",
        &[
            "--fail",
            "--location",
            "--silent",
            "--show-error",
            "--max-time",
            "20",
            url,
        ],
    )?;
    if !output.status.success() {
        return fail("release request failed");
    }
    String::from_utf8(output.stdout).map_err(|_| UpdateError("release request is not text".into()))
}

fn download(url: &str, dst: &Path) -> Result<()> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    let target = dst.to_string_lossy().into_owned();
    let output = run(
        "curl",
        &[
            "--fail",
            "--location",
            "--silent",
            "--show-error",
            "--retry",
            "3",
            "--connect-timeout",
            "20",
            "--max-time",
            "1800",
            "--output",
            &target,
            url,
        ],
    )?;
    if !output.status.success() {
        let _ = fs::remove_file(dst);
        return fail("download failed");
    }
    Ok(())
}

pub fn asset_url(tag: &str, name: &str) -> String {
    format!("https://github.com/{REPO}/releases/download/{tag}/{name}")
}

pub fn check() -> Result<Option<Release>> {
    let body = fetch_text(API_URL)?;
    let tag = match json_string(&body, "tag_name") {
        Some(tag) if safe_tag(&tag) => tag,
        _ => return fail("release tag is missing"),
    };
    if !is_newer(&tag, VERSION) {
        return Ok(None);
    }
    let notes = json_string(&body, "body").unwrap_or_default();
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    Ok(Some(Release {
        tag,
        version,
        notes,
    }))
}

fn state_dir() -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    base.join("attack-shark-r1-linux").join("update")
}

fn sum_for(sums: &str, name: &str) -> Option<String> {
    for line in sums.lines() {
        let mut parts = line.split_whitespace();
        let (Some(hash), Some(file)) = (parts.next(), parts.next()) else {
            continue;
        };
        if file.trim_start_matches('*') != name {
            continue;
        }
        if hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn check_asset(path: &Path) -> Result<()> {
    let meta = fs::metadata(path)?;
    if meta.len() < MIN_ASSET_SIZE {
        return fail("downloaded file is too small");
    }
    let mut head = [0u8; 4];
    fs::File::open(path)?.read_exact(&mut head)?;
    if head != [0x7f, b'E', b'L', b'F'] {
        return fail("downloaded file is not an executable");
    }
    Ok(())
}

pub fn stage(release: &Release) -> Result<Staged> {
    if !safe_tag(&release.tag) {
        return fail("release tag is not usable");
    }
    let dir = state_dir().join(&release.tag);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir)?;
    let result = stage_into(release, &dir);
    if result.is_err() {
        let _ = fs::remove_dir_all(&dir);
    }
    result
}

fn stage_into(release: &Release, dir: &Path) -> Result<Staged> {
    let sums_path = dir.join(SUMS_ASSET);
    download(&asset_url(&release.tag, SUMS_ASSET), &sums_path)?;
    let sums = fs::read_to_string(&sums_path)?;
    let expected = match sum_for(&sums, APPIMAGE_ASSET) {
        Some(hash) => hash,
        None => return fail("checksum for the release asset is missing"),
    };
    let asset = dir.join(APPIMAGE_ASSET);
    download(&asset_url(&release.tag, APPIMAGE_ASSET), &asset)?;
    let actual = file_hex(&asset)?;
    if actual != expected {
        let _ = fs::remove_file(&asset);
        return fail("checksum mismatch");
    }
    check_asset(&asset)?;
    Ok(Staged {
        path: asset,
        version: release.version.clone(),
    })
}

pub fn target() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("APPIMAGE") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Ok(path);
        }
    }
    let exe = std::env::current_exe()?;
    let text = exe.to_string_lossy().into_owned();
    match text.strip_suffix(" (deleted)") {
        Some(stripped) => Ok(PathBuf::from(stripped)),
        None => Ok(exe),
    }
}

pub fn disabled() -> bool {
    std::env::var_os("ASR1_NO_SELF_UPDATE")
        .is_some_and(|value| !value.is_empty() && value != "0")
}

pub fn replace(staged: &Staged) -> Result<PathBuf> {
    if disabled() {
        return fail("self update is disabled");
    }
    let target = target()?;
    let parent = target
        .parent()
        .ok_or_else(|| UpdateError("update target has no parent directory".into()))?;
    let name = target
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| APPIMAGE_ASSET.to_string());
    let incoming = parent.join(format!(".{name}.update"));
    let _ = fs::remove_file(&incoming);
    fs::copy(&staged.path, &incoming).map_err(|error| {
        UpdateError(format!(
            "cannot write next to {name}: {error}; move the file to a writable directory"
        ))
    })?;
    let mode = fs::metadata(&target)
        .map(|meta| {
            use std::os::unix::fs::PermissionsExt;
            meta.permissions().mode()
        })
        .unwrap_or(0o755)
        | 0o111;
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&incoming, fs::Permissions::from_mode(mode))?;
    }
    if let Err(error) = fs::rename(&incoming, &target) {
        let _ = fs::remove_file(&incoming);
        return Err(UpdateError(format!(
            "cannot replace {name}: {error}; move the file to a writable directory"
        )));
    }
    let _ = fs::remove_dir_all(state_dir());
    Ok(target)
}

pub fn restart(target: &Path) -> Result<()> {
    Command::new(target)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|error| UpdateError(format!("cannot restart {}: {error}", target.display())))
}

pub fn check_and_stage() -> Result<Staged> {
    let release = check()?.ok_or_else(|| UpdateError("no newer release".into()))?;
    stage(&release)
}

pub fn wait_for_exit(pid: u32, limit: Duration) {
    let mut waited = Duration::ZERO;
    while waited < limit && alive(pid) {
        std::thread::sleep(Duration::from_millis(100));
        waited += Duration::from_millis(100);
    }
}

fn alive(pid: u32) -> bool {
    let Ok(text) = fs::read_to_string(format!("/proc/{pid}/stat")) else {
        return false;
    };
    match text.rfind(')') {
        Some(at) => !text[at + 1..].trim_start().starts_with('Z'),
        None => true,
    }
}

pub struct Sha256 {
    state: [u32; 8],
    buffer: [u8; 64],
    buffered: usize,
    length: u64,
}

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256 {
    pub fn new() -> Self {
        Self {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buffer: [0u8; 64],
            buffered: 0,
            length: 0,
        }
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.length = self.length.wrapping_add(data.len() as u64);
        if self.buffered > 0 {
            let need = 64 - self.buffered;
            let take = need.min(data.len());
            self.buffer[self.buffered..self.buffered + take].copy_from_slice(&data[..take]);
            self.buffered += take;
            data = &data[take..];
            if self.buffered == 64 {
                let block = self.buffer;
                self.compress(&block);
                self.buffered = 0;
            }
        }
        while data.len() >= 64 {
            let (block, rest) = data.split_at(64);
            self.compress(block);
            data = rest;
        }
        if !data.is_empty() {
            self.buffer[..data.len()].copy_from_slice(data);
            self.buffered = data.len();
        }
    }

    fn compress(&mut self, block: &[u8]) {
        let mut w = [0u32; 64];
        let words = block.as_chunks::<4>().0;
        for (i, chunk) in words.iter().enumerate() {
            w[i] = u32::from_be_bytes(*chunk);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut a = self.state[0];
        let mut b = self.state[1];
        let mut c = self.state[2];
        let mut d = self.state[3];
        let mut e = self.state[4];
        let mut f = self.state[5];
        let mut g = self.state[6];
        let mut h = self.state[7];
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        self.state[0] = self.state[0].wrapping_add(a);
        self.state[1] = self.state[1].wrapping_add(b);
        self.state[2] = self.state[2].wrapping_add(c);
        self.state[3] = self.state[3].wrapping_add(d);
        self.state[4] = self.state[4].wrapping_add(e);
        self.state[5] = self.state[5].wrapping_add(f);
        self.state[6] = self.state[6].wrapping_add(g);
        self.state[7] = self.state[7].wrapping_add(h);
    }

    pub fn finish(mut self) -> [u8; 32] {
        let bits = self.length.wrapping_mul(8);
        let mut padding = vec![0x80u8];
        let rem = ((self.length + 1) % 64) as usize;
        let zeros = if rem <= 56 { 56 - rem } else { 120 - rem };
        padding.extend(std::iter::repeat_n(0u8, zeros));
        padding.extend_from_slice(&bits.to_be_bytes());
        let buffered = self.buffered;
        self.update(&padding);
        self.buffered = buffered;
        let mut out = [0u8; 32];
        for (i, word) in self.state.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }
}

pub fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push_str(&format!("{byte:02x}"));
    }
    text
}

pub fn digest(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hex(&hasher.finish())
}

pub fn file_hex(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex(&hasher.finish()))
}

pub fn write_sums(path: &Path, entries: &[(String, String)]) -> Result<()> {
    let mut file = fs::File::create(path)?;
    for (hash, name) in entries {
        writeln!(file, "{hash}  {name}")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_known_vectors() {
        assert_eq!(
            digest(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            digest(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            digest(b"The quick brown fox jumps over the lazy dog"),
            "d7a8fbb307d7809469ca9abcb0082e4f8d5651e46d3cdb762d02d0bf37c9e592"
        );
    }

    #[test]
    fn hashes_long_input() {
        let data = vec![b'a'; 1_000_000];
        assert_eq!(
            digest(&data),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }

    #[test]
    fn compares_versions() {
        assert!(is_newer("v1.0.1", "1.0.0"));
        assert!(is_newer("1.1", "1.0.9"));
        assert!(is_newer("v2.0.0", "1.9.9"));
        assert!(!is_newer("1.0.0", "1.0.0"));
        assert!(!is_newer("0.9.9", "1.0.0"));
        assert!(!is_newer("garbage", "1.0.0"));
    }

    #[test]
    fn reads_release_tag() {
        let body = "{\n  \"url\": \"x\",\n  \"tag_name\": \"v1.2.3\",\n  \"name\": \"y\"\n}";
        assert_eq!(json_string(body, "tag_name").as_deref(), Some("v1.2.3"));
        assert_eq!(json_string(body, "missing"), None);
    }

    #[test]
    fn accepts_only_plain_tags() {
        assert!(safe_tag("v1.0.0"));
        assert!(!safe_tag("../x"));
        assert!(!safe_tag(""));
    }

    #[test]
    fn finds_checksum_line() {
        let hash = "a".repeat(64);
        let sums = format!("{hash}  {APPIMAGE_ASSET}\n{} *other\n", "b".repeat(64));
        assert_eq!(sum_for(&sums, APPIMAGE_ASSET), Some(hash));
        assert_eq!(sum_for(&sums, "none"), None);
    }
}
