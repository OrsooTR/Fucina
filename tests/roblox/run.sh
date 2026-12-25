#!/bin/bash
# Prova plugin e runtime nel Roblox simulato. LUAU=percorso dell'eseguibile luau (github.com/luau-lang/luau)
cd "$(dirname "$0")"; L=${LUAU:-luau}; python3 - <<'P'
def lit(s): return "[=====[\n" + s + "]=====]"
open("src.luau", "w").write("return { plugin = " + lit(open("../../studio/Plugin.luau").read().replace("__PORT__", "7825").replace("__TOKEN__", "prova")) + ", runtime = " + lit(open("../../studio/Player.luau").read()) + " }")
P
for c in ${@:-$(ls case_*.luau | sed 's/case_//;s/.luau//')}; do $L run.luau -a $c 2>&1 | head -${N:-14}; done
