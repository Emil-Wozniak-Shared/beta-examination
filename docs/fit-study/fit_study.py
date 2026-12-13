#!/usr/bin/env python3
"""Compare standard-curve models on the real MicroBeta runs in docs/results.

Models
  ols    log-logit, ordinary least squares (what the workbook and the app do)
  wls    log-logit, weighted by 1/var(logit) with Poisson counting error
  4pl    four-parameter logistic in cpm space, unweighted (B0 tubes at dose 0)
  4pl_w  four-parameter logistic, 1/y^2 weights (constant CV)

Pure Python (no numpy/scipy) so it runs anywhere:  python3 docs/fit-study/fit_study.py
Prints Markdown tables; docs/FIT_STUDY.md is written from this output.
"""

import math
import os
import re
import statistics as st
import sys

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "results")
DOSES = [1.25, 2.5, 5, 10, 20, 40, 80]
MODELS = ["ols", "wls", "4pl", "4pl_w"]

# Layouts (1-based tube numbers). Doses are assumed to be the cortisol series above.
KORT = dict(t=[1, 2], nsb=[3, 4, 5], b0=[6, 7, 8], std_from=9, samples_from=25)
RUNS = {
    "A16_244": KORT,
    "A16_342": KORT,
    "A16_343": KORT,  # T tubes read 23 cpm (empty); T is not needed for the fit
    "A16_348": KORT,
    "A16_349": KORT,
    "A16_353": KORT,
    "A16_347": dict(t=[1, 5], nsb=[2, 3, 4], b0=[6, 7, 8], std_from=9, samples_from=25),
    "A16_367": dict(t=[1, 2], nsb=[3, 4], b0=[5, 6], std_from=9, samples_from=23),
}


def read_run(name):
    cpm = []
    with open(os.path.join(ROOT, name + ".txt"), encoding="latin-1") as f:
        for line in f:
            p = line.rstrip("\r\n").split("\t")
            if len(p) >= 4 and re.fullmatch(r"[A-H]\d\d", p[2].strip()):
                cpm.append(float(p[3]))
    return cpm


# ---------------------------------------------------------------- linear algebra


def solve(a, b):
    """Gaussian elimination with partial pivoting; returns None if singular."""
    n = len(b)
    m = [row[:] + [b[i]] for i, row in enumerate(a)]
    for c in range(n):
        piv = max(range(c, n), key=lambda r: abs(m[r][c]))
        if abs(m[piv][c]) < 1e-300:
            return None
        m[c], m[piv] = m[piv], m[c]
        for r in range(n):
            if r != c:
                f = m[r][c] / m[c][c]
                for k in range(c, n + 1):
                    m[r][k] -= f * m[c][k]
    return [m[i][n] / m[i][i] for i in range(n)]


# ---------------------------------------------------------------- models


def logit(p):
    return math.log10(p / (1 - p))


def fit_loglogit(pts, nsb, b0, weighted):
    """pts: [(dose, cpm)]. Returns (a, b) of logit(%B) = a + b*log10(dose)."""
    xs, ys, ws = [], [], []
    for d, c in pts:
        p = (c - nsb) / (b0 - nsb)
        if not 0 < p < 1:
            continue  # same rule as the app: drop standards outside (NSB, B0)
        xs.append(math.log10(d))
        ys.append(logit(p))
        # var(logit) ~ var(p) / (p(1-p))^2 and var(p) ~ cpm / (B0-NSB)^2 (Poisson)
        ws.append((p * (1 - p) * (b0 - nsb)) ** 2 / c if weighted else 1.0)
    if len(xs) < 3:
        return None
    sw = sum(ws)
    mx = sum(w * x for w, x in zip(ws, xs)) / sw
    my = sum(w * y for w, y in zip(ws, ys)) / sw
    sxx = sum(w * (x - mx) ** 2 for w, x in zip(ws, xs))
    sxy = sum(w * (x - mx) * (y - my) for w, x, y in zip(ws, xs, ys))
    b = sxy / sxx
    return ("ll", my - b * mx, b, nsb, b0)


