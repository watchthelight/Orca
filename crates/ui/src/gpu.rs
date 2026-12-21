// <wtl> project: orca | file: crates/ui/src/gpu.rs | author: watchthelight </wtl>
//! Skia on Direct3D 12: the graphics card draws, as it does in WebView2, where edges are
//! smoothed by the card's path renderers and not by the processor's. The window draws into
//! its swap chain's buffers; a picture for a comparison is drawn into a surface of its own
//! and read back.
#![allow(unsafe_code)]

use skia_safe as sk;
use windows_gpu::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
use windows_gpu::Win32::Graphics::Direct3D12::{
    D3D12CreateDevice, ID3D12CommandQueue, ID3D12Device,
};
use windows_gpu::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ADAPTER_FLAG, DXGI_ADAPTER_FLAG_NONE, DXGI_ADAPTER_FLAG_SOFTWARE,
    IDXGIAdapter1, IDXGIFactory4,
};

/// Why the graphics card could not be used.
#[derive(Debug)]
pub struct NoCard(pub String);

impl std::fmt::Display for NoCard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Direct3D 12: {}", self.0)
    }
}

impl std::error::Error for NoCard {}

/// The graphics card and Skia's context on it.
pub struct Card {
    pub factory: IDXGIFactory4,
    pub adapter: IDXGIAdapter1,
    pub device: ID3D12Device,
    pub queue: ID3D12CommandQueue,
    pub context: sk::gpu::DirectContext,
    /// The adapter's name, for the record of a measurement.
    pub name: String,
}

impl std::fmt::Debug for Card {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Card").field("name", &self.name).finish_non_exhaustive()
    }
}

/// The name of the card the program draws with, once one is chosen ([`Card::new`]).
static CHOSEN: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// The name of the card the program draws with, if it has chosen one.
pub fn chosen() -> Option<&'static str> {
    CHOSEN.get().map(String::as_str)
}

impl Card {
    /// The first hardware adapter that can do Direct3D 12. A debug probe can name
    /// one explicitly on hybrid machines without changing Windows graphics settings.
    pub fn new() -> Result<Self, NoCard> {
        #[cfg(debug_assertions)]
        let requested = std::env::var("ORCA_DEV_ADAPTER").ok().filter(|name| !name.is_empty());
        let failed =
            |what: &str, error: windows_gpu::core::Error| NoCard(format!("{what}: {error}"));
        // SAFETY: a plain COM call with no arguments that point anywhere.
        let factory: IDXGIFactory4 =
            unsafe { CreateDXGIFactory1() }.map_err(|e| failed("no DXGI factory", e))?;
        let mut index = 0;
        let (adapter, device, name) = loop {
            // SAFETY: a plain COM call; it fails past the last adapter.
            let adapter =
                unsafe { factory.EnumAdapters1(index) }.map_err(|e| failed("no adapter", e))?;
            index += 1;
            // SAFETY: a plain COM call on the adapter just received.
            let description =
                unsafe { adapter.GetDesc1() }.map_err(|e| failed("no adapter description", e))?;
            if (DXGI_ADAPTER_FLAG(description.Flags as _) & DXGI_ADAPTER_FLAG_SOFTWARE)
                != DXGI_ADAPTER_FLAG_NONE
            {
                continue;
            }
            let name = String::from_utf16_lossy(&description.Description)
                .trim_end_matches('\0')
                .to_string();
            #[cfg(debug_assertions)]
            if requested.as_ref().is_some_and(|wanted| !name.eq_ignore_ascii_case(wanted)) {
                continue;
            }
            let mut device: Option<ID3D12Device> = None;
            // SAFETY: `device` outlives the call that fills it.
            if unsafe { D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_11_0, &mut device) }.is_ok()
                && let Some(device) = device
            {
                break (adapter, device, name);
            }
        };
        // SAFETY: a plain COM call with a description that lives for the call.
        let queue: ID3D12CommandQueue = unsafe { device.CreateCommandQueue(&Default::default()) }
            .map_err(|e| failed("no command queue", e))?;
        let backend = sk::gpu::d3d::BackendContext {
            adapter: adapter.clone(),
            device: device.clone(),
            queue: queue.clone(),
            memory_allocator: None,
            protected_context: sk::gpu::Protected::No,
        };
        // SAFETY: the adapter, device and queue belong together and are kept with the context.
        let context = unsafe { sk::gpu::direct_contexts::make_d3d(&backend, None) }
            .ok_or_else(|| NoCard("Skia could not make a context".into()))?;
        let _ = CHOSEN.set(name.clone());
        Ok(Self { factory, adapter, device, queue, context, name })
    }

    /// Include the driver's removal reason when the device was lost.
    pub(crate) fn failure(&self, detail: &str) -> NoCard {
        // SAFETY: a plain query on this card's live device.
        match unsafe { self.device.GetDeviceRemovedReason() } {
            Ok(()) => NoCard(format!("{}: {detail}", self.name)),
            Err(reason) => NoCard(format!("{}: {detail}, device removed: {reason}", self.name)),
        }
    }

    /// Draws a picture of `width` by `height` pixels on the card and gives back its pixels,
    /// four bytes each in red, green, blue and alpha order.
    /// `samples` is how many samples each pixel has: 4 is what WebView2 draws its pages with,
    /// which shows in every smoothed edge as coverage in quarters.
    pub fn picture(
        &mut self,
        width: i32,
        height: i32,
        samples: usize,
        draw: impl FnOnce(&sk::Canvas),
    ) -> Result<Vec<u8>, NoCard> {
        let info = sk::ImageInfo::new(
            (width, height),
            sk::ColorType::RGBA8888,
            sk::AlphaType::Premul,
            None,
        );
        let mut surface = sk::gpu::surfaces::render_target(
            &mut self.context,
            sk::gpu::Budgeted::No,
            &info,
            samples,
            sk::gpu::SurfaceOrigin::TopLeft,
            Some(&crate::text::surface_props()),
            false,
            None,
        )
        .ok_or_else(|| NoCard("no surface on the card".into()))?;
        draw(surface.canvas());
        self.context
            .flush_and_submit()
            .map_err(|_| NoCard("the drawing could not be sent to the card".into()))?;
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        if !surface.read_pixels(&info, &mut pixels, (width * 4) as usize, (0, 0)) {
            return Err(NoCard("the picture could not be read back".into()));
        }
        Ok(pixels)
    }
}
