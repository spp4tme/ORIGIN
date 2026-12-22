"""Clavier français vu par QEMU : quelles touches presser pour obtenir un texte.

Cette table est écrite à part de celle du noyau, system/src/keyboard.rs. L'essai « clavier »
presse chaque touche et compare ce que le noyau a compris. Utilisé par outils/demarrer.py.
Python 3.8+, bibliothèque standard.
"""
import re

# Touches nommées par QEMU, d'après leur place sur un clavier américain. Signes obtenus
# seule, avec Maj, puis avec AltGr.
TOUCHES = {
    "grave_accent": "²", "1": "&1", "2": "é2~", "3": '"3#', "4": "'4{", "5": "(5[", "6": "-6|", "7": "è7`",
    "8": "_8\\", "9": "ç9^", "0": "à0@", "minus": ")°]", "equal": "=+}",
    "q": "aA", "w": "zZ", "e": "eE€", "r": "rR", "t": "tT", "y": "yY", "u": "uU", "i": "iI", "o": "oO", "p": "pP",
    "bracket_right": "$£¤",
    "a": "qQ", "s": "sS", "d": "dD", "f": "fF", "g": "gG", "h": "hH", "j": "jJ", "k": "kK", "l": "lL",
    "semicolon": "mM", "apostrophe": "ù%", "backslash": "*µ",
    "less": "<>", "z": "wW", "x": "xX", "c": "cC", "v": "vV", "b": "bB", "n": "nN",
    "m": ",?", "comma": ";.", "dot": ":/", "slash": "!§",
}
MODIFIEURS = ((), ("shift",), ("alt_r",))
# Touche des accents : seule ou avec Maj, l'accent et les lettres qu'il coiffe.
ACCENT = "bracket_left"
COIFFES = {(): ("^", "aeiouAEIOU", "âêîôûÂÊÎÔÛ"), ("shift",): ("¨", "aeiouyAEIOUY", "äëïöüÿÄËÏÖÜŸ")}
SPECIALES = {
    "ret": "Enter", "tab": "Tab", "backspace": "Backspace", "delete": "Delete", "up": "Up", "down": "Down",
    "left": "Left", "right": "Right", "home": "Home", "end": "End", "pgup": "PageUp", "pgdn": "PageDown",
}
IGNOREES = ("insert", "f1", "f10", "f11", "f12", "pause", "print", "scroll_lock", "meta_l", "menu", "alt", "ctrl", "shift")
# Pavé numérique : signe, puis touche une fois le verrouillage levé.
PAVE = {
    "kp_7": ("7", "home"), "kp_8": ("8", "up"), "kp_9": ("9", "pgup"), "kp_4": ("4", "left"), "kp_5": ("5", None),
    "kp_6": ("6", "right"), "kp_1": ("1", "end"), "kp_2": ("2", "down"), "kp_3": ("3", "pgdn"), "kp_0": ("0", None),
    "kp_decimal": (".", "delete"),
}

FRAPPES = {signe: (*avec, touche) for touche, signes in TOUCHES.items() for avec, signe in zip(MODIFIEURS, signes)}
FRAPPES.update({" ": ("spc",), "\n": ("ret",), "\t": ("tab",)})


def frappes(texte):
    """Touches à presser ensemble, l'une après l'autre, pour écrire ce texte."""
    for signe in texte:
        for avec, (_, lettres, coiffees) in COIFFES.items():
            if signe in coiffees:
                yield (*avec, ACCENT)
                signe = lettres[coiffees.index(signe)]
        yield FRAPPES[signe]


def groupes():
    """Tous les essais : des touches pressées ensemble, et ce que le noyau doit en dire."""
    def signes(texte):
        return ["«%s»" % signe for signe in texte]

    for rang, avec in enumerate(MODIFIEURS):
        yield [((*avec, touche), signes(obtenus[rang:rang + 1])) for touche, obtenus in TOUCHES.items()]
    verrou = (("caps_lock",), [])
    for avec, rang in ((), 1), (("shift",), 0):  # Maj s'inverse, sauf pour la touche à gauche de W
        yield [verrou, *(((*avec, touche), signes(obtenus[1 - rang if touche == "less" else rang]))
                         for touche, obtenus in TOUCHES.items() if len(obtenus) > 1), verrou]
    for avec, (accent, lettres, coiffees) in COIFFES.items():
        attente = ((*avec, ACCENT), [])
        for lettre, coiffee in zip(lettres, coiffees):
            yield [attente, (FRAPPES[lettre], signes(coiffee))]
        yield [attente, (("spc",), signes(accent)), attente, (("x",), signes(accent + "x")),
               attente, ((*avec, ACCENT), signes(accent)), (("ret",), [*signes(accent), "Enter"]),
               attente, (("backspace",), []), (("e",), signes("e"))]
    yield [((touche,), [nom]) for touche, nom in SPECIALES.items()] + [((touche,), []) for touche in IGNOREES]
    yield [(("ctrl", "c"), ["Control('c')"]), (("ctrl_r", "q"), ["Control('a')"]), (("ctrl", "1"), []),
           (("shift_r", "q"), signes("A")), (("ctrl", "alt_r", "0"), signes("@"))]
    autres = [(("kp_add",), signes("+")), (("kp_subtract",), signes("-")), (("kp_multiply",), signes("*")),
              (("kp_divide",), signes("/")), (("kp_enter",), ["Enter"])]
    yield [((touche,), signes(signe)) for touche, (signe, _) in PAVE.items()] + autres
    yield [(("num_lock",), []), *(((touche,), [SPECIALES[libre]] if libre else [])
                                  for touche, (_, libre) in PAVE.items()), *autres, (("num_lock",), [])]


# Le noyau écrit ces lignes quand une touche abrège l'écran de démarrage.
ABREGE = (r"ORIGIN accueil 85 Mémoire : [1-9]\d* Mio disponibles", "ORIGIN accueil 170 Clavier : prêt",
          "ORIGIN accueil abrege")


def trace_attendue():
    """Lignes que le noyau doit écrire pendant l'essai, sous forme de motifs."""
    noms = [nom for groupe in groupes() for _, attendus in (*groupe, (None, ["« »"])) for nom in attendus]
    return (*ABREGE, "ORIGIN clavier pret", *("ORIGIN touche " + re.escape(nom) for nom in noms))


def verifier_essai(pilote):
    """Abrège l'écran de démarrage, puis presse chaque groupe de touches. Une espace le termine."""
    pilote.attendre(r"\nORIGIN accueil 85 .*\n")
    pilote.presser("spc")
    pilote.attendre(r"\nORIGIN clavier pret\n")
    for groupe in groupes():
        for touches, _ in groupe:
            pilote.presser(*touches)
        pilote.presser("spc")
        pilote.attendre(r"ORIGIN touche « »\n")  # QEMU garde peu de touches en attente
    pilote.conclure("esc")
    return []
