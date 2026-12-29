#!/usr/bin/env python3
"""Convert the SRD content packs of https://github.com/Foundryborne/daggerheart
into data/rules.json, the single file that is compiled into the app.

usage: build_rules.py <foundry-repo> <output.json>
"""
import glob, html, json, re, sys
from html.parser import HTMLParser
from pathlib import Path

repo, out = Path(sys.argv[1]), Path(sys.argv[2])
B, I = "\x02", "\x03"          # toggles understood by the rich text renderer
warn = []

def load(p): return json.loads(Path(p).read_text(encoding="utf-8"))
lang = load(repo / "lang/en.json")["DAGGERHEART"]

class Rich(HTMLParser):
    def __init__(s): super().__init__(); s.o = ""; s.cell = False
    def handle_starttag(s, t, a):
        if t in ("strong", "b"): s.o += B
        elif t in ("em", "i"): s.o += I
        elif t == "li": s.o += "\n• "
        elif t in ("p", "tr", "blockquote", "h1", "h2", "h3", "h4", "ul", "ol"):
            if not s.o.endswith("• "): s.o += "\n"
        elif t == "br": s.o += "\n"
        elif t in ("td", "th"): s.o += "  " if not s.o.endswith("\n") else ""
    def handle_endtag(s, t):
        if t in ("strong", "b"): s.o += B
        elif t in ("em", "i"): s.o += I
    def handle_data(s, d): s.o += re.sub(r"\s+", " ", d)

def rich(h, where=""):
    if not h: return ""
    h = re.sub(r"@UUID\[[^\]]*\]\{([^}]*)\}", r"\1", h)
    h = re.sub(r"@Resolve\[[^\]]*\]\{([^}]*)\}", r"\1", h)
    h = re.sub(r"@Template\[[^\]]*\](\{[^}]*\})?", "", h)
    h = re.sub(r"\[\[/\w+ ([^\]]*)\]\](\{([^}]*)\})?", lambda m: m[3] or m[1], h)
    p = Rich(); p.feed(h); p.close()
    t = p.o.replace("\xa0", " ")
    t = t.replace(B + B, "").replace(I + I, "")
    t = re.sub(r" *\n[ \n]*", "\n", t)
    t = re.sub(r" {2,}", " ", t).strip().replace("to f loat", "to float").replace("entity —such", "entity—such")
    # Drop notes that only make sense inside the virtual tabletop the data comes from.
    t = re.sub(r"\n(Note: Automation isn't|When marked, manually enable|Currently the implementation).*", "", t)
    if re.search(r"@\w|\[\[|DAGGERHEART\.", t): warn.append((where, t[:160]))
    return t

docs, by_type = {}, {}
for f in sorted(glob.glob(str(repo / "src/packs/**/*.json"), recursive=True)):
    o = load(f)
    if o.get("_id") and o.get("system") is not None:
        docs[o["_id"]] = o
        by_type.setdefault(o.get("type"), []).append(o)

def ref(u):
    u = u["item"] if isinstance(u, dict) else u
    d = docs.get((u or "").split(".")[-1])
    if not d: warn.append(("missing ref", u))
    return d

SRC = {"Daggerheart: Hope & Fear": "hf"}
def src(o): return SRC.get((o["system"].get("attribution") or {}).get("source"), "core")

# ---- stat bonuses ---------------------------------------------------------
KEYS = {"system.evasion": "evasion", "system.damageThresholds.major": "major",
        "system.damageThresholds.severe": "severe", "system.resources.hitPoints.max": "hp",
        "system.resources.stress.max": "stress", "system.proficiency": "proficiency",
        "system.bonuses.maxLoadout": "loadout",
        **{f"system.traits.{t}.value": t for t in
           ("agility", "strength", "finesse", "instinct", "presence", "knowledge")}}
# expression -> (constant, scaling variable or None)
EXPR = {"@system.proficiency": (0, "proficiency"), "@prof": (0, "proficiency"),
        "@system.tier": (0, "tier"), "ITEM.@system.tier": (0, "itemTier"), "@cast": (0, "spellcast"),
        "1 + @item.tier": (1, "itemTier"), "ITEM.@system.tier + 1": (1, "itemTier"),
        "@item.itemFeatures.protective.config.value": (0, "itemTier"),
        "@system.traits.presence.value": (0, "presence"),
        "ceil(@system.traits.agility.value / 2)": (0, "halfAgility"),
        "@system.resources.stress.value": (0, "markedStress")}
# Situational choices the player toggles by hand rather than permanent numbers.
SKIP = {"Lunar Phases", "Bare Bones"}
COND = {"Conjure Shield": "hope2", "I Am the Weapon": "unarmed", "Armorer": "armored",
        "Fortified Armor": "armored"}
