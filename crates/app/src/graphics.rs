//! Motores gráficos, del más ligero al que funciona en cualquier equipo.

use std::sync::Arc;

use eframe::egui_wgpu::{WgpuSetup, WgpuSetupCreateNew};

/// Orden en que se prueban. Si uno falla antes de dibujar, el residente pasa al siguiente.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Graphics {
    OpenGl,
    /// Para controladores sin un OpenGL usable: máquinas virtuales, escritorio remoto…
    DirectX,
    /// Dibuja con el procesador. Viene con Windows y no necesita tarjeta gráfica.
    Software,
}

/// Motores que se deben saltar, separados por comas: `opengl,directx`.
pub const SKIP_VARIABLE: &str = "BKNSHOT_SKIP_GRAPHICS";

impl Graphics {
    pub const ALL: [Self; 3] = [Self::OpenGl, Self::DirectX, Self::Software];

    pub fn name(self) -> &'static str {
        match self {
            Self::OpenGl => "opengl",
            Self::DirectX => "directx",
            Self::Software => "software",
        }
    }
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|g| g.name() == name)
    }
    pub fn next(self) -> Option<Self> {
        let at = Self::ALL.iter().position(|g| *g == self)?;
        Self::ALL.get(at + 1).copied()
    }
    pub fn skipped(self) -> bool {
        std::env::var(SKIP_VARIABLE).is_ok_and(|v| v.split(',').any(|n| n.trim() == self.name()))
    }

    pub fn configure(self, options: &mut eframe::NativeOptions) {
        if self == Self::OpenGl {
            options.renderer = eframe::Renderer::Glow;
            return;
        }
        options.renderer = eframe::Renderer::Wgpu;
        let mut setup = WgpuSetupCreateNew::without_display_handle();
        setup.instance_descriptor.backends = wgpu::Backends::DX12;
        // Sin esto se espera un segundo por fotograma a una ventana que aún no se muestra.
        setup.instance_descriptor.backend_options.dx12.latency_waitable_object =
            wgpu::wgt::Dx12UseFrameLatencyWaitableObject::None;
        // Dibujar una captura no justifica despertar la gráfica potente de un portátil.
        setup.power_preference = wgpu::PowerPreference::LowPower;
        if self == Self::Software {
            // Cada fotograma es lento: mejor no acumular atrasados al mover el puntero.
            options.wgpu_options.surface.desired_maximum_frame_latency = Some(1);
            setup.native_adapter_selector = Some(Arc::new(|adapters, _| {
                let cpu = |a: &&wgpu::Adapter| a.get_info().device_type == wgpu::DeviceType::Cpu;
                adapters.iter().find(cpu).cloned().ok_or_else(|| "sin adaptador por software".into())
            }));
        }
        // El límite por defecto (8192) no alcanza para varios monitores: se pide el real.
        setup.device_descriptor = Arc::new(|adapter| wgpu::DeviceDescriptor {
            label: Some("bknshot"),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        });
        options.wgpu_options.wgpu_setup = WgpuSetup::CreateNew(setup);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chain_visits_every_engine_once() {
        let chain: Vec<_> = std::iter::successors(Some(Graphics::OpenGl), |g| g.next()).collect();
        assert_eq!(chain, Graphics::ALL);
        assert!(chain.iter().all(|g| Graphics::from_name(g.name()) == Some(*g)));
    }
}