def f4(x, A, B, logC, D):
    if x <= 0:
        return A
    return D + (A - D) / (1 + (x / 10**logC) ** B)


def fit_4pl(pts, b0_cpm, weighted):
    """Levenberg-Marquardt on (dose, cpm); B0 tubes enter at dose 0."""
    data = list(pts) + [(0.0, c) for c in b0_cpm]
    ys = [c for _, c in data]
    w = [1 / y**2 if weighted else 1.0 for y in ys]
    A0 = st.mean(b0_cpm)
    D0 = min(c for _, c in pts) * 0.8
    mid = (A0 + D0) / 2
    near = min(pts, key=lambda p: abs(p[1] - mid))
    par = [A0, 1.0, math.log10(near[0]), D0]

    def sse(q):
        return sum(wi * (y - f4(x, *q)) ** 2 for (x, y), wi in zip(data, w))

    lam, cur = 1e-3, sse(par)
    for _ in range(500):
        J, r = [], []
        for (x, y), wi in zip(data, w):
            row = []
            for k in range(4):
                h = 1e-6 * max(1.0, abs(par[k]))
                q = par[:]
                q[k] += h
                row.append((f4(x, *q) - f4(x, *par)) / h)
            J.append([v * math.sqrt(wi) for v in row])
            r.append((y - f4(x, *par)) * math.sqrt(wi))
        JTJ = [[sum(J[i][a] * J[i][b] for i in range(len(J))) for b in range(4)] for a in range(4)]
        JTr = [sum(J[i][a] * r[i] for i in range(len(J))) for a in range(4)]
        improved = False
        while lam < 1e12:
            M = [[JTJ[a][b] * (1 + lam if a == b else 1) for b in range(4)] for a in range(4)]
            step = solve(M, JTr)
            if step is None:
                lam *= 10
                continue
            q = [p + s for p, s in zip(par, step)]
            new = sse(q)
            if new < cur:
                par, lam, improved = q, lam / 10, True
                done = abs(cur - new) <= 1e-12 * max(cur, 1e-300)
                cur = new
                break
            lam *= 10
        if not improved or done:
            break
    return ("4pl",) + tuple(par)


def dose(model, cpm):
    """Inverse prediction; None when the cpm is outside the model's response range."""
    if model is None:
        return None
    if model[0] == "ll":
        _, a, b, nsb, b0 = model
        p = (cpm - nsb) / (b0 - nsb)
        if not 0 < p < 1 or b == 0:
            return None
        return 10 ** ((logit(p) - a) / b)
    _, A, B, logC, D = model
    lo, hi = min(A, D), max(A, D)
    if not lo < cpm < hi or B == 0:
        return None
    v = (A - D) / (cpm - D) - 1
    return 10**logC * v ** (1 / B) if v > 0 else None


def fit(name, pts, nsb, b0, b0_cpm):
    if name == "ols":
        return fit_loglogit(pts, nsb, b0, False)
    if name == "wls":
        return fit_loglogit(pts, nsb, b0, True)
    return fit_4pl(pts, b0_cpm, name == "4pl_w")


# ---------------------------------------------------------------- study


def pct(v, q):
    v = sorted(v)
    if not v:
        return float("nan")
    k = (len(v) - 1) * q
    f = math.floor(k)
    return v[f] + (v[min(f + 1, len(v) - 1)] - v[f]) * (k - f)


