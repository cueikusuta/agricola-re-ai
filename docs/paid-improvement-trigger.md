# Paid improvement construction trigger (#2279)

A successful construction supplies the builder and the clay actually paid as
its construction cost. The trigger compares that number with its minimum;
it does not use the printed price or the difference in the player's supply.
An exchange or free build does not count printed clay as paid. The selected
legacy additional construction cost is counted; optional trades performed
by the new improvement are not construction costs.

The notification runs after the build (including the hand-to-play transition
for minors), not during eligibility or cost preview. The normal post-work
effect scan does not handle this trigger, since a work action may build
nothing, and portable save replay re-executes the original payment and
notification. The rule vocabulary is independent of the D080 definition.

[Godot Engine: Using signals](https://docs.godotengine.org/en/stable/getting_started/step_by_step/signals.html)
provides a precedent for a notification containing the facts of an event,
without referencing individual receivers. Here the typed Rust record is
delivered synchronously by the existing construction transaction. We do not
adopt dynamic subscriber registration, browser callbacks, or string-based
dispatch; they are not needed for deterministic saves and rule validation.
