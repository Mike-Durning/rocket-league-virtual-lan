use eframe::egui;
use js_sys::{Promise, Uint8Array};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet, VecDeque},
    rc::Rc,
};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = globalThis, js_name = rlMapThumbnail, catch)]
    fn thumbnail(url: &str) -> Result<Promise, JsValue>;
}

type Images = Rc<RefCell<Vec<(String, Option<egui::ColorImage>)>>>;
pub struct Previews {
    images: Images,
    cache: HashMap<String, Option<egui::TextureHandle>>,
    recent: VecDeque<String>,
    pending: HashSet<String>,
    ctx: egui::Context,
}
impl Previews {
    pub fn new(ctx: egui::Context) -> Self {
        Self {
            images: Default::default(),
            cache: Default::default(),
            recent: Default::default(),
            pending: Default::default(),
            ctx,
        }
    }
    pub fn receive(&mut self, ctx: &egui::Context) {
        for (url, image) in self.images.borrow_mut().drain(..) {
            self.pending.remove(&url);
            self.recent.push_back(url.clone());
            self.cache.insert(
                url.clone(),
                image.map(|img| ctx.load_texture(url, img, egui::TextureOptions::LINEAR)),
            );
        }
        while self.recent.len() > 128 {
            if let Some(old) = self.recent.pop_front() {
                self.cache.remove(&old);
            }
        }
    }
    pub fn show(&mut self, ui: &mut egui::Ui, url: &Option<String>) {
        let size = egui::vec2(160., 90.);
        if let Some(url) = url {
            if let Some(Some(handle)) = self.cache.get(url) {
                ui.add(egui::Image::new(handle).fit_to_exact_size(size));
                return;
            }
            if self.pending.len() < 4
                && url.starts_with("https://")
                && !self.cache.contains_key(url)
                && self.pending.insert(url.clone())
            {
                let (images, ctx, url) = (self.images.clone(), self.ctx.clone(), url.clone());
                spawn_local(async move {
                    let bytes = match thumbnail(&url) {
                        Ok(p) => JsFuture::from(p).await.ok(),
                        Err(_) => None,
                    };
                    let image = bytes
                        .map(|b| Uint8Array::new(&b))
                        .filter(|b| b.length() == 160 * 90 * 4)
                        .map(|b| egui::ColorImage::from_rgba_unmultiplied([160, 90], &b.to_vec()));
                    images.borrow_mut().push((url, image));
                    ctx.request_repaint();
                });
            }
        }
        ui.allocate_space(size);
    }
}