def bonuses(o):
    r = []
    if o["name"] in SKIP: return r
    for e in o.get("effects") or []:
        if not isinstance(e, dict) or not e.get("transfer") or e.get("disabled"): continue
        for c in (e.get("system") or {}).get("changes") or []:
            v = c.get("value"); stat = KEYS.get(c.get("key"))
            if c.get("type") == "armor": stat, v = "armor", v["max"]
            if not stat or c.get("type") not in ("add", "subtract", "armor"): continue
            sign = -1 if c["type"] == "subtract" else 1
            s = str(v).strip()
            if re.fullmatch(r"[+-]?\d+", s): n, var = int(s), None
            elif s in EXPR: n, var = EXPR[s]
            else: warn.append(("expr", o["name"], stat, s)); continue
            b = {"stat": stat, "add": n * sign}
            if var: b["per"] = var; b["mul"] = sign
            cond = COND.get(o["name"])
            if o["name"].endswith("-Touched"): cond = "touched"
            if cond: b["when"] = cond
            r.append(b)
    return r

def feat(u):
    o = ref(u)
    f = {"name": o["name"], "text": rich(o["system"].get("description"), o["name"])}
    b = bonuses(o)
    if b: f["bonus"] = b
    return f

NAMES = {"Otherwordly": "Otherworldly", "Letter(Never Opened)": "Letter (Never Opened)"}
def clean(n): return NAMES.get(n, re.sub(r"(?<= )(Of|The)(?= )", lambda m: m[0].lower(), n))
for o in docs.values():
    if o.get("type") in ("subclass", "loot") or o["name"] in NAMES: o["name"] = clean(o["name"])
def base(o): return {"name": o["name"], "source": src(o), "text": rich(o["system"].get("description"), o["name"])}

# ---- characters -----------------------------------------------------------
classes, subclasses = [], []
for o in by_type["class"]:
    s, g = o["system"], o["system"]["characterGuide"]
    nm = lambda u: ref(u)["name"] if u else ""
    c = base(o); c.update(domains=s["domains"], hp=s["hitPoints"], evasion=s["evasion"],
        hope=[feat(x) for x in s["features"] if x["type"] == "hope"][0],
        features=[feat(x) for x in s["features"] if x["type"] == "class"],
        suggested={"traits": g["suggestedTraits"], "primary": nm(g["suggestedPrimaryWeapon"]),
                   "secondary": nm(g["suggestedSecondaryWeapon"]), "armor": nm(g["suggestedArmor"])},
        take=[nm(x) for x in s["inventory"]["take"]], choiceA=[nm(x) for x in s["inventory"]["choiceA"]],
        choiceB=[nm(x) for x in s["inventory"]["choiceB"]],
        questions=[rich(x) for x in s["backgroundQuestions"]], connections=[rich(x) for x in s["connections"]])
    classes.append(c)
for o in by_type["subclass"]:
    s = o["system"]; c = base(o)
    c["class"] = ref(s["linkedClass"])["name"]; c["spellcast"] = s.get("spellcastingTrait") or ""
    for tier in ("foundation", "specialization", "mastery"):
        c[tier] = [feat(x) for x in s["features"] if x["type"] == tier]
    subclasses.append(c)
heritage = {}
for t in ("ancestry", "community", "transformation"):
    heritage[t] = []
    for o in by_type[t]:
        c = base(o); fs = o["system"]["features"]
        if t == "ancestry": fs = sorted(fs, key=lambda x: x["type"] != "primary")
        c["features"] = [feat(x) for x in fs]
        if t == "transformation": c["questions"] = rich(o["system"].get("questions"))
        heritage[t].append(c)

# ---- domain cards ---------------------------------------------------------
cards = []
for o in by_type["domainCard"]:
    s = o["system"]; c = base(o)
    c.update(domain=s["domain"], level=s["level"], recall=s["recallCost"], type=s["type"])
    b = bonuses(o)
    if b: c["bonus"] = b
    cards.append(c)
cards.sort(key=lambda c: (c["domain"], c["level"], c["name"]))

# ---- equipment ------------------------------------------------------------
RANGE = {"melee": "Melee", "veryClose": "Very Close", "close": "Close", "far": "Far", "veryFar": "Very Far"}
STEPS = list(RANGE)
def item_features(o, kind):
    r = []
    for k, cfg in (o["system"].get("itemFeatures") or {}).items():
        d = lang["CONFIG"][kind].get({"veryheavy": "veryHeavy"}.get(k, k))
        if not d: warn.append(("feature", o["name"], k)); continue
        t = d["description"]
        if k == "versatile":
            c = cfg["config"]; m = c["damage"]
            t = (f"Can also be used as {c['trait'].title()}, {RANGE[c['range']]}, "
                 f"{m['dice']}{('%+d' % m['bonus']) if m['bonus'] else ''} {'/'.join(x[:3] for x in m['type'])}")
        elif k == "stockpiled":
            far = RANGE[STEPS[STEPS.index(o["system"]["attack"]["range"]) + 2]]
            t = re.sub(r"@Lookup\[[^\]]*\]", far, t)
        r.append({"name": clean(d["name"]), "key": k, "text": rich(t, o["name"])})
    return r
