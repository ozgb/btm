# units spec questions

None blocking.

Q1 (non-blocking). Section 4, "Apply": "any kind whose unit is not alive where the table below reads its `state` or its script" names only FINISH_CONSTRUCTION. Which other kinds read `state` or `script`, and what is refused for them? The module refuses only FINISH_CONSTRUCTION with `state` 0.

Q2 (non-blocking). Section 4 gives no result for a `SimAlloc` that returns 0, nor for `Apply`/`GetFactoriesInRadius` arguments outside the module's memory. The module answers 0 / does nothing (ABI 9.3 no-trap rule).
