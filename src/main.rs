use std::env;
use std::io::{self, BufWriter, Write};
use std::process::ExitCode;

const DAY_SECONDS: u32 = 86_400;
const STEP_SECONDS: u32 = 5;
const IMAGE_BYTES: u32 = 12_000_000;
const DOWNLINK_BYTES_PER_SECOND: f64 = 2_000_000.0;
const BATTERY_CAPACITY_WH: f64 = 60.0;
const RESERVE_WH: f64 = 12.0;
const CAPTURE_WH: f64 = 1.0;
const SOLAR_WATTS: f64 = 70.0;
const BUS_WATTS: f64 = 22.0;
const RADIO_WATTS: f64 = 36.0;
const ORBIT: &str = include_str!("../data/sentinel1a-2024-01-02.csv");
const ORBIT_HEADER: &str = "seconds_since_2024-01-02T00:00:00Z,x_m,y_m,z_m";
const HELP: &str =
    "Usage: mission-control [--capture HH:MM] [--battery-wh WH] [--min-elevation DEG] [--csv]";

type Vector = [f64; 3];

fn dot(a: Vector, b: Vector) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn interpolate(a: Vector, b: Vector, fraction: f64) -> Vector {
    std::array::from_fn(|axis| a[axis] + (b[axis] - a[axis]) * fraction)
}

fn orbit_samples(csv: &str) -> Result<Vec<Vector>, &'static str> {
    let mut lines = csv.lines();
    if lines.next() != Some(ORBIT_HEADER) {
        return Err("Unexpected orbit header");
    }
    let mut samples = Vec::new();
    let mut expected_second = -8;
    for line in lines {
        let fields: Vec<_> = line.split(',').collect();
        if fields.len() != 4 || fields[0].parse::<i32>() != Ok(expected_second) {
            return Err("Unexpected orbit row or timestamp");
        }
        let mut position = [0.0_f64; 3];
        for (coordinate, field) in position.iter_mut().zip(&fields[1..]) {
            *coordinate = field.parse().map_err(|_| "Invalid orbit position")?;
            if !coordinate.is_finite() {
                return Err("Orbit coordinates must be finite");
            }
        }
        samples.push(position);
        expected_second += 10;
    }
    if expected_second != 86_412 {
        return Err("Orbit does not cover the complete UTC day");
    }
    Ok(samples)
}

fn position_at(samples: &[Vector], utc_second: f64) -> Vector {
    let offset = (utc_second + 8.0) / 10.0;
    let previous = offset.floor() as usize;
    interpolate(samples[previous], samples[previous + 1], offset.fract())
}

struct Station {
    position: Vector,
    up: Vector,
}

impl Station {
    fn geodetic(latitude: f64, longitude: f64, height_m: f64) -> Self {
        let (sin_lat, cos_lat) = latitude.to_radians().sin_cos();
        let (sin_lon, cos_lon) = longitude.to_radians().sin_cos();
        let eccentricity_squared = 0.006_694_379_990_141_316_5;
        let radius_m = 6_378_137.0 / (1.0 - eccentricity_squared * sin_lat * sin_lat).sqrt();
        Self {
            position: [
                (radius_m + height_m) * cos_lat * cos_lon,
                (radius_m + height_m) * cos_lat * sin_lon,
                (radius_m * (1.0 - eccentricity_squared) + height_m) * sin_lat,
            ],
            up: [cos_lat * cos_lon, cos_lat * sin_lon, sin_lat],
        }
    }

    fn elevation_degrees(&self, satellite: Vector) -> f64 {
        let line_of_sight = std::array::from_fn(|axis| satellite[axis] - self.position[axis]);
        (dot(line_of_sight, self.up) / dot(line_of_sight, line_of_sight).sqrt())
            .clamp(-1.0, 1.0)
            .asin()
            .to_degrees()
    }
}

fn sun_direction(utc_second: f64) -> Vector {
    // NASA JPL Horizons geocentric Sun vectors in ICRF kilometres at successive UTC midnights.
    let midnight = [
        2.738746327540132e7,
        -1.326060442371831e8,
        -5.748292226301376e7,
    ];
    let next_midnight = [
        2.995356130970755e7,
        -1.321377307173125e8,
        -5.728001785444535e7,
    ];
    let fraction = utc_second / f64::from(DAY_SECONDS);
    let sun = interpolate(midnight, next_midnight, fraction);
    // Approximate ICRF as mean-of-date and UTC as UT1 for this replay.
    let days_since_j2000 = 8_766.5 + fraction;
    let gmst_hours = (18.697_374_558 + 24.065_709_824_419_08 * days_since_j2000).rem_euclid(24.0);
    let (sin, cos) = (gmst_hours * 15.0).to_radians().sin_cos();
    let length = dot(sun, sun).sqrt();
    [
        (cos * sun[0] + sin * sun[1]) / length,
        (-sin * sun[0] + cos * sun[1]) / length,
        sun[2] / length,
    ]
}

fn in_eclipse(satellite: Vector, sun_unit: Vector) -> bool {
    let axial = dot(satellite, sun_unit);
    let earth_radius_m = 6_371_000.0_f64;
    axial < 0.0 && dot(satellite, satellite) - axial * axial < earth_radius_m.powi(2)
}