def study(run, lay, exclude=()):
    cpm = read_run(run)
    get = lambda i: cpm[i - 1]  # noqa: E731
    nsb_c = [get(i) for i in lay["nsb"] if i not in exclude]
    b0_c = [get(i) for i in lay["b0"] if i not in exclude]
    nsb, b0 = st.mean(nsb_c), st.mean(b0_c)
    pts = []
    for k, d in enumerate(DOSES):
        for r in range(2):
            i = lay["std_from"] + 2 * k + r
            if i not in exclude:
                pts.append((d, get(i), i))
    std = [(d, c) for d, c, _ in pts]
    out = {}
    models = {m: fit(m, std, nsb, b0, b0_c) for m in MODELS}

    # Empty positions at the end (same rule as the app) are not samples.
    limit = min(50.0, nsb)
    end = len(cpm)
    while end > lay["samples_from"] - 1 and cpm[end - 1] < limit:
        end -= 1
    samples = cpm[lay["samples_from"] - 1 : end]

    for m in MODELS:
        mod = models[m]
        rec = []
        for d, c in std:
            e = dose(mod, c)
            if e is not None:
                rec.append(e / d)
        lev_bias = []
        for d in DOSES:
            cs = [c for dd, c in std if dd == d]
            e = dose(mod, st.mean(cs))
            if e is not None:
                lev_bias.append(abs(e / d - 1) * 100)
        # Leave one interior level out: refit without it, predict it from its mean cpm.
        cv = []
        for d in DOSES[1:-1]:
            sub = [(dd, c) for dd, c in std if dd != d]
            e = dose(fit(m, sub, nsb, b0, b0_c), st.mean([c for dd, c in std if dd == d]))
            if e is not None:
                cv.append(abs(e / d - 1) * 100)
        # Same response for every model: halfway between the measured NSB and B0.
        ed50 = dose(mod, nsb + 0.5 * (b0 - nsb))
        signed = []
        for d in DOSES:
            e = dose(mod, st.mean([c for dd, c in std if dd == d]))
            signed.append(None if e is None else (e / d - 1) * 100)
        out[m] = dict(
            model=mod,
            readout_err=st.stdev(rec) * 100 / st.mean(rec) if len(rec) > 2 else float("nan"),
            mean_bias=st.mean(lev_bias) if lev_bias else float("nan"),
            max_bias=max(lev_bias) if lev_bias else float("nan"),
            lolo=st.mean(cv) if cv else float("nan"),
            ed50=ed50,
            signed=signed,
            n_lev=len(lev_bias),
        )

    # Impact on samples: % difference from OLS, for tubes inside the standard range in OLS.
    base = models["ols"]
    for m in MODELS[1:]:
        diffs, flips = [], 0
        for c in samples:
            e0, e1 = dose(base, c), dose(models[m], c)
            in0 = e0 is not None and DOSES[0] <= e0 <= DOSES[-1]
            in1 = e1 is not None and DOSES[0] <= e1 <= DOSES[-1]
            if in0 != in1:
                flips += 1
            if in0 and e1 is not None:
                diffs.append(abs(e1 / e0 - 1) * 100)
        out[m]["n_samples"] = len(diffs)
        out[m]["median_diff"] = pct(diffs, 0.5)
        out[m]["p95_diff"] = pct(diffs, 0.95)
        out[m]["over10"] = sum(1 for d in diffs if d > 10)
        out[m]["flips"] = flips
    return out


