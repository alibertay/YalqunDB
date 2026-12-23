"""Device traffic includes every process. Never aggregate layered devices."""
import psutil


def counters():
    try:
        return psutil.disk_io_counters(perdisk=True, nowrap=False) or {}
    except (OSError, RuntimeError, NotImplementedError):
        return {}


def changes(start):
    return {k: {"read_bytes": x.read_bytes - start[k].read_bytes,
                "write_bytes": x.write_bytes - start[k].write_bytes}
            for k, x in counters().items()
            if k in start and x.read_bytes >= start[k].read_bytes
            and x.write_bytes >= start[k].write_bytes}
