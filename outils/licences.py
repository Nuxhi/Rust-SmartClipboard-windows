"""Crée LICENCES-TIERCES.txt : les licences des bibliothèques contenues dans rusty.exe.

À relancer quand une bibliothèque est ajoutée ou mise à jour, depuis le dossier
principal du projet :

    python outils/licences.py
"""

import json
import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

PROJET = Path(__file__).resolve().parent.parent
SORTIE = PROJET / "LICENCES-TIERCES.txt"
CIBLE = "x86_64-pc-windows-msvc"
LIGNE = "=" * 78

# Quand une bibliothèque laisse le choix, on prend la première de cette liste.
PREFERENCES = [
    "MIT", "Zlib", "BSD-2-Clause", "BSD-3-Clause", "BSL-1.0", "Unicode-3.0",
    "Apache-2.0", "LicenseRef-Slint-Royalty-free-2.0",
]

# De quoi reconnaître le texte de chaque licence.
SIGNATURES = {
    "MIT": "permission is hereby granted, free of charge, to any person obtaining",
    "Zlib": "altered source versions must be plainly marked",
    "BSD-2-Clause": "redistributions in binary form must reproduce",
    "BSD-3-Clause": "redistributions in binary form must reproduce",
    "BSL-1.0": "boost software license",
    "Unicode-3.0": "unicode license v3",
    "Apache-2.0": "apache license",
    "LicenseRef-Slint-Royalty-free-2.0": "slint royalty-free",
}


def cargo(*arguments):
    resultat = subprocess.run(
        ["cargo", *arguments], cwd=PROJET, capture_output=True, encoding="utf-8"
    )
    if resultat.returncode != 0:
        sys.exit(resultat.stderr)
    return resultat.stdout


def paquets_dans_exe():
    """Les bibliothèques vraiment contenues dans l'exe, sans les outils de compilation."""
    arbre = cargo(
        "tree", "--locked", "--package", "rusty", "--target", CIBLE,
        "--edges", "normal,no-proc-macro", "--prefix", "none", "--format", "{p}",
    )
    presents = set(re.findall(r"^(\S+) v(\S+)", arbre, re.MULTILINE))
    tous = json.loads(cargo("metadata", "--locked", "--format-version", "1"))["packages"]
    return sorted(
        # Sans `source`, c'est notre propre code.
        (p for p in tous if (p["name"], p["version"]) in presents and p["source"]),
        key=lambda p: (p["name"], p["version"]),
    )


def licences_choisies(expression):
    """« MIT OR Apache-2.0 » donne MIT ; « Apache-2.0 AND MIT » donne les deux."""
    choisies = []
    for partie in expression.replace("/", " OR ").split(" AND "):
        options = [option.strip(" ()") for option in partie.split(" OR ")]
        choix = next((p for p in PREFERENCES if p in options), None)
        if choix is None:
            sys.exit(f"Licence inconnue, à vérifier à la main : {expression}")
        choisies.append(choix)
    return choisies


def lire(fichier):
    texte = fichier.read_text(encoding="utf-8-sig", errors="replace")
    return "\n".join(ligne.rstrip() for ligne in texte.splitlines()).strip("\n")


def fichiers_de_licence(dossier):
    noms = re.compile(r"(licen[sc]e|copying|notice|copyright|unlicense)", re.IGNORECASE)
    trouves = [f for f in dossier.iterdir() if f.is_file() and noms.match(f.name)]
    for sous_dossier in ("LICENSES", "licenses"):
        if (dossier / sous_dossier).is_dir():
            trouves += [f for f in (dossier / sous_dossier).iterdir() if f.is_file()]
            break
    return sorted(trouves)


def contient(texte, licence):
    return SIGNATURES[licence] in " ".join(texte.lower().split())


def main():
    paquets = paquets_dans_exe()
    textes = defaultdict(list)  # texte de licence -> bibliothèques concernées
    modeles = {}  # un exemple de chaque licence, pour les paquets sans fichier
    sans_fichier = []

    for paquet in paquets:
        nom = f"{paquet['name']} {paquet['version']}"
        fichiers = fichiers_de_licence(Path(paquet["manifest_path"]).parent)
        contenus = {fichier: lire(fichier) for fichier in fichiers}
        retenus = []
        for licence in licences_choisies(paquet["license"]):
            texte = min(
                (t for t in contenus.values() if contient(t, licence)), key=len, default=None
            )
            if texte is None:
                sans_fichier.append((paquet, nom, licence))
            else:
                modeles.setdefault(licence, texte)
                retenus.append(texte)
        # Les mentions particulières doivent toujours être gardées.
        retenus += [t for f, t in contenus.items() if re.match("notice|copyright", f.name, re.I)]
        for texte in dict.fromkeys(retenus):
            textes[texte].append(nom)

    for paquet, nom, licence in sans_fichier:
        texte = modeles[licence]
        if licence == "MIT":
            auteurs = ", ".join(paquet["authors"]) or f"les auteurs de {paquet['name']}"
            debut = texte.lower().index("permission is hereby granted")
            texte = f"MIT License\n\nCopyright (c) {auteurs}\n\n{texte[debut:]}"
        elif licence not in ("Apache-2.0", "BSL-1.0"):
            sys.exit(f"Texte de licence introuvable pour {nom} ({licence})")
        textes[texte].append(nom)

    # La bibliothèque standard de Rust est aussi dans l'exe.
    rust = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
    version = subprocess.check_output(["rustc", "--version"], text=True).split()[1]
    licence_rust = next(rust.glob("share/doc/**/LICENSE-MIT"), None)
    if licence_rust is None:
        sys.exit("Licence de Rust introuvable")
    textes[lire(licence_rust)].append(f"Bibliothèque standard de Rust {version}")

    sortie = [
        "LICENCES DES BIBLIOTHÈQUES UTILISÉES PAR RUSTYCLIPBOAD",
        "",
        "rusty.exe contient les bibliothèques ci-dessous. Merci à leurs auteurs.",
        "rustyClipboad lui-même est sous licence MIT : voir le fichier LICENSE.",
        "",
        "Fichier créé par outils/licences.py : ne pas le modifier à la main.",
        "",
        LIGNE,
        f"LISTE ({len(paquets)} bibliothèques)",
        LIGNE,
        "",
    ]
    for paquet in paquets:
        sortie.append(f"{paquet['name']} {paquet['version']} - {paquet['license']}")
        if paquet["repository"]:
            sortie.append(f"    {paquet['repository']}")
    for texte, noms in sorted(textes.items(), key=lambda t: (-len(t[1]), t[1][0].lower())):
        sortie += ["", LIGNE, "Concerne : " + ", ".join(noms), LIGNE, "", texte]

    SORTIE.write_text("\n".join(sortie) + "\n", encoding="utf-8", newline="\n")
    print(f"{SORTIE.name} : {len(paquets)} bibliothèques, {len(textes)} textes de licence")
    if sans_fichier:
        print("Texte standard utilisé pour :", ", ".join(nom for _, nom, _ in sans_fichier))


if __name__ == "__main__":
    main()
