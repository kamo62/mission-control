"""Extract the 10-second EARTH_FIXED positions that bracket 2024-01-02 UTC."""

import csv
import hashlib
import sys
from datetime import datetime
from pathlib import Path
from xml.etree import ElementTree


def main(source_path: str, output_path: str) -> None:
    source = Path(source_path).read_bytes()
    source_hash = "10398a6e16e65a135dc09377b6b716a22e28cf1f002435eb7c8bd33472187156"
    if hashlib.sha256(source).hexdigest() != source_hash:
        raise ValueError("Unexpected source orbit checksum")

    root = ElementTree.fromstring(source)
    header = root.find("Earth_Explorer_Header/Variable_Header")
    if header.findtext("Ref_Frame") != "EARTH_FIXED" or header.findtext("Time_Reference") != "UTC":
        raise ValueError("Expected Earth-fixed positions with UTC timestamps")

    midnight = datetime(2024, 1, 2)
    samples = []
    for vector in root.findall("Data_Block/List_of_OSVs/OSV"):
        utc = datetime.fromisoformat(vector.findtext("UTC").removeprefix("UTC="))
        offset = (utc - midnight).total_seconds()
        if -10 < offset < 86_410:
            coordinates = [vector.find(axis) for axis in ("X", "Y", "Z")]
            if any(coordinate.get("unit") != "m" for coordinate in coordinates):
                raise ValueError("Expected coordinates in metres")
            samples.append((offset, [coordinate.text for coordinate in coordinates]))

    if [offset for offset, _ in samples] != list(range(-8, 86_403, 10)):
        raise ValueError("Missing or unexpected orbit timestamps")
    with Path(output_path).open("w", encoding="utf-8", newline="") as output:
        writer = csv.writer(output, lineterminator="\n")
        writer.writerow(("seconds_since_2024-01-02T00:00:00Z", "x_m", "y_m", "z_m"))
        writer.writerows((int(offset), *coordinates) for offset, coordinates in samples)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("usage: python3 scripts/extract_orbit.py SOURCE.EOF OUTPUT.csv")
    main(*sys.argv[1:])
