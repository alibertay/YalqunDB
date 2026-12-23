from scale import RAW, SEED, capture, build, run_worker
import json
import tempfile
import shutil


def main():
    exe = build("readers")
    out = dict(environment=capture("release", SEED), measurements=[])
    if shutil.disk_usage(RAW).free < (512 << 20):
        raise RuntimeError("Insufficient space for 128 MiB fixture")
    with tempfile.TemporaryDirectory(dir=RAW) as d:
        out["data"] = run_worker(exe, d, "prepare")
        for kind in ("same", "different"):
            for work in ("total", "per_reader"):
                for readers in (1, 2, 4, 8):
                    r = run_worker(exe, d, readers, kind, work)
                    out["measurements"].append(r)
                    print(kind, work, readers, round(r["ops_s"]), r["coalesced"], r["peak_rss"], flush=True)
                    (RAW/"readers.json").write_text(json.dumps(out, indent=2))


if __name__ == "__main__":
    main()
