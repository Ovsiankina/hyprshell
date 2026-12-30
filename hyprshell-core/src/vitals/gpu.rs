//! The gpu through NVML, the library behind `nvidia-smi`. `nvml-wrapper`
//! opens `libnvidia-ml.so.1` at run time, and only on the first reading: a
//! shell that does not show gpu never loads it, and a machine without it
//! asks the kernel instead: see `drm`.

use super::drm::Drm;
use nvml_wrapper::Nvml;
use nvml_wrapper::device::Device;
use nvml_wrapper::enum_wrappers::device::{Clock, PcieUtilCounter, TemperatureSensor};
use std::path::Path;
use std::sync::OnceLock;

/// Started once, tried once, never shut down: NVML opens a file at each start
/// that its shutdown does not close.
static NVML: OnceLock<Option<Nvml>> = OnceLock::new();

#[derive(Debug)]
pub(crate) enum Gpu {
    /// NVIDIA's if there is one, else what the kernel knows: looked for once.
    Machine(OnceLock<Option<Drm>>),
    /// A test's machine has none.
    #[cfg(test)]
    Missing,
}

/// What the system panel shows of the gpu. A value the card or its driver
/// does not give is `None`.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Card {
    /// `RTX 5070`: without the maker and the family.
    pub name: String,
    /// Percent.
    pub load: Option<f32>,
    /// Degrees Celsius.
    pub temperature: Option<u32>,
    pub watts: Option<f32>,
    /// Bytes: used, and all there is.
    pub vram: Option<(u64, u64)>,
    pub core_mhz: Option<u32>,
    pub memory_mhz: Option<u32>,
    /// Percent. 0 when the card stopped it.
    pub fan: Option<u32>,
    /// Percent.
    pub encoder: Option<u32>,
    pub decoder: Option<u32>,
    /// Bytes per second.
    pub pcie_in: Option<u64>,
    pub pcie_out: Option<u64>,
}

impl Default for Gpu {
    fn default() -> Self {
        Gpu::Machine(OnceLock::new())
    }
}

impl Gpu {
    /// Everything the panel shows. Blocks for about 40 ms: the driver counts
    /// the pcie traffic of 20 ms, once in and once out.
    pub fn card(&self) -> Option<Card> {
        let Some(gpu) = self.nvidia() else { return self.drm().map(Drm::card) };
        let name = gpu.name().unwrap_or_default();
        let name = name.strip_prefix("NVIDIA ").unwrap_or(&name);
        let pcie = |way| gpu.pcie_throughput(way).ok().map(|kb| u64::from(kb) * 1024);
        Some(Card {
            name: name.strip_prefix("GeForce ").unwrap_or(name).to_string(),
            load: gpu.utilization_rates().ok().map(|rates| rates.gpu.min(100) as f32),
            temperature: gpu.temperature(TemperatureSensor::Gpu).ok(),
            watts: gpu.power_usage().ok().map(|milliwatts| milliwatts as f32 / 1000.0),
            vram: gpu.memory_info().ok().map(|m| (m.used, m.total)),
            core_mhz: gpu.clock_info(Clock::Graphics).ok(),
            memory_mhz: gpu.clock_info(Clock::Memory).ok(),
            fan: gpu.fan_speed(0).ok(),
            encoder: gpu.encoder_utilization().ok().map(|u| u.utilization),
            decoder: gpu.decoder_utilization().ok().map(|u| u.utilization),
            pcie_in: pcie(PcieUtilCounter::Receive),
            pcie_out: pcie(PcieUtilCounter::Send),
        })
    }

    /// Load in percent, as NVML averages it over its own last sample period.
    // shortcut: one gpu, the first NVIDIA one before any other.
    pub fn load(&self) -> Option<f32> {
        let Some(gpu) = self.nvidia() else { return self.drm()?.load() };
        gpu.utilization_rates().ok().map(|rates| rates.gpu.min(100) as f32)
    }

    /// Percent, 0 when the card stopped it.
    pub fn fan(&self) -> Option<u32> {
        self.nvidia()?.fan_speed(0).ok()
    }

    fn nvidia(&self) -> Option<Device<'static>> {
        #[cfg(test)]
        if matches!(self, Gpu::Missing) {
            return None;
        }
        let start = || Nvml::init().map_err(|error| tracing::info!("no NVIDIA gpu: nvml did not start: {error}")).ok();
        NVML.get_or_init(start).as_ref()?.device_by_index(0).ok()
    }

    fn drm(&self) -> Option<&Drm> {
        match self {
            Gpu::Machine(found) => found.get_or_init(|| Drm::find(Path::new("/"))).as_ref(),
            #[cfg(test)]
            Gpu::Missing => None,
        }
    }
}
