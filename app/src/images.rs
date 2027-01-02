// Pictures from GGG's image server: gem and item art, the passive tree's sprite sheets and the
// Ascendancy portraits. Loaded when first drawn, never bundled (PRODUCT.md), and kept on disk so
// the next launch doesn't fetch them again. Until one has loaded the page draws without it.
use gpui::RenderImage;
use image::{Frame, RgbaImage};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// How long a picture that failed to load waits before it's tried again.
const RETRY: Duration = Duration::from_secs(60);

/// How long a source nothing has been cut from stays in memory. What's drawn is cut from it
/// and kept, so the source is let go of (the tree's seven sheets are 21 MB decoded) and read
/// from the disk again if a new piece is wanted.
const IDLE: Duration = Duration::from_secs(10);

enum State {
    Loading,
    /// and when something was last cut from it
    Ready(Arc<RgbaImage>, Instant),
    /// when: offline or a server blip, so it's tried again after a while
    Failed(Instant),
    /// loaded, then let go of after IDLE: on the disk, read again when wanted
    Dropped,
}

/// What `made` keys the Tree section's pieces under, so they go when the section closes.
const TREE: &str = "tree:";

struct Cache {
    sources: HashMap<String, State>,
    /// what's drawn: a source as is, or cut from it (a sprite, a flask's first frame)
    made: HashMap<String, Option<Arc<RenderImage>>>,
    jobs: Option<mpsc::Sender<String>>,
}

fn cache() -> &'static Mutex<Cache> {
    static C: OnceLock<Mutex<Cache>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(Cache { sources: HashMap::new(), made: HashMap::new(), jobs: None }))
}

fn lock() -> std::sync::MutexGuard<'static, Cache> {
    cache().lock().unwrap_or_else(|e| e.into_inner())
}

static NOTIFY: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

/// Called (from a loader thread) whenever a picture has loaded or failed, so the windows redraw.
pub fn on_loaded(f: impl Fn() + Send + Sync + 'static) {
    let _ = NOTIFY.set(Box::new(f));
}

fn disk_dir() -> Option<PathBuf> {
    let root = dirs::cache_dir()?.join("com.rodgons.poetracker");
    // before v0.23.1 pictures were named by Rust's own hash, which may change between compiler
    // versions: that folder goes, once
    static OLD: std::sync::Once = std::sync::Once::new();
    OLD.call_once(|| {
        let _ = std::fs::remove_dir_all(root.join("images"));
    });
    Some(root.join("pictures"))
}

/// The URL's FNV-1a hash: the same file name on every run and every build.
fn disk_name(url: &str) -> String {
    let h = url.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    format!("{h:016x}")
}

fn decode(bytes: &[u8]) -> Option<Arc<RgbaImage>> {
    image::load_from_memory(bytes).ok().map(|i| Arc::new(i.to_rgba8()))
}

/// The picture from the disk, else from the server; only a picture that decodes is kept on disk.
fn fetch(url: &str) -> Option<Arc<RgbaImage>> {
    let file = disk_dir().map(|d| d.join(disk_name(url)));
    if let Some(f) = &file {
        if let Ok(bytes) = std::fs::read(f) {
            match decode(&bytes) {
                Some(img) => return Some(img),
                // cut short or damaged: fetch it again
                None => {
                    let _ = std::fs::remove_file(f);
                }
            }
        }
    }
    let resp = ureq::get(url).timeout(std::time::Duration::from_secs(30)).call().ok()?;
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut resp.into_reader().take(64 << 20), &mut bytes).ok()?;
    let img = decode(&bytes)?;
    if let Some(f) = file {
        let _ = poe_tracker_core::store::write_atomic(&f, &bytes);
    }
    Some(img)
}

use std::io::Read as _;

fn start(url: &str, c: &mut Cache) {
    match c.sources.get(url) {
        Some(State::Failed(at)) if at.elapsed() >= RETRY => {}
        Some(State::Dropped) | None => {}
        Some(_) => return,
    }
    c.sources.insert(url.to_string(), State::Loading);
    let tx = c.jobs.get_or_insert_with(|| {
        let (tx, rx) = mpsc::channel::<String>();
        let rx = Arc::new(Mutex::new(rx));
        // a few loaders: the tree's seven sheets and a page of gems load side by side
        for _ in 0..6 {
            let rx = rx.clone();
            std::thread::spawn(move || loop {
                let Ok(url) = rx.lock().unwrap_or_else(|e| e.into_inner()).recv() else { return };
                let img = fetch(&url);
                lock().sources.insert(url, img.map_or_else(|| State::Failed(Instant::now()), |i| State::Ready(i, Instant::now())));
                if let Some(n) = NOTIFY.get() {
                    n();
                }
            });
        }
        // and one that lets go of the sources nothing has been cut from lately
        std::thread::spawn(|| loop {
            std::thread::sleep(IDLE / 2);
            let mut c = lock();
            let mut freed = false;
            for s in c.sources.values_mut() {
                if matches!(s, State::Ready(_, used) if used.elapsed() >= IDLE) {
                    *s = State::Dropped;
                    freed = true;
                }
            }
            drop(c);
            if freed {
                give_back();
            }
        });
        tx
    });
    let _ = tx.send(url.to_string());
}

/// The source picture, once loaded (starts loading it otherwise).
pub fn source(url: &str) -> Option<Arc<RgbaImage>> {
    let mut c = lock();
    match c.sources.get_mut(url) {
        Some(State::Ready(i, used)) => {
            *used = Instant::now();
            Some(i.clone())
        }
        Some(State::Loading) => None,
        Some(State::Failed(_) | State::Dropped) | None => {
            start(url, &mut c);
            None
        }
    }
}

