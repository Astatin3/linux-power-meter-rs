use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::thread;
use std::time::Duration;
// use x86::msr::{MSR_PKG_ENERGY_STATUS, MSR_RAPL_POWER_UNIT, rdmsr};

use crate::{Error, TIME_DELTA_SECS};

const MSR_RAPL_POWER_UNIT: u64 = 0x606;
const MSR_PKG_ENERGY_STATUS: u64 = 0x611;

/// Read an MSR register via /dev/cpu/*/msr
fn read_msr(cpu: usize, msr: u64) -> Result<u64, std::io::Error> {
    let path = format!("/dev/cpu/{}/msr", cpu);
    let mut file = File::open(&path)?;

    // Seek to the MSR offset
    file.seek(SeekFrom::Start(msr))?;

    // Read 8 bytes (u64)
    let mut buffer = [0u8; 8];
    file.read_exact(&mut buffer)?;

    Ok(u64::from_ne_bytes(buffer))
}

/// Calculate the energy unit from MSR_RAPL_POWER_UNIT
fn get_energy_unit(cpu: usize) -> Result<f32, std::io::Error> {
    let power_unit = read_msr(cpu, MSR_RAPL_POWER_UNIT)?;
    // Energy unit is in bits 12:8
    let energy_unit_bits = (power_unit >> 8) & 0x1F;
    // Energy unit = 1 / 2^(energy_unit_bits) Joules
    Ok(1.0 / (1u64 << energy_unit_bits) as f32)
}

/// Read the current energy counter value
fn read_energy_counter(cpu: usize) -> Result<u64, std::io::Error> {
    read_msr(cpu, MSR_PKG_ENERGY_STATUS)
}

/// Calculate power consumption over a time interval
/// Returns power in Watts
pub fn calculate_power() -> Result<f32, Error> {
    let cpu = 0;

    let energy_unit = get_energy_unit(cpu)?;

    // Read initial energy
    let energy_start = read_energy_counter(cpu)?;

    // Wait for the specified duration
    thread::sleep(Duration::from_secs_f32(TIME_DELTA_SECS));

    // Read final energy
    let energy_end = read_energy_counter(cpu)?;

    // Handle counter wraparound (32-bit counter)
    let energy_diff = if energy_end >= energy_start {
        energy_end - energy_start
    } else {
        // Counter wrapped around
        (u32::MAX as u64 - energy_start) + energy_end + 1
    };

    // Convert to Joules
    let energy_joules = energy_diff as f32 * energy_unit;

    // Calculate power (Watts = Joules / seconds)
    Ok(energy_joules / TIME_DELTA_SECS)
}
