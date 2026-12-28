//! Gpu load through NVML, the library behind `nvidia-smi`. `nvml-wrapper`
//! opens `libnvidia-ml.so.1` at run time, and only on the first reading: a
//! shell that does not show gpu never loads it, and a machine without it
//! reads `None`.

use nvml_wrapper::Nvml;

#[derive(Debug, Default)]
pub(crate) enum Gpu {
    #[default]
    Untried,
    /// Tried once and failed. Not tried again: opening a library every
    /// second is not idle.
    Missing,
    // Boxed: the table of NVML symbols is 12 kB.
    Ready(Box<Nvml>),
}

impl Gpu {
    /// Load in percent, as NVML averages it over its own last sample period.
    // shortcut: the first NVIDIA gpu only, and no other vendor. amdgpu and
    // i915 have `gpu_busy_percent` in sysfs when someone needs them.
    pub fn load(&mut self) -> Option<f32> {
        if matches!(self, Gpu::Untried) {
            *self = match Nvml::init() {
                Ok(nvml) => Gpu::Ready(Box::new(nvml)),
                Err(error) => {
                    tracing::info!("no gpu load: nvml did not start: {error}");
                    Gpu::Missing
                }
            };
        }
        let Gpu::Ready(nvml) = self else { return None };
        let rates = nvml.device_by_index(0).and_then(|gpu| gpu.utilization_rates()).ok()?;
        Some(rates.gpu.min(100) as f32)
    }
}
