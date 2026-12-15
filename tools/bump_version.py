#!/usr/bin/env python3
"""Change le numéro de version de TAMGA partout : python3 tools/bump_version.py 0.1.6

Fichiers : core/src/lib.rs (TAMGA_VERSION), les Cargo.toml et Cargo.lock (seulement les paquets de
TAMGA), package.json, src-tauri/tauri.conf.json, winstub/res/stub.rc, install.sh, src/index.html,
l'en-tête des pages man (tools/cli_docs.py, puis docs/CLI.md, docs/man et core/src/clihelp.rs sont
refaits), un test de core/src/update.rs, et les noms des fichiers à télécharger dans README.md (les
titres « Nouveautés de la x.y.z » ne changent pas). Le journal des modifications et le texte des
nouveautés restent à écrire à la main.
"""
import os
import re
import subprocess
import sys

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
OWN = {"tamga", "tamga-core", "tamga-sfx", "tamga-winstub"}


def path(p):
    return os.path.join(ROOT, p)


def read(p):
    with open(path(p), encoding="utf-8") as f:
        return f.read()


def write(p, s):
    with open(path(p), "w", encoding="utf-8") as f:
        f.write(s)


def sub(p, pairs):
    s = read(p)
    for a, b in pairs:
        if a not in s:
            sys.exit(f"{p} : « {a} » introuvable")
        s = s.replace(a, b)
    write(p, s)


def main():
    if len(sys.argv) != 2 or not re.fullmatch(r"\d+\.\d+\.\d+", sys.argv[1]):
        sys.exit("utilisation : python3 tools/bump_version.py X.Y.Z")
    new = sys.argv[1]
    old = re.search(r'TAMGA_VERSION: &str = "([^"]+)"', read("core/src/lib.rs")).group(1)
    if old == new:
        sys.exit(f"déjà {new}")
    o4, n4 = ",".join(old.split(".")) + ",0", ",".join(new.split(".")) + ",0"

    s = read("core/src/lib.rs")
    s = s.replace(f'TAMGA_VERSION: &str = "{old}"', f'TAMGA_VERSION: &str = "{new}"')
    s = re.sub(r"\(\d+\.\d+\.\d+ depuis le ", f"({new} depuis le ", s)
    write("core/src/lib.rs", s)
    for p in ["core/Cargo.toml", "src-tauri/Cargo.toml", "sfx/Cargo.toml", "winstub/Cargo.toml"]:
        sub(p, [(f'version = "{old}"', f'version = "{new}"')])
    for p in ["core/Cargo.lock", "src-tauri/Cargo.lock", "sfx/Cargo.lock", "winstub/Cargo.lock"]:
        s = read(p)
        s = re.sub(r'name = "([^"]+)"\nversion = "' + re.escape(old) + '"',
                   lambda m: f'name = "{m.group(1)}"\nversion = "{new}"' if m.group(1) in OWN else m.group(0), s)
        write(p, s)
    sub("package.json", [(f'"version": "{old}"', f'"version": "{new}"')])
    sub("src-tauri/tauri.conf.json", [(f'"version": "{old}"', f'"version": "{new}"')])
    sub("winstub/res/stub.rc", [(o4, n4), (old + ".0", new + ".0")])
    sub("install.sh", [(f"TAMGA_VERSION={old}", f"TAMGA_VERSION={new}")])
    sub("src/index.html", [(f'<span class="app-version">{old}</span>', f'<span class="app-version">{new}</span>')])
    sub("tools/cli_docs.py", [(f'"TAMGA {old}"', f'"TAMGA {new}"')])
    import datetime
    today = datetime.date.today().isoformat()
    write("tools/cli_docs.py", re.sub(r'\.TH TAMGA 1 "\d{4}-\d{2}-\d{2}"', f'.TH TAMGA 1 "{today}"', read("tools/cli_docs.py")))
    s = read("core/src/update.rs")
    line = f'        assert!(is_newer("{old}", 1, "{new}", 1));'
    if line not in s:
        prev = re.findall(r'        assert!\(is_newer\("[\d.]+", 1, "' + re.escape(old) + r'", 1\)\);', s)
        if not prev:
            sys.exit("core/src/update.rs : test is_newer introuvable")
        s = s.replace(prev[-1], prev[-1] + "\n" + line)
        write("core/src/update.rs", s)

    # README : noms des fichiers, adresses et exemples ; pas les titres des nouveautés.
    s = read("README.md")
    heads = re.findall(r"^### .*$", s, flags=re.M)
    keep = {h: f"@@H{i}@@" for i, h in enumerate(heads) if old in h}
    for h, k in keep.items():
        s = s.replace(h, k)
    s = s.replace(old, new)
    for h, k in keep.items():
        s = s.replace(k, h)
    write("README.md", s)

    subprocess.run([sys.executable, path("tools/cli_docs.py")], check=True, stdout=subprocess.DEVNULL)
    print(f"{old} → {new}")


if __name__ == "__main__":
    main()
