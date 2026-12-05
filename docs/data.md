# Data provenance

The source code is covered by the repository MIT licence. Respect the original sources and attribution for the records below.

## Sentinel-1A precise orbit

Contains modified Copernicus Sentinel data 2024.

- Source product `S1A_OPER_AUX_POEORB_OPOD_20240122T070845_V20240101T225942_20240103T005942.EOF` contains 9,361 records from 2024-01-01 22:59:42 to 2024-01-03 00:59:42 UTC. The fixed header names the mission Sentinel-1A, and the variable header specifies `EARTH_FIXED` and `UTC`. [Original orbit file](https://s1-orbits.s3.us-west-2.amazonaws.com/AUX_POEORB/S1A_OPER_AUX_POEORB_OPOD_20240122T070845_V20240101T225942_20240103T005942.EOF)
- The checked-in `data/sentinel1a-2024-01-02.csv` has 8,642 vectors starting eight seconds before the day and ending two seconds after it. The first column is seconds from 2024-01-02 00:00:00 UTC. The remaining columns are the original X, Y and Z positions in metres. The extraction keeps the source precision and discards velocities and extra metadata. [Mirror documentation](https://s1-orbits.s3.us-west-2.amazonaws.com/README.html)
- Copernicus Sentinel data is governed by its own terms and attribution notice. [Copernicus Data Space terms](https://dataspace.copernicus.eu/terms-and-conditions)

| Input | SHA-256 |
| --- | --- |
| Original 4,653,010-byte orbit product | `10398a6e16e65a135dc09377b6b716a22e28cf1f002435eb7c8bd33472187156` |
| Derived 447,802-byte position CSV | `db2867a6043f7dcd737292790730732ebe49322c2bccc4ed9af00ce81bf9380e` |

To rebuild after obtaining the original orbit file outside the offline desktop:

```sh
python3 scripts/extract_orbit.py SOURCE.EOF data/sentinel1a-2024-01-02.csv
sha256sum data/sentinel1a-2024-01-02.csv
```

## Sun vectors

Geocentric, uncorrected Sun centre positions from NASA/JPL Horizons, embedded in `sun_direction` in `src/main.rs`. Units are kilometres in ICRF. [NASA/JPL Horizons API documentation](https://ssd-api.jpl.nasa.gov/doc/horizons.html)

| UTC | X | Y | Z |
| --- | ---: | ---: | ---: |
| 2024-01-02 00:00:00 | 2.738746327540132e7 | -1.326060442371831e8 | -5.748292226301376e7 |
| 2024-01-03 00:00:00 | 2.995356130970755e7 | -1.321377307173125e8 | -5.728001785444535e7 |

A reproducible Horizons API request sets `COMMAND='10'`, `CENTER='500@399'`, `MAKE_EPHEM='YES'`, `EPHEM_TYPE='VECTORS'`, `START_TIME='2024-01-02'`, `STOP_TIME='2024-01-03'`, `STEP_SIZE='1 d'`, `REF_PLANE='FRAME'`, `REF_SYSTEM='ICRF'`, `VEC_CORR='NONE'`, `OUT_UNITS='KM-S'`, `CSV_FORMAT='YES'`, `VEC_TABLE='2'`, and `TIME_TYPE='UT'`.

## Ground station

The site is SANSA Space Operations at latitude −25.88779°, longitude 27.70851°, and reported altitude 1,553 m above sea level. These are public site facts. The simulator uses an illustrative contact mask and communication system. [SANSA location](https://www.sansa.org.za/get-in-touch/) · [SANSA Space Operations](https://www.sansa.org.za/products-and-services/space-operations/)

## Inputs for later sessions

- A second orbit date and a second station let us exercise eclipse and competing ground passes with the same reproducible inputs.
- The NASA Global Imagery Browse Services archive can provide a dated visual map context. That image layer would have its own source, date and terms. [NASA GIBS](https://www.earthdata.nasa.gov/data/tools/gibs)

### Launch rehearsal

A launch rehearsal would start with separate, dated inputs for the atmosphere, Earth orientation, and the vehicle. This orbit replay uses the Sentinel positions and the Sun vectors above.

- **Atmosphere.** NOAA NCEI's IGRA archive provides measured vertical profiles of temperature, pressure and wind. An offline scenario should pin the station identifier, UTC sounding, distance to the launch site and coverage gaps. Irene near Pretoria (`SFM00068263`) is one possible reference for a synthetic South African scenario. A sounding is a sample at one place and time. [NOAA IGRA](https://www.ncei.noaa.gov/products/weather-balloon/integrated-global-radiosonde-archive)
- **Earth orientation.** Use IERS series for the UTC-to-UT1 offset and polar motion on the scenario date. Use Horizons for Earth and Sun ephemerides if a scenario needs heliocentric positions or solar geometry. These address distinct parts of the coordinate and time model. [IERS Earth orientation data](https://datacenter.iers.org/eop.php) · [NASA/JPL Horizons](https://ssd-api.jpl.nasa.gov/doc/horizons.html)
- **Vehicle.** Supply explicitly synthetic dry mass, available fuel, and material properties when there is no owned, documented vehicle dataset. Record units and assumptions in a dated scenario fixture. Carry those assumptions through the output so a weather-driven change can be distinguished from a different vehicle.