def main():
    cases = [(r, lay, ()) for r, lay in RUNS.items()]
    cases.insert(1, ("A16_244", KORT, (3,)))
    rows = []
    for run, lay, excl in cases:
        label = run + (" (tube 3 excl.)" if excl else "")
        rows.append((label, study(run, lay, excl)))

    # Sanity check: OLS on A16_244 with tube 3 excluded reproduces the workbook.
    m = dict(rows)["A16_244 (tube 3 excl.)"]["ols"]["model"]
    assert abs(m[2] - -1.04030283575261) < 1e-12 and abs(m[1] - 0.994582780885827) < 1e-12, m

    def f(v, d=1):
        return "—" if v is None or (isinstance(v, float) and math.isnan(v)) else f"{v:.{d}f}"

    print("### Back-fit of the standards\n")
    print("Readout error = CV % of back-fit recoveries (the workbook's *Błąd odczytu*). Bias = |back-fit/nominal − 1| per level, mean and max over the 7 levels. LOLO = leave one interior level out, mean |error| %.\n")
    print("| Run | " + " | ".join(f"{m} readout err %" for m in MODELS) + " | " + " | ".join(f"{m} mean/max bias %" for m in MODELS) + " | " + " | ".join(f"{m} LOLO %" for m in MODELS) + " |")
    print("|---" * (1 + 3 * len(MODELS)) + "|")
    tot = {m: {"re": [], "mb": [], "lo": []} for m in MODELS}
    for label, o in rows:
        cells = [f(o[m]["readout_err"]) for m in MODELS]
        cells += [f"{f(o[m]['mean_bias'])} / {f(o[m]['max_bias'])}" for m in MODELS]
        cells += [f(o[m]["lolo"]) for m in MODELS]
        print(f"| {label} | " + " | ".join(cells) + " |")
        if "excl" not in label:
            for m in MODELS:
                tot[m]["re"].append(o[m]["readout_err"])
                tot[m]["mb"].append(o[m]["mean_bias"])
                tot[m]["lo"].append(o[m]["lolo"])
    med = lambda v: st.median([x for x in v if not math.isnan(x)])  # noqa: E731
    print("| **median (8 runs)** | " + " | ".join(f"**{f(med(tot[m]['re']))}**" for m in MODELS) + " | " + " | ".join(f"**{f(med(tot[m]['mb']))}**" for m in MODELS) + " | " + " | ".join(f"**{f(med(tot[m]['lo']))}**" for m in MODELS) + " |")

    print("\n### Effect on sample results compared with OLS\n")
    print("Sample tubes that OLS reads inside the standard range (1.25–80). Median and 95th percentile of |difference| %, tubes differing by more than 10 %, and tubes that move in or out of the standard range.\n")
    print("| Run | tubes | " + " | ".join(f"{m} median / p95 %" for m in MODELS[1:]) + " | " + " | ".join(f"{m} >10 %" for m in MODELS[1:]) + " | " + " | ".join(f"{m} in/out" for m in MODELS[1:]) + " |")
    print("|---" * (2 + 3 * (len(MODELS) - 1)) + "|")
    for label, o in rows:
        cells = [str(o["wls"]["n_samples"])]
        cells += [f"{f(o[m]['median_diff'])} / {f(o[m]['p95_diff'])}" for m in MODELS[1:]]
        cells += [str(o[m]["over10"]) for m in MODELS[1:]]
        cells += [str(o[m]["flips"]) for m in MODELS[1:]]
        print(f"| {label} | " + " | ".join(cells) + " |")

    print("\n### Signed back-fit bias per dose level (median over the 8 runs, %)\n")
    print("Back-fit of each level's mean cpm. A pattern of the same sign at both ends means the model's shape does not match the data.\n")
    print("| Model | " + " | ".join(f"{d:g}" for d in DOSES) + " |")
    print("|---" * (1 + len(DOSES)) + "|")
    for m in MODELS:
        cells = []
        for k in range(len(DOSES)):
            v = [o[m]["signed"][k] for label, o in rows if "excl" not in label and o[m]["signed"][k] is not None]
            cells.append(f"{st.median(v):+.1f}" if v else "—")
        print(f"| {m} | " + " | ".join(cells) + " |")

    print("\n### ED50 (ng/ml, at the cpm halfway between measured NSB and B0) and 4-PL slope\n")
    print("| Run | " + " | ".join(f"{m} ED50" for m in MODELS) + " | 4pl slope B | 4pl_w slope B |")
    print("|---" * (3 + len(MODELS)) + "|")
    for label, o in rows:
        cells = [f(o[m]["ed50"], 2) for m in MODELS]
        cells += [f(o["4pl"]["model"][2], 3), f(o["4pl_w"]["model"][2], 3)]
        print(f"| {label} | " + " | ".join(cells) + " |")


if __name__ == "__main__":
    sys.exit(main())
