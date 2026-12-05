"""Check the CLI against native orbit samples, independently of Rust geometry."""

import csv
import io
import math
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def source_contacts() -> list[tuple[int, int]]:
    lat, lon = map(math.radians, (-25.88779, 27.70851))
    sin_lat, cos_lat = math.sin(lat), math.cos(lat)
    sin_lon, cos_lon = math.sin(lon), math.cos(lon)
    a, b = 6_378_137.0, 6_356_752.314245179
    surface_factor = math.hypot(a * cos_lat, b * sin_lat)
    equatorial = (a * a / surface_factor + 1553.0) * cos_lat
    polar = (b * b / surface_factor + 1553.0) * sin_lat
    site_x, site_y = equatorial * cos_lon, equatorial * sin_lon

    windows = []
    with (ROOT / "data/sentinel1a-2024-01-02.csv").open() as orbit:
        rows = csv.reader(orbit)
        next(rows)
        for time, x, y, z in rows:
            second = int(time)
            if not 0 <= second < 86_400:
                continue
            dx, dy, dz = float(x) - site_x, float(y) - site_y, float(z) - polar
            east = -sin_lon * dx + cos_lon * dy
            meridian = cos_lon * dx + sin_lon * dy
            north = -sin_lat * meridian + cos_lat * dz
            up = cos_lat * meridian + sin_lat * dz
            if math.degrees(math.atan2(up, math.hypot(east, north))) < 10.0:
                continue
            if windows and windows[-1][1] == second - 10:
                windows[-1] = (windows[-1][0], second)
            else:
                windows.append((second, second))
    return windows


def seconds(clock: str) -> int:
    hours, minutes, seconds = map(int, clock.split(":"))
    return hours * 3600 + minutes * 60 + seconds


def main(binary: str) -> None:
    expected = source_contacts()
    assert len(expected) == 3, expected
    output = subprocess.check_output([binary, "--csv"], text=True)
    actual = []
    acknowledged = 0
    elapsed = 0
    for row in csv.DictReader(io.StringIO(output)):
        start = seconds(row["interval_start_utc"])
        end = seconds(row["interval_end_utc"])
        assert start == elapsed and end - start == 5, row
        elapsed = end
        sent = int(row["sent_bytes"])
        if row["contact"] == "true":
            if actual and actual[-1][1] == start:
                actual[-1] = (actual[-1][0], end)
            else:
                actual.append((start, end))
        else:
            assert sent == 0, row
        acknowledged += sent
        assert acknowledged + int(row["stored_bytes"]) == 12_000_000, row
        assert 0.0 <= float(row["battery_wh"]) <= 60.0, row
    assert elapsed == 86_400 and acknowledged == 12_000_000
    assert len(expected) == len(actual), (expected, actual)
    for native, replay in zip(expected, actual):
        assert all(abs(a - b) <= 10 for a, b in zip(native, replay)), (native, replay)
    print("Three contact windows match within ten seconds, 12 MB conserved across 17,280 intervals")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("usage: python3 scripts/check_replay.py target/debug/mission-control")
    main(sys.argv[1])
