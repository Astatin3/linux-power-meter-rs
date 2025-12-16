use std::fs;
use std::io;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use crate::TIME_DELTA_SECS;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RAPLPowerID {
    Package(usize),       // intel-rapl:N
    Core(usize),          // intel-rapl:N:0
    Uncore(usize),        // intel-rapl:N:1
    DRAM(usize),          // intel-rapl:N:2
    Other(usize, String), // intel-rapl:N:X (unknown subdomains)
}

impl RAPLPowerID {
    fn from_path(path_str: &str) -> Option<Self> {
        if !path_str.starts_with("intel-rapl:") {
            return None;
        }

        let parts: Vec<&str> = path_str.strip_prefix("intel-rapl:")?.split(':').collect();

        match parts.len() {
            1 => {
                // intel-rapl:N (Package)
                let cpu_id = parts[0].parse::<usize>().ok()?;
                Some(RAPLPowerID::Package(cpu_id))
            }
            2 => {
                // intel-rapl:N:X (Subdomain)
                let cpu_id = parts[0].parse::<usize>().ok()?;
                let subdomain = parts[1];

                match subdomain {
                    "0" => Some(RAPLPowerID::Core(cpu_id)),
                    "1" => Some(RAPLPowerID::Uncore(cpu_id)),
                    "2" => Some(RAPLPowerID::DRAM(cpu_id)),
                    _ => Some(RAPLPowerID::Other(cpu_id, subdomain.to_string())),
                }
            }
            _ => None,
        }
    }

    fn to_path(&self) -> PathBuf {
        let path_str = match self {
            RAPLPowerID::Package(id) => format!("intel-rapl:{}", id),
            RAPLPowerID::Core(id) => format!("intel-rapl:{}:0", id),
            RAPLPowerID::Uncore(id) => format!("intel-rapl:{}:1", id),
            RAPLPowerID::DRAM(id) => format!("intel-rapl:{}:2", id),
            RAPLPowerID::Other(id, sub) => format!("intel-rapl:{}:{}", id, sub),
        };
        PathBuf::from("/sys/class/powercap")
            .join(path_str)
            .join("energy_uj")
    }

    fn display_name(&self) -> String {
        match self {
            RAPLPowerID::Package(id) => format!("Package {}", id),
            RAPLPowerID::Core(id) => format!("Core {} (Package {})", id, id),
            RAPLPowerID::Uncore(id) => format!("Uncore {} (Package {})", id, id),
            RAPLPowerID::DRAM(id) => format!("DRAM {} (Package {})", id, id),
            RAPLPowerID::Other(id, sub) => format!("Unknown-{} (Package {})", sub, id),
        }
    }
}

fn list_rapl_domains() -> io::Result<Vec<RAPLPowerID>> {
    let powercap_dir = "/sys/class/powercap";
    let mut domains = Vec::new();

    let entries = fs::read_dir(powercap_dir)?;

    for entry in entries {
        let entry = entry?;
        let filename = entry.file_name();
        let filename_str = filename.to_string_lossy();

        if let Some(power_id) = RAPLPowerID::from_path(&filename_str) {
            let energy_file = entry.path().join("energy_uj");
            if energy_file.exists() {
                domains.push(power_id);
            }
        }
    }

    domains.sort_by_key(|d| match d {
        RAPLPowerID::Package(id) => (*id, 0),
        RAPLPowerID::Core(id) => (*id, 1),
        RAPLPowerID::Uncore(id) => (*id, 2),
        RAPLPowerID::DRAM(id) => (*id, 3),
        RAPLPowerID::Other(id, _) => (*id, 99),
    });

    Ok(domains)
}

fn read_cpu_energy(power_id: &RAPLPowerID) -> io::Result<u64> {
    let path = power_id.to_path();
    let content = fs::read_to_string(&path)?;
    content
        .trim()
        .parse::<u64>()
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

pub fn get_cpu_power() -> Result<Vec<(RAPLPowerID, f32)>, crate::Error> {
    // println!("Reading CPU power consumption from RAPL interface...\n");

    let domains = list_rapl_domains()?;

    if domains.is_empty() {
        println!("No RAPL energy readings found.");
        println!("This may indicate:");
        println!("  - No Intel RAPL support on this system");
        println!("  - Insufficient permissions (try running with sudo)");
        println!("  - The intel_rapl kernel module is not loaded");
        panic!()
    }

    // Take initial readings
    let mut initial_readings = Vec::new();
    for domain in &domains {
        match read_cpu_energy(domain) {
            Ok(energy) => initial_readings.push((domain.clone(), energy)),
            Err(e) => {
                eprintln!("Warning: Failed to read {}: {}", domain.display_name(), e);
                panic!()
            }
        }
    }

    // Wait 1 second
    thread::sleep(Duration::from_secs_f32(TIME_DELTA_SECS));

    // Take final readings and calculate power
    // for  in initial_readings {
    Ok(initial_readings
        .into_iter()
        .map(|(domain, initial_energy)| match read_cpu_energy(&domain) {
            Ok(final_energy) => {
                let energy_diff = if final_energy >= initial_energy {
                    final_energy - initial_energy
                } else {
                    (u64::MAX - initial_energy) + final_energy
                };

                let power_watts = energy_diff as f32 / (TIME_DELTA_SECS * 1_000_000.0);

                (domain, power_watts)
            }
            Err(e) => {
                eprintln!(
                    "Error reading final energy for {}: {}",
                    domain.display_name(),
                    e
                );
                panic!();
            }
        })
        .collect())
}
