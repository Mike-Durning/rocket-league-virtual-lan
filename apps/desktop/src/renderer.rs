pub fn configure(options: &mut eframe::WgpuConfiguration) {
    use eframe::{egui_wgpu::WgpuSetup, wgpu};
    if let WgpuSetup::CreateNew(setup) = &mut options.wgpu_setup {
        #[cfg(windows)]
        {
            setup.instance_descriptor.backends = wgpu::Backends::DX12 | wgpu::Backends::VULKAN;
        }
        #[cfg(target_arch = "wasm32")]
        {
            setup.instance_descriptor.backends = wgpu::Backends::BROWSER_WEBGPU;
        }
        let previous = setup.device_descriptor.clone();
        setup.device_descriptor = std::sync::Arc::new(move |adapter| wgpu::DeviceDescriptor {
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..previous(adapter)
        });
    }
}
