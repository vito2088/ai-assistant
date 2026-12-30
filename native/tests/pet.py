"""Exercise local pet switching without starting screen observation."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from assistant import Assistant

with Assistant() as app:
    assert "set_pet_mode" in str(app.call("describe"))
    initial = app.call("pet_state")
    assert initial == dict(enabled=False, character="red_panda", ai=False, size=160, observing=False, style=dict(follow=False, coat=0, scarf=0))
    print(app.call("screenshot"))
    for enabled in [True, True, False, True, False]:
        state = app.call("set_pet_mode", enabled=enabled)
        assert state == dict(initial, enabled=enabled)
        assert app.call("pet_state") == state
    try:
        app.call("set_pet_mode", enabled=True, observing=True)
    except RuntimeError:
        pass
    else:
        raise AssertionError("script should never start observation")
    assert app.call("pet_state") == initial
    style = dict(follow=True, coat=2, scarf=4)
    assert app.call("configure_pet", **style)["style"] == style
    for invalid in [dict(style, coat=4), dict(style, scarf=5)]:
        try:
            app.call("configure_pet", **invalid)
        except RuntimeError:
            continue
        raise AssertionError("invalid style")
    assert app.call("pet_state")["style"] == style
    print("Pet switching OK")
