use eframe::egui;
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::mpsc,
};
struct Preview {
    url: String,
    image: Option<egui::ColorImage>,
}
pub struct Previews {
    request: mpsc::SyncSender<String>,
    result: mpsc::Receiver<Preview>,
    textures: HashMap<String, egui::TextureHandle>,
    pending: HashSet<String>,
    order: VecDeque<String>,
}
impl Previews {
    pub fn new(ctx: egui::Context) -> Self {
        let (tx, rx) = mpsc::sync_channel::<String>(32);
        let (result_tx, result) = mpsc::sync_channel(32);
        std::thread::spawn(move || {
            let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
            let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            let Ok(client) = reqwest::Client::builder()
                .https_only(true)
                .timeout(std::time::Duration::from_secs(15))
                .build()
            else {
                return;
            };
            while let Ok(url) = rx.recv() {
                let c = client.clone();
                let u = url.clone();
                let image = runtime
                    .block_on(async move {
                        let mut response = c.get(u).send().await?.error_for_status()?;
                        let mut bytes = vec![];
                        while let Some(chunk) = response.chunk().await? {
                            anyhow::ensure!(
                                bytes.len() + chunk.len() <= 8 * 1024 * 1024,
                                "Preview exceeds 8 MiB"
                            );
                            bytes.extend_from_slice(&chunk);
                        }
                        let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
                            .with_guessed_format()?;
                        let mut limits = image::Limits::default();
                        limits.max_alloc = Some(64 * 1024 * 1024);
                        limits.max_image_width = Some(8192);
                        limits.max_image_height = Some(8192);
                        reader.limits(limits);
                        let image = reader.decode()?.thumbnail(160, 90).to_rgba8();
                        Ok::<_, anyhow::Error>(egui::ColorImage::from_rgba_unmultiplied(
                            [image.width() as usize, image.height() as usize],
                            image.as_raw(),
                        ))
                    })
                    .ok();
                if result_tx.send(Preview { url, image }).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        Self {
            request: tx,
            result,
            textures: HashMap::new(),
            pending: HashSet::new(),
            order: VecDeque::new(),
        }
    }
    pub fn receive(&mut self, ctx: &egui::Context) {
        while let Ok(p) = self.result.try_recv() {
            if let Some(image) = p.image {
                self.textures.insert(
                    p.url.clone(),
                    ctx.load_texture(&p.url, image, egui::TextureOptions::LINEAR),
                );
                self.order.push_back(p.url);
                while self.order.len() > 128 {
                    if let Some(old) = self.order.pop_front() {
                        self.textures.remove(&old);
                        self.pending.remove(&old);
                    }
                }
            }
        }
    }
    pub fn show(&mut self, ui: &mut egui::Ui, url: &Option<String>) {
        let Some(url) = url else {
            ui.allocate_space(egui::vec2(160.0, 90.0));
            return;
        };
        if let Some(texture) = self.textures.get(url) {
            ui.add(egui::Image::new(texture).fit_to_exact_size(egui::vec2(160.0, 90.0)));
        } else {
            if self.pending.len() < 512
                && !self.pending.contains(url)
                && self.request.try_send(url.clone()).is_ok()
            {
                self.pending.insert(url.clone());
            }
            ui.allocate_ui(egui::vec2(160.0, 90.0), |ui| {
                ui.centered_and_justified(|ui| {
                    ui.label("Map preview");
                });
            });
        }
    }
}