/// Whether the source at `url` has loaded (and may since have been let go of: it's on the
/// disk); starts loading it otherwise.
pub fn loaded(url: &str) -> bool {
    let mut c = lock();
    match c.sources.get(url) {
        Some(State::Ready(..) | State::Dropped) => true,
        Some(State::Loading) => false,
        Some(State::Failed(_)) | None => {
            start(url, &mut c);
            false
        }
    }
}

pub fn to_render(img: RgbaImage) -> Arc<RenderImage> {
    let mut img = img;
    // GPUI draws BGRA
    for p in img.pixels_mut() {
        p.0.swap(0, 2);
    }
    Arc::new(RenderImage::new(vec![Frame::new(img)]))
}

/// A picture made from the source at `url` by `make` and kept under `key`: None until the
/// source has loaded, and when it failed or `make` gave nothing.
pub fn made(key: &str, url: &str, make: impl FnOnce(&RgbaImage) -> Option<RgbaImage>) -> Option<Arc<RenderImage>> {
    if let Some(m) = lock().made.get(key) {
        return m.clone();
    }
    let src = source(url)?;
    let out = make(&src).map(to_render);
    lock().made.insert(key.to_string(), out.clone());
    out
}

/// The whole picture.
pub fn whole(url: &str) -> Option<Arc<RenderImage>> {
    made(url, url, |i| Some(i.clone()))
}

/// Many of GGG's gem pictures are a strip of frames side by side (the adornment, an empty
/// frame, the gem), which the game draws on top of each other: do the same.
pub fn gem(url: &str) -> Option<Arc<RenderImage>> {
    made(&format!("gem:{url}"), url, |i| {
        let (w, h) = i.dimensions();
        let n = (w as f32 / h.max(1) as f32).round() as u32;
        if n < 2 {
            return Some(i.clone());
        }
        let fw = w / n;
        let mut out = RgbaImage::new(fw, h);
        for k in 0..n {
            let part = image::imageops::crop_imm(i, k * fw, 0, fw, h).to_image();
            image::imageops::overlay(&mut out, &part, 0, 0);
        }
        Some(out)
    })
}

/// A flask's picture is three frames side by side: the first.
pub fn flask(url: &str) -> Option<Arc<RenderImage>> {
    made(&format!("flask:{url}"), url, |i| {
        let (w, h) = i.dimensions();
        Some(image::imageops::crop_imm(i, 0, 0, (w / 3).max(1), h).to_image())
    })
}

/// A rectangle cut from a sprite sheet, mirrored top to bottom when `flip`.
pub fn sprite(url: &str, rect: (u32, u32, u32, u32), flip: bool) -> Option<Arc<RenderImage>> {
    cut("sprite:", url, rect, flip)
}

/// The same, for the Tree section's art: let go of by `forget_tree` when the section closes.
pub fn tree_sprite(url: &str, rect: (u32, u32, u32, u32), flip: bool) -> Option<Arc<RenderImage>> {
    cut(TREE, url, rect, flip)
}

fn cut(tag: &str, url: &str, rect: (u32, u32, u32, u32), flip: bool) -> Option<Arc<RenderImage>> {
    let key = format!("{tag}{url}:{rect:?}:{flip}");
    made(&key, url, |i| {
        let (x, y, w, h) = rect;
        let (iw, ih) = i.dimensions();
        if x >= iw || y >= ih {
            return None;
        }
        let part = image::imageops::crop_imm(i, x, y, w.min(iw - x), h.min(ih - y)).to_image();
        Some(if flip { image::imageops::flip_vertical(&part) } else { part })
    })
}

/// Lets go of the Tree section's pieces (about 1,600 when the whole tree has shown), giving
/// back what the window should drop from the graphics card too.
pub fn forget_tree() -> Vec<Arc<RenderImage>> {
    let mut gone = Vec::new();
    lock().made.retain(|k, m| {
        let tree = k.starts_with(TREE);
        if tree {
            gone.extend(m.take());
        }
        !tree
    });
    gone
}

/// Drops pictures made for a window that's gone: they're cut again when next drawn.
pub fn forget_made() {
    lock().made.clear();
    give_back();
}

/// Hands memory just freed back to the system. Linux's allocator keeps it for the process
/// otherwise (macOS's and Windows' give big blocks back by themselves).
pub fn give_back() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        extern "C" {
            fn malloc_trim(pad: usize) -> i32;
        }
        // SAFETY: glibc's own call; it only returns free pages to the system
        unsafe {
            malloc_trim(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaving_the_tree_lets_go_of_its_pieces_only() {
        let pic = || Some(to_render(RgbaImage::new(2, 2)));
        {
            let mut c = lock();
            c.made.insert(format!("{TREE}sheet:(0, 0, 2, 2):false"), pic());
            c.made.insert(format!("{TREE}sheet:(2, 0, 2, 2):true"), None);
            c.made.insert("sprite:sheet:(0, 0, 2, 2):false".into(), pic());
            c.sources.insert("dropped".into(), State::Dropped);
        }
        // a let-go source still counts as loaded: it's on the disk
        assert!(loaded("dropped"));
        assert_eq!(forget_tree().len(), 1);
        let c = lock();
        assert!(c.made.keys().all(|k| !k.starts_with(TREE)));
        assert!(c.made.contains_key("sprite:sheet:(0, 0, 2, 2):false"));
    }

    #[test]
    fn picture_file_names_stay_the_same_across_builds() {
        // FNV-1a's published test values: a change here would fetch every picture again
        assert_eq!(super::disk_name(""), "cbf29ce484222325");
        assert_eq!(super::disk_name("a"), "af63dc4c8601ec8c");
    }
}
