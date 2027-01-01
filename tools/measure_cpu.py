"""Alternate two release test binaries, retaining raw CPU painter results in JSON."""
import argparse
import json
import os
from pathlib import Path
import re
import statistics
import subprocess
import tempfile


def sample(executable, test, ignored):
    args = [executable, test, "--nocapture"]
    if ignored:
        args.append("--ignored")
    env = dict(os.environ, MATERIALAND_ANDROID_FIXTURE="1", MATERIALAND_MEASURE_DECOR="1")
    with tempfile.TemporaryFile() as output:
        with subprocess.Popen(args, env=env, stdout=output, stderr=output) as child:
            _, status, usage = os.wait4(child.pid, 0)
            child.returncode = os.waitstatus_to_exitcode(status)
        output.seek(0)
        log = output.read().decode()
    if child.returncode or "1 passed;" not in log:
        raise RuntimeError(log)
    metrics = {}
    if ignored:
        for label, numbers in re.findall(r"^(\w+),ns,(.*)$", log, re.M):
            metrics[label] = {k: int(v) for k, v in
                              (part.split("=") for part in numbers.split(","))}
        assert len(metrics) == 5, log
    else:
        for label, time, unit in re.findall(
                r"^1918x979 (.+?) ([.\d]+)(ms|µs|ns)", log, re.M):
            metrics[label] = round(float(time) * {"ms": 1e6, "µs": 1e3, "ns": 1}[unit])
        assert len(metrics) == 2, log
    return dict(metrics=metrics, log=log, rss_kib=usage.ru_maxrss,
                user_s=usage.ru_utime, system_s=usage.ru_stime)


def medians(data):
    first = data[0]
    if isinstance(first, dict):
        return {key: medians([item[key] for item in data]) for key in first if key != "log"}
    return statistics.median(data)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("--rounds", default=5, type=int)
    args = parser.parse_args()
    binaries = {"before": args.before.resolve(), "after": args.after.resolve()}
    runs = {label: [] for label in binaries}
    for i in range(args.rounds):
        for label in list(binaries)[::1 if i % 2 == 0 else -1]:
            exe = binaries[label]
            runs[label].append(dict(
                shell=sample(exe, "write_android_cpu_samples", True),
                decor=sample(exe, "decoration_raster_cost", False)))
    print(json.dumps({"runs": runs, "medians": {k: medians(v) for k, v in runs.items()}},
                     ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
