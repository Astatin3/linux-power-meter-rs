use battery::{Manager, units::power::watt};
use nvml_wrapper::Nvml;

mod nvml;
mod rapl;
mod rapl_power_direct;

type Error = Box<dyn std::error::Error>;
const TIME_DELTA_SECS: f32 = 0.1;

fn main() -> Result<(), Error> {
    let manager = Manager::new()?;
    let batteries = manager.batteries()?;

    let mut total_usage: f32 = 0.;

    println!("Batteries:");
    // let total_usage = batteries
    //     .enumerate()
    //     .map(|(i, bat)| -> Result<f32, Error> {
    //         let bat = bat?;

    //         print!("-- Bat{i} = ");

    //         match bat.state() {
    //             battery::State::Unknown => println!("Unknown"),
    //             battery::State::Charging => println!("Charging (No power draw)"),
    //             battery::State::Discharging => {
    //                 let rate = bat.energy_rate().get::<watt>();
    //                 println!("Discharging, {rate}W");
    //                 return Ok(rate);
    //             }
    //             battery::State::Empty => println!("Empty"),
    //             battery::State::Full => println!("Full"),
    //             _ => todo!(),
    //         }

    //         Err("Could not get battery discharge rate".into())
    //     })
    //     .map(|res| match res {
    //         Ok(rate) => rate,
    //         Err(e) => {
    //             println!("{e}:?");
    //             panic!("Not all batteries could be metered!")
    //         }
    //     })
    //     .sum::<f32>();

    for (i, bat) in batteries.enumerate() {
        let bat = bat?;

        print!("-- Bat{i} = ");

        match bat.state() {
            battery::State::Unknown => println!("Unknown"),
            battery::State::Charging => println!("Charging (No power draw)"),
            battery::State::Discharging => {
                let rate = bat.energy_rate().get::<watt>();
                println!("Discharging, {rate}W");
                // return Ok(rate);
                total_usage += rate;
                continue;
            }
            battery::State::Empty => println!("Empty"),
            battery::State::Full => println!("Full"),
            _ => todo!(),
        }

        println!("All batteries are not in the discharging state!");
        // panic!()
    }

    if let Ok(nvml) = Nvml::init() {
        println!("NVML Devices:");
        let device_count = nvml.device_count()?;
        for n in 0..device_count {
            let device = nvml.device_by_index(n)?;
            // device.power
            let power_w = device.power_usage()? as f32 / 1000.;

            print!("-- Dev {n} = {power_w}W");
            if let Ok(limit) = device.power_management_limit() {
                let limit_w = limit as f32 / 1000.;
                print!(" (Limited to {limit_w}W)")
            }
            print!("\n");

            total_usage -= power_w;
        }
    } else {
        println!("No NVML Devices");
    }

    println!("RAPL:");
    for (cpu_power_type, wattage) in rapl::get_cpu_power()? {
        println!("-- {cpu_power_type:?}, {wattage}W");
        total_usage -= wattage;
    }

    if let Ok(power) = rapl_power_direct::calculate_power() {
        // let power = ;
        println!("RAPL Package Power:  {power}W",);
    }

    println!("## Unaccounted: {total_usage}");

    Ok(())
}
