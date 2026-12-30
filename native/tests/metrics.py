"""Check native temperature reporting with and without a local sensor provider."""
import time
from planner import Assistant, rejected


with Assistant() as app:
    schema = str(app.call("describe")["schema"])
    assert "system_metrics" in schema and "set_system_metrics" in schema
    rejected(app, "set_system_metrics", visible="false")
    hidden = app.call("set_system_metrics", visible=False)
    assert not hidden["visible"] and hidden["cpu_temperature_c"] is None
    time.sleep(2.2)
    assert app.call("system_metrics") == hidden
    assert app.call("set_system_metrics", visible=True)["cpu_temperature_c"] is None
    deadline = time.monotonic() + 12
    while time.monotonic() < deadline:
        sample = app.call("system_metrics")
        assert sample["visible"]
        value = sample["cpu_temperature_c"]
        assert value is None or 1 <= value <= 150
        if sample["cpu_percent"] is not None and sample["memory_total"]:
            break
        time.sleep(0.1)
    else:
        raise AssertionError("Metrics did not resume")
    print("Temperature available:", value is not None)
    print(app.call("screenshot"))
    assert app.call("set_system_metrics", visible=False)["cpu_temperature_c"] is None
