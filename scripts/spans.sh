#!/usr/bin/env bash
# spans.sh LOG [STEP=MS...]: the median and the worst of each step in LOG, from its lines
# `span STEP 12.3 ms`, which Nark writes on every system. With STEP=MS it is RED where a median is
# above that, or where nobody has measured the step. Its last line is `spans: ok ...` or `spans: RED ...`.
set -euo pipefail

[ $# -gt 0 ] && [ -r "$1" ] || { echo "spans: RED, usage: spans.sh LOG [STEP=MS...]"; exit 1; }
log=$1
shift
awk '$1 == "span" && $4 == "ms" { print $2, $3 }' "$log" | sort -k1,1 -k2,2n |
  awk -v limits="$*" '
    function tell() {
      if (!n) return
      median = n % 2 ? all[(n + 1) / 2] : (all[n / 2] + all[n / 2 + 1]) / 2
      printf "%-14s median %7.1f ms, worst %7.1f ms, of %d\n", step, median, all[n], n
      if (step in most && median > most[step]) bad = bad ", " step " is over " most[step] " ms"
      seen[step] = 1
      n = 0
    }
    BEGIN {
      count = split(limits, some, " ")
      for (i = 1; i <= count; i++) { split(some[i], one, "="); most[one[1]] = one[2] }
    }
    $1 != step { tell(); step = $1 }
    { all[++n] = $2 }
    END {
      tell()
      for (step in most) if (!(step in seen)) bad = bad ", nobody has measured " step
      if (!length(seen)) bad = bad ", there is no span in it"
      print bad ? "spans: RED" bad : "spans: ok"
      exit bad != ""
    }'
