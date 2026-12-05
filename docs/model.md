# Model and checks

## Orbit and contact

The replay covers 00:00 to 24:00 UTC on 2 January 2024. It reads positions in Earth-fixed metres from the ten-second Sentinel-1A orbit samples bracketing the day. It linearly interpolates each five-second interval midpoint. The same UTC day and inputs produce the same trace. The epoch and data sampling are described in [data.md](data.md).

The ground position uses the WGS84 ellipsoid with SANSA's public Hartebeesthoek latitude and longitude. Public site height above sea level is used as an approximate ellipsoidal height. We calculate elevation from the line of sight and the ellipsoidal up vector. An interval counts as contact if midpoint elevation reaches the selected mask. The half-open pass estimates are accurate to the sampling model. They are simulated availability windows, without terrain masking, real antenna booking, atmospheric refraction, antenna slew or a radio link budget.

A separate Python ENU calculation at the original source samples finds the same three passes within ten seconds of the Rust replay. It checks agreement between two geometric implementations using the same source positions, without comparing against recorded ground antenna activity.

## Daylight and power

Two geocentric Sun positions from JPL Horizons are linearly interpolated in ICRF. The Rust engine applies an approximate Greenwich mean sidereal rotation and treats UTC as UT1. The frame rotation omits precession, nutation and polar motion. Eclipse occurs behind Earth when the satellite is inside a cylindrical shadow of radius 6,371 km. This omits penumbra, the narrowing of the shadow and atmospheric effects. [Reference sidereal-time approximation](https://aa.usno.navy.mil/faq/GAST)

The date fixture gives zero eclipse intervals in this model. Its near-dawn-dusk orbit is consistent with a rough midnight angle of 75 degrees between the Sun and orbital plane, above the roughly 64-degree shadow threshold. The eclipse test exercises separate hand-placed sunlit and shadowed positions.

| Simulated parameter | Value |
| --- | --- |
| Battery capacity | 60 Wh |
| Minimum energy for optional operations | 12 Wh |
| Default starting charge | 35 Wh |
| Solar generation | 70 W in sunlight, zero in eclipse |
| Always-on spacecraft bus | 22 W |
| Camera capture | 1 Wh and 12,000,000 bytes |
| Radio load when sending | 36 W above the spacecraft bus |
| Downlink throughput | 2,000,000 bytes per second |

A capture is attempted at the start of its interval and is admitted only if the battery can pay the capture cost while leaving 12 Wh. The bus receives priority, with any unmet demand reported. Solar and net loads are integrated over each interval. During a contact, the energy budget available above the reserve limits how long the radio can transmit. Transmission is also limited by the interval length and available data. The code removes complete transmitted bytes from storage, and clips stored energy at capacity. There is one capture attempt and at most one image. There is no camera pointing, file format, transmission overhead or retransmission in this fixture.

## Checks

The exact byte count uses decimal megabytes. A five-second contact at 2 MB/s sends 10 MB and leaves 2 MB of the original 12 MB. At the battery reserve in eclipse, that same pass sends zero bytes and all 12 MB remains. During a baseline replay the independent check asserts that delivered plus stored bytes stay at 12 MB, battery is within its bounds, and the radio sends nothing outside a computed contact.

Useful next references are [NASA General Mission Analysis Tool](https://software.nasa.gov/software/GSC-19468-1) for orbital reference cases and [ESA Sentinel-1 mission information](https://sentiwiki.copernicus.eu/web/s1-mission) for the reference mission's orbit and operations.
