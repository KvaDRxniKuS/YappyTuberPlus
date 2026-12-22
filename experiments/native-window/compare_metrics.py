#!/usr/bin/env python3
"""Summarize opt-in native-window CSVs without inferring OBS/display FPS.

Usage: python compare_metrics.py WITHOUT_CAPTURE.csv WITH_CAPTURE.csv
Each input remains separate: window IDs are not matched across runs. Percentiles
are over one-second *summary rows*, not individual frames. Input is never edited.
"""
import csv
import json
import math
import sys
from collections import defaultdict

FIELDS = ["elapsed_seconds", "window_id", "present_calls_per_second", "draw_wall_mean_ms", "draw_wall_max_ms", "acquire_retries"]

def percentile(values, q):
    if not values:
        return None
    ordered = sorted(values)
    return ordered[math.ceil(len(ordered) * q) - 1]

def summarize(stream):
    reader = csv.DictReader(stream)
    if reader.fieldnames != FIELDS:
        raise ValueError("unexpected metrics CSV header")
    windows = defaultdict(list)
    previous = {}
    for row in reader:
        if None in row or any(row[name] is None for name in FIELDS):
            raise ValueError("incorrect number of CSV fields")
        try:
            elapsed = float(row[FIELDS[0]])
            window_id = int(row[FIELDS[1]])
            fps, mean, maximum = (float(row[name]) for name in FIELDS[2:5])
            retries = int(row[FIELDS[5]])
        except (ValueError, TypeError) as exc:
            raise ValueError("invalid numeric value") from exc
        if not all(math.isfinite(x) and x >= 0 for x in (elapsed, fps, mean, maximum)) or window_id < 1 or retries < 0 or maximum < mean:
            raise ValueError("invalid measurement range")
        if window_id in previous and elapsed <= previous[window_id]:
            raise ValueError("non-monotonic elapsed time for window")
        previous[window_id] = elapsed
        windows[window_id].append((elapsed, fps, mean, maximum, retries))
    return {
        str(window): {
            "summary_rows": len(rows), "first_elapsed_s": rows[0][0], "last_elapsed_s": rows[-1][0],
            "present_calls_per_second_p50_of_rows": percentile([r[1] for r in rows], .50),
            "present_calls_per_second_p95_of_rows": percentile([r[1] for r in rows], .95),
            "draw_wall_mean_ms_p50_of_rows": percentile([r[2] for r in rows], .50),
            "draw_wall_max_ms_p95_of_rows": percentile([r[3] for r in rows], .95),
            "draw_wall_max_ms_largest_row": max(r[3] for r in rows),
            "acquire_retries_total": sum(r[4] for r in rows),
        } for window, rows in sorted(windows.items())
    }

def main(args):
    if len(args) != 2:
        raise ValueError("expected WITHOUT_CAPTURE.csv WITH_CAPTURE.csv")
    result = {}
    for label, path in zip(("without_capture", "with_capture"), args):
        with open(path, encoding="utf-8", newline="") as stream:
            result[label] = summarize(stream)
    result["limitations"] = [
        "No automated window pairing across runs; window IDs are process-local.",
        "Each row is an interval summary; percentiles are over rows, not frames.",
        "Present calls are not display or OBS output FPS; draw wall includes blocking, not GPU time.",
        "Record OBS statistics, scene, source, hardware and settings separately; logging has overhead.",
    ]
    print(json.dumps(result, ensure_ascii=False, indent=2, allow_nan=False))

if __name__ == "__main__":
    try:
        main(sys.argv[1:])
    except (OSError, ValueError, csv.Error) as exc:
        print(f"metrics: {exc}", file=sys.stderr)
        raise SystemExit(2)
