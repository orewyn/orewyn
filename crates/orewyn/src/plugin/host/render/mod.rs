//! The thread that draws the pictures of `host:images`. A picture can cost seconds, so it is
//! never drawn in a tick
//! ([ADR-0234](../../../../docs/adr/ADR-0234-plugins-render-pictures-beside-the-tick.md)).

mod camera;
mod colour;
mod raycast;

use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread;
use std::time::Duration;

use crate::kernel::Scene;
use crate::model::{EdgeLink, HostReply};
use orewyn_shared::world::BlockRegistry;
use orewyn_shared::world::images::{View, encode_rendered};

use colour::Paints;

/// Pictures that wait for the thread. Each holds the chunks it draws.
const QUEUE: usize = 64;

/// One picture to draw, with the reply that waits for it.
pub(crate) struct Picture {
    pub(crate) scene: Scene,
    pub(crate) view: View,
    pub(crate) reply: HostReply,
}

/// The way to the render thread. The default has none.
#[derive(Default)]
pub struct Renderer {
    jobs: Option<SyncSender<Picture>>,
}

impl Renderer {
    /// Starts the thread; the pictures go to the kernel through `link`. The thread ends when
    /// the renderer is dropped.
    ///
    /// # Errors
    ///
    /// When the thread cannot start.
    pub fn new(link: EdgeLink) -> std::io::Result<Self> {
        let (jobs, waiting) = sync_channel(QUEUE);
        crate::kernel::spawn_thread("orewyn-render", move || run(&waiting, &link))?;
        Ok(Self { jobs: Some(jobs) })
    }

    pub(crate) fn submit(&self, picture: Picture) -> Result<(), String> {
        match &self.jobs {
            Some(jobs) => jobs
                .try_send(picture)
                .map_err(|_| "the renderer is busy".to_owned()),
            None => Ok(()),
        }
    }
}

// ponytail: one thread for all pictures; split the rows over the job pool when it lags.
fn run(waiting: &Receiver<Picture>, link: &EdgeLink) {
    let mut cached: Option<(Arc<BlockRegistry>, Paints)> = None;
    for picture in waiting {
        let registry = &picture.scene.registry;
        if !matches!(&cached, Some((of, _)) if Arc::ptr_eq(of, registry)) {
            cached = Some((Arc::clone(registry), Paints::of(registry)));
        }
        let Some((_, paints)) = &cached else {
            continue;
        };
        let pixels = raycast::draw(&picture.view, &picture.scene.chunks, paints);
        let mut reply = Box::new(picture.reply);
        reply.bytes = encode_rendered(&png_of(&picture.view, &pixels));
        // A plugin waits for the reply, so a full queue is tried again.
        while let Err(back) = link.rendered(reply) {
            reply = back;
            thread::sleep(Duration::from_millis(5));
        }
    }
}

/// `pixels` (RGB, row by row) as a PNG file.
fn png_of(view: &View, pixels: &[u8]) -> Result<Vec<u8>, String> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, view.width, view.height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut w| w.write_image_data(pixels).and_then(|()| w.finish()))
        .map_err(|e| format!("the picture could not be written: {e}"))?;
    Ok(file)
}
