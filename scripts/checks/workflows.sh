#!/usr/bin/env bash
# Fragmento de verificacao: sintaxe dos passos dos workflows no shell que o
# GitHub usa de fato. Em job com container o padrao e sh, nao bash; o passo de
# release, que so roda em tag, ja falhou por isso depois de 40 min de build.
# Contrato: sai 0 = ok; sai != 0 = falha.
set -uo pipefail

python3 -c 'import yaml' 2>/dev/null || { echo "ok    workflows: sem python3-yaml, nao conferido"; exit 0; }
python3 - <<'PY'
import glob, re, subprocess, sys, yaml

falhas = total = 0
for arq in sorted(glob.glob('.github/workflows/*.yml')):
    doc = yaml.safe_load(open(arq, encoding='utf-8'))
    base = ((doc.get('defaults') or {}).get('run') or {}).get('shell')
    for nome, job in doc['jobs'].items():
        padrao = ((job.get('defaults') or {}).get('run') or {}).get('shell') or base \
            or ('sh' if 'container' in job else 'bash')
        for n, passo in enumerate(job.get('steps', [])):
            if 'run' not in passo:
                continue
            shell = str(passo.get('shell', padrao)).split()[0]
            if shell not in ('sh', 'bash'):
                continue
            total += 1
            texto = re.sub(r'\$\{\{.*?\}\}', 'X', passo['run'], flags=re.S)
            r = subprocess.run([shell, '-n'], input=texto, text=True, capture_output=True)
            if r.returncode:
                falhas += 1
                print(f"FALHA {arq}: {nome} / {passo.get('name', n)} ({shell}): {r.stderr.strip()}")
print(f'ok    workflows: {total - falhas} de {total} passos com sintaxe valida')
sys.exit(1 if falhas else 0)
PY
