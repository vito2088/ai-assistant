"""Check the scope of the migration ledger. Does not assert feature equivalence."""
from collections import Counter
from pathlib import Path
import re

native = Path(__file__).resolve().parents[1]
import json
baseline = json.loads((native / "tests/legacy.json").read_text(encoding="utf-8"))
names, leaves = baseline["commands"], baseline["features"]
ledger = (native / "docs/legacy-actions.md").read_text(encoding="utf-8")
for title, items, marker in [("commands", names, "cmd"), ("features", leaves, "feature")]:
    records = re.findall(r"^\| " + marker + r" \| `(\w+)\x60 \|", ledger, re.MULTILINE)
    assert items and Counter(records) == Counter(items), (
        title, "missing", Counter(items) - Counter(records), "stale", Counter(records) - Counter(items)
    )
    print(f"{len(items)} {title} inventoried")
