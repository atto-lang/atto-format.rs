#!/usr/bin/env python3
"""Require every proof result and mutation control; missing solver fails closed."""
from pathlib import Path
import subprocess

root = Path(__file__).resolve().parent
model = root / "using-indentation-v1.smt2"
expected = ["unsat"] * 8 + ["sat"] * 3
run = subprocess.run(["z3", "-smt2", str(model)], text=True, capture_output=True, check=True, timeout=30)
if run.stderr.strip():
    raise SystemExit(run.stderr)
lines = run.stdout.splitlines()
results = [line for line in lines if line in {"sat", "unsat", "unknown"}]
labels = [line for line in lines if line.startswith(("P0", "M0"))]
if results != expected or len(labels) != len(expected) or len(lines) != 2 * len(expected):
    raise SystemExit(f"unexpected proof transcript: {run.stdout}")
print(run.stdout, end="")
print("ATTO_USING_INDENTATION_PROOF_PASS obligations=8 mutation_controls=3")
