# formal

Reserved formal evidence boundary. Existing fixtures and property tests remain authoritative; no new proof claim.

## Weighted resource indentation v1

Run `python3 formal/check-using-indentation.py` with Z3 installed.
For a structurally valid scope stack with depth D and U resource scopes,
the display column is 2D − U. Closing K scopes, of which C are resources,
changes the column by −2K + C. The eight counterexample queries must be
UNSAT; three deliberately incorrect weight/closure variants must be SAT.
The proof is over unbounded mathematical integers and legal aggregate
stack transitions. It does not establish parser admission, Rust integer
overflow bounds, compiler equivalence, resource cleanup, or a refinement
proof. The independent 1,092-case actual Rust formatter golden suite checks
mixed braces, keyword scopes, resource scopes and sibling restoration.