struct Spacecraft {
    battery_wh: f64,
    stored_bytes: u32,
    unserved_bus_wh: f64,
}

impl Spacecraft {
    fn capture(&mut self) -> bool {
        if self.battery_wh < RESERVE_WH + CAPTURE_WH {
            return false;
        }
        self.battery_wh -= CAPTURE_WH;
        self.stored_bytes += IMAGE_BYTES;
        true
    }

    fn step(&mut self, seconds: u32, eclipsed: bool, in_contact: bool) -> u32 {
        let hours = f64::from(seconds) / 3600.0;
        let solar_watts = if eclipsed { 0.0 } else { SOLAR_WATTS };
        let after_bus_wh = self.battery_wh + (solar_watts - BUS_WATTS) * hours;
        self.unserved_bus_wh += (-after_bus_wh).max(0.0);
        let mut sent_bytes = 0;
        if in_contact {
            let radio_budget_wh = (after_bus_wh - RESERVE_WH).max(0.0);
            let radio_seconds = (radio_budget_wh * 3600.0 / RADIO_WATTS).min(f64::from(seconds));
            sent_bytes = (radio_seconds * DOWNLINK_BYTES_PER_SECOND).floor() as u32;
            sent_bytes = sent_bytes.min(self.stored_bytes);
            self.stored_bytes -= sent_bytes;
        }
        let radio_wh = f64::from(sent_bytes) / DOWNLINK_BYTES_PER_SECOND * RADIO_WATTS / 3600.0;
        self.battery_wh = (after_bus_wh - radio_wh).clamp(0.0, BATTERY_CAPACITY_WH);
        sent_bytes
    }
}

struct Options {
    capture_second: u32,
    battery_wh: f64,
    min_elevation_degrees: f64,
    csv: bool,
}

impl Options {
    fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut options = Self {
            capture_second: 0,
            battery_wh: 35.0,
            min_elevation_degrees: 10.0,
            csv: false,
        };
        let mut args = args.into_iter();
        while let Some(flag) = args.next() {
            match flag.as_str() {
                "--capture" => {
                    let value = args.next().ok_or("--capture needs an HH:MM value")?;
                    options.capture_second = parse_clock(&value)?;
                }
                "--battery-wh" => {
                    options.battery_wh = number(&flag, args.next(), BATTERY_CAPACITY_WH)?;
                }
                "--min-elevation" => {
                    options.min_elevation_degrees = number(&flag, args.next(), 90.0)?;
                }
                "--csv" => options.csv = true,
                _ => return Err(format!("Unknown option {flag}")),
            }
        }
        Ok(options)
    }
}

fn parse_clock(value: &str) -> Result<u32, String> {
    let invalid = || format!("Invalid UTC capture time {value}. Use HH:MM");
    let (hours, minutes) = value.split_once(':').ok_or_else(invalid)?;
    if hours.len() != 2
        || minutes.len() != 2
        || !hours
            .bytes()
            .chain(minutes.bytes())
            .all(|byte| byte.is_ascii_digit())
    {
        return Err(invalid());
    }
    let hours: u32 = hours.parse().map_err(|_| invalid())?;
    let minutes: u32 = minutes.parse().map_err(|_| invalid())?;
    if hours >= 24 || minutes >= 60 {
        return Err(invalid());
    }
    Ok(hours * 3600 + minutes * 60)
}

fn number(flag: &str, value: Option<String>, max: f64) -> Result<f64, String> {
    value
        .and_then(|value| value.parse().ok())
        .filter(|value| (0.0..=max).contains(value))
        .ok_or_else(|| format!("{flag} needs a number from 0 to {max}"))
}

fn clock(second: u32) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        second / 3600,
        second / 60 % 60,
        second % 60
    )
}

struct Pass {
    start: u32,
    end: u32,
    peak_degrees: f64,
    sent_bytes: u32,
}

