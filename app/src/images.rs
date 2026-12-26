// Pictures from GGG's image server: gem and item art, the passive tree's sprite sheets and the
// Ascendancy portraits. Loaded when first drawn, never bundled (PRODUCT.md), and kept on disk so
// the next launch doesn't fetch them again. Until one has loaded the page draws without it.
use gpui::RenderImage;
use image::{Frame, RgbaImage};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{mpsc, Arc, Mutex, OnceLock};

enum State {
    Loading,
    Ready(Arc<RgbaImage>),
    Failed,
}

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
    Some(dirs::cache_dir()?.join("com.rodgons.poetracker").join("images"))
}

fn disk_name(url: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut h);
    format!("{:016x}", h.finish())
}

fn fetch(url: &str) -> Option<Vec<u8>> {
    let file = disk_dir().map(|d| d.join(disk_name(url)));
    if let Some(bytes) = file.as_ref().and_then(|f| std::fs::read(f).ok()) {
        return Some(bytes);
    }
    let resp = ureq::get(url).timeout(std::time::Duration::from_secs(30)).call().ok()?;
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut resp.into_reader().take(64 << 20), &mut bytes).ok()?;
    if let Some(f) = file {
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(f, &bytes);
    }
    Some(bytes)
}

use std::io::Read as _;

fn start(url: &str, c: &mut Cache) {
    if c.sources.contains_key(url) {
        return;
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
                let img = fetch(&url).and_then(|b| image::load_from_memory(&b).ok()).map(|i| Arc::new(i.to_rgba8()));
                lock().sources.insert(url, img.map_or(State::Failed, State::Ready));
                if let Some(n) = NOTIFY.get() {
                    n();
                }
            });
        }
        tx
    });
    let _ = tx.send(url.to_string());
}

/// The source picture, once loaded (starts loading it otherwise).
pub fn source(url: &str) -> Option<Arc<RgbaImage>> {
    let mut c = lock();
    match c.sources.get(url) {
        Some(State::Ready(i)) => Some(i.clone()),
        Some(_) => None,
        None => {
            start(url, &mut c);
            None
        }
    }
}

pub fn failed(url: &str) -> bool {
    matches!(lock().sources.get(url), Some(State::Failed))
}

/// Starts loading without drawing yet.
pub fn preload(url: &str) {
    let mut c = lock();
    start(url, &mut c);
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
    let key = format!("sprite:{url}:{rect:?}:{flip}");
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

/// Drops pictures made for a window that's gone, keeping the sources (they're cheap to cut again).
#[allow(dead_code)]
pub fn forget_made() {
    lock().made.clear();
}