def attack_bonus(o):
    return sum(int(c["value"]) for e in o.get("effects") or [] if e.get("transfer")
               for c in e["system"].get("changes") or [] if c.get("key") == "system.bonuses.roll.bonus")
def dice(v):
    if v["custom"]["enabled"]: return v["custom"]["formula"]
    return v["dice"] + (f"{v['bonus']:+d}" if v.get("bonus") else "")
weapons, armors, items = [], [], []
for o in by_type["weapon"]:
    s = o["system"]; a = s["attack"]; d = a["damage"]["main"]
    w = {"name": o["name"], "source": src(o), "tier": s["tier"], "secondary": s["secondary"],
         "trait": a["roll"]["trait"] or "", "range": RANGE.get(a["range"], a["range"]), "damage": dice(d["value"]),
         "type": "/".join({"physical": "phy", "magical": "mag"}[x] for x in d["type"]),
         "hands": 2 if s["burden"] == "twoHanded" else 1, "features": item_features(o, "WeaponFeature")}
    b = bonuses(o)
    if b: w["bonus"] = b
    if attack_bonus(o): w["attack"] = attack_bonus(o)
    weapons.append(w)
for o in by_type["armor"]:
    s = o["system"]
    a = {"name": o["name"], "source": src(o), "tier": s["tier"], "score": s["armor"]["max"],
         "major": s["baseThresholds"]["major"], "severe": s["baseThresholds"]["severe"],
         "features": item_features(o, "ArmorFeature")}
    b = bonuses(o)
    if b: a["bonus"] = b
    armors.append(a)
for k in (weapons, armors): k.sort(key=lambda x: (x["tier"], x["name"]))
for t in ("loot", "consumable"):
    for o in by_type[t]:
        i = base(o); i["kind"] = t
        if i["text"] or src(o) == "hf": items.append(i)
items.sort(key=lambda x: x["name"])

beasts = []
for o in by_type["beastform"]:
    s = o["system"]; c = {"name": o["name"], "source": src(o), "tier": s["tier"], "examples": s.get("examples") or "",
        "trait": s["mainTrait"], "advantage": [x["value"] for x in (s.get("advantageOn") or {}).values()],
        "features": [feat(x) for x in s["features"]], "traitBonus": 0, "evasion": 0, "attack": "", "kind": s["beastformType"]}
    for e in o.get("effects") or []:
        for ch in e["system"].get("changes") or []:
            k = ch.get("key") or ""
            if k == "system.evasion": c["evasion"] = int(ch["value"])
            elif k.startswith("system.traits."): c["traitBonus"] = int(ch["value"])
            elif ch.get("type") == "standardAttack":
                v = ch["value"]; f = v["damageFormula"].replace("@prof", "")
                c["attack"] = f"{RANGE[v['attackRange']]}, {v['trait'].title()}, {f} " + "/".join(x[:3] for x in v["damageTypes"])
    beasts.append(c)
beasts.sort(key=lambda b: (b["tier"], b["name"]))

folders = {}
for f in glob.glob(str(repo / "src/packs/subclasses/folders_*.json")):
    o = load(f); folders[o["_id"]] = o
stances = []
for o in by_type["feature"]:
    f = folders.get(o.get("folder"))
    if f and f["name"].startswith("Tier ") and folders.get(f.get("folder"), {}).get("name") == "Martial Stances":
        stances.append({"tier": int(f["name"][5:]), "name": o["name"], "text": rich(o["system"]["description"], o["name"])})
stances.sort(key=lambda x: (x["tier"], x["name"]))

data = {"notice": "This product includes materials from the Daggerheart System Reference Document 2.0, "
                  "© Critical Role, LLC, under the terms of the Darrington Press Community Gaming (DPCGL) License.",
        "classes": sorted(classes, key=lambda c: c["name"]), "subclasses": sorted(subclasses, key=lambda c: c["name"]),
        "ancestries": sorted(heritage["ancestry"], key=lambda c: c["name"]),
        "communities": sorted(heritage["community"], key=lambda c: c["name"]),
        "transformations": sorted(heritage["transformation"], key=lambda c: c["name"]),
        "cards": cards, "weapons": weapons, "armors": armors, "items": items, "beastforms": beasts, "stances": stances}
out.parent.mkdir(exist_ok=True, parents=True)
out.write_text(json.dumps(data, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
print({k: len(v) for k, v in data.items() if isinstance(v, list)}, out.stat().st_size, "bytes")
for w in warn: print("WARN", w)