fn run(options: &Options, mut output: impl Write) -> Result<(), Box<dyn std::error::Error>> {
    let samples = orbit_samples(ORBIT)?;
    let station = Station::geodetic(-25.88779, 27.70851, 1553.0);
    let mut craft = Spacecraft {
        battery_wh: options.battery_wh,
        stored_bytes: 0,
        unserved_bus_wh: 0.0,
    };
    let mut passes: Vec<Pass> = Vec::new();
    let mut capture = "pending";
    let mut eclipse_seconds = 0;
    let mut minimum_battery = craft.battery_wh;
    let mut total_sent = 0;

    if options.csv {
        writeln!(output, "interval_start_utc,interval_end_utc,elevation_deg,eclipse,contact,capture,battery_wh,stored_bytes,sent_bytes")?;
    }
    for second in (0..DAY_SECONDS).step_by(STEP_SECONDS as usize) {
        let end = second + STEP_SECONDS;
        let midpoint = f64::from(second) + f64::from(STEP_SECONDS) / 2.0;
        let satellite = position_at(&samples, midpoint);
        let elevation = station.elevation_degrees(satellite);
        let eclipsed = in_eclipse(satellite, sun_direction(midpoint));
        let in_contact = elevation >= options.min_elevation_degrees;
        let mut capture_event = "";
        if second == options.capture_second {
            capture = if craft.capture() {
                "stored"
            } else {
                "battery_reserve"
            };
            capture_event = capture;
        }
        let sent = craft.step(STEP_SECONDS, eclipsed, in_contact);
        total_sent += sent;
        if eclipsed {
            eclipse_seconds += STEP_SECONDS;
        }
        minimum_battery = minimum_battery.min(craft.battery_wh);
        if in_contact {
            if let Some(pass) = passes.last_mut().filter(|pass| pass.end == second) {
                pass.end = end;
                pass.peak_degrees = pass.peak_degrees.max(elevation);
                pass.sent_bytes += sent;
            } else {
                passes.push(Pass {
                    start: second,
                    end,
                    peak_degrees: elevation,
                    sent_bytes: sent,
                });
            }
        }
        if options.csv {
            writeln!(
                output,
                "{},{},{elevation:.3},{eclipsed},{in_contact},{capture_event},{:.6},{},{sent}",
                clock(second),
                clock(end),
                craft.battery_wh,
                craft.stored_bytes
            )?;
        }
    }
    if !options.csv {
        writeln!(
            output,
            "2024-01-02 UTC | Sentinel-1A orbit | Hartebeesthoek replay"
        )?;
        writeln!(
            output,
            "Capture at {} UTC: {capture}",
            clock(options.capture_second)
        )?;
        writeln!(
            output,
            "Contact windows at or above {:.1} degrees: {}",
            options.min_elevation_degrees,
            passes.len()
        )?;
        for pass in passes {
            writeln!(
                output,
                "  {} to {} UTC | peak {:.1} deg | {} bytes sent",
                clock(pass.start),
                clock(pass.end),
                pass.peak_degrees,
                pass.sent_bytes
            )?;
        }
        writeln!(output, "Eclipse: {eclipse_seconds} s")?;
        writeln!(
            output,
            "Battery: minimum {minimum_battery:.3} Wh, final {:.3} Wh, unserved bus {:.3} Wh",
            craft.battery_wh, craft.unserved_bus_wh
        )?;
        writeln!(
            output,
            "Downlinked: {total_sent} bytes | Onboard: {} bytes",
            craft.stored_bytes
        )?;
    }
    output.flush()?;
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    if args.as_slice() == ["--help"] {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    let options = match Options::parse(args) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("{error}\n{HELP}");
            return ExitCode::from(2);
        }
    };
    match run(&options, BufWriter::new(io::stdout().lock())) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Replay failed: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_second_pass_leaves_two_megabytes() {
        let mut craft = Spacecraft {
            battery_wh: 35.0,
            stored_bytes: IMAGE_BYTES,
            unserved_bus_wh: 0.0,
        };
        assert_eq!(craft.step(5, true, true), 10_000_000);
        assert_eq!(craft.stored_bytes, 2_000_000);
        assert!((craft.battery_wh - (35.0 - 58.0 * 5.0 / 3600.0)).abs() < 1e-10);
    }

    #[test]
    fn battery_reserve_keeps_the_entire_image_onboard() {
        let mut craft = Spacecraft {
            battery_wh: RESERVE_WH,
            stored_bytes: IMAGE_BYTES,
            unserved_bus_wh: 0.0,
        };
        assert_eq!(craft.step(5, true, true), 0);
        assert_eq!(craft.stored_bytes, IMAGE_BYTES);
    }

    #[test]
    fn geometry_recognises_overhead_and_horizon() {
        let station = Station::geodetic(0.0, 0.0, 0.0);
        let surface_x = 6_378_137.0;
        assert_eq!(
            station.elevation_degrees([surface_x + 700_000.0, 0.0, 0.0]),
            90.0
        );
        assert_eq!(station.elevation_degrees([surface_x, 700_000.0, 0.0]), 0.0);
    }

    #[test]
    fn eclipse_requires_earth_between_satellite_and_sun() {
        let sun = [1.0, 0.0, 0.0];
        assert!(!in_eclipse([7_000_000.0, 0.0, 0.0], sun));
        assert!(in_eclipse([-7_000_000.0, 0.0, 0.0], sun));
        assert!(!in_eclipse([-7_000_000.0, 7_000_000.0, 0.0], sun));
    }

    #[test]
    fn real_orbit_can_send_an_image_and_late_capture_stays_onboard() {
        for (args, expected) in [
            (vec![], "Downlinked: 12000000 bytes | Onboard: 0 bytes"),
            (
                vec!["--capture", "23:59"],
                "Downlinked: 0 bytes | Onboard: 12000000 bytes",
            ),
        ] {
            let options = Options::parse(args.into_iter().map(String::from)).unwrap();
            let mut output = Vec::new();
            run(&options, &mut output).unwrap();
            let output = String::from_utf8(output).unwrap();
            assert!(
                output.contains("Contact windows at or above 10.0 degrees: 3"),
                "{output}"
            );
            assert!(output.contains(expected), "{output}");
        }
    }
}
