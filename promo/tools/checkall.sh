#!/usr/bin/env bash
# Runs the HyperFrames check on every film and prints errors and warnings by code.
S="npx --yes hyperframes@0.10.28"
cd "$(dirname "$0")/.."
for d in . films/classic films/versus films/kinetic; do
  (cd $d && $S check --json >/dev/null 2>&1)
  f=$(ls -t $d/.hyperframes/artifacts/checks/*.json | head -1)
  echo "== $d"
  python3 - "$f" <<'PY'
import json,sys,collections
j=json.load(open(sys.argv[1])); acc=[]
def walk(o):
  if isinstance(o,dict):
    if o.get('severity') in ('error','warning'): acc.append(o)
    for v in o.values(): walk(v)
  elif isinstance(o,list):
    for v in o: walk(v)
walk(j); seen=set()
for a in acc:
  k=(a['code'],a.get('selector'))
  if k in seen or a['code']=='timeline_track_too_dense': continue
  seen.add(k); print(' ',a['severity'],a['code'],a.get('time'),a.get('selector'),'|',a.get('message','')[:110])
PY
done
