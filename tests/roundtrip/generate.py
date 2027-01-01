"""Random Luau programs that terminate and print deterministic output."""

import random


class Gen:
    def __init__(self, seed):
        self.r = random.Random(seed)
        self.n = 0
        self.budget = 36

    def name(self, p="v"):
        self.n += 1
        return f"{p}{self.n}"

    def num(self, s):
        r = self.r
        nums = s["n"]
        return r.choice(nums) if nums and r.random() < 0.7 else str(r.randint(0, 5))

    def expr(self, s, d=0):
        r = self.r
        if d > 2 or r.random() < 0.45:
            return self.num(s)
        k = r.choice(
            [
                "+",
                "-",
                "mod",
                "andor",
                "cmp",
                "ife",
                "len",
                "idx",
                "call",
                "sel",
                "trace",
                "bump",
                "ups",
                "cat",
            ]
        )
        a, b = self.expr(s, d + 1), self.expr(s, d + 1)
        if k == "mod":
            return f"(({a}) % 7)"
        if k == "andor":
            return f"(({self.cond(s, d+1)}) and ({a}) or ({b}))"
        if k == "cmp":
            return f"((({a}) < ({b})) and 1 or 0)"
        if k == "ife":
            return f"(if {self.cond(s, d+1)} then {a} else {b})"
        if k == "len" and s["t"]:
            return f'#{r.choice(s["t"])}'
        if k == "idx" and s["t"]:
            return f'({r.choice(s["t"])}[{r.randint(1,3)}] or {a})'
        if k == "call" and s["f"]:
            return f'{r.choice(s["f"])}({a})'
        if k == "sel":
            return f'select("#", {a}, {b})'
        if k == "trace":
            return f"tr({a})"
        if k == "bump":
            return r.choice(
                [
                    f"(bump() + k0)",
                    f"(k0 + bump())",
                    f"((k0 - bump()) % 97)",
                    f"(tr(k0) + tr(bump()))",
                    "bump()",
                    "k0",
                ]
            )
        if k == "ups" and s["t"]:
            return r.choice(
                [f'({r.choice(s["t"])}[1] or tr({a}))', f'(tr({a}) + #{r.choice(s["t"])})']
            )
        if k == "cat":
            return f"#(tostring({a}) .. tostring({b}))"
        if k not in "+-":
            k = "+"
        return f"(({a} {k} {b}) % 1009)"

    def cond(self, s, d=0):
        r = self.r
        if d < 2 and r.random() < 0.3:
            op = r.choice(["and", "or"])
            c = f"{self.cond(s, d+1)} {op} {self.cond(s, d+1)}"
            return f"not ({c})" if r.random() < 0.2 else f"({c})"
        lhs = self.num(s)
        if r.random() < 0.15:
            lhs = r.choice([f"tr({lhs})", "bump()", "k0"])
        return f'{lhs} {r.choice(["<", "<=", "==", "~=", ">"])} {r.randint(0, 5)}'

    def copy(self, s):
        return {k: list(v) for k, v in s.items()}

    def block(self, scope, depth, loop, infunc, ind):
        r = self.r
        out = []
        s = self.copy(scope)
        p = "  " * ind
        for _ in range(r.randint(1, 4)):
            if self.budget <= 0:
                break
            self.budget -= 1
            kinds = ["assign", "assign", "print", "local", "table", "tassign", "multi"]
            if depth < 3:
                kinds += ["if", "if", "for", "while", "repeat", "pairs", "down"]
            if loop:
                kinds += ["break", "continue", "capture"]
            if infunc:
                kinds += ["return"]
            if depth < 2:
                kinds += ["func", "closure", "vararg", "method"]
            k = r.choice(kinds)
            muts = [v for v in s["n"] if not v.startswith("i")]
            if k == "assign" and muts:
                v = r.choice(muts)
                if r.random() < 0.3:
                    out.append(f'{p}{v} {r.choice(["+=", "-="])} {self.expr(s)}')
                else:
                    out.append(f"{p}{v} = {self.expr(s)}")
            elif k == "print":
                out.append(f'{p}print({", ".join(self.expr(s) for _ in range(r.randint(1,2)))})')
            elif k == "local":
                v = self.name()
                out.append(f"{p}local {v} = {self.expr(s)}")
                s["n"].append(v)
            elif k == "table":
                t = self.name("t")
                out.append(
                    f'{p}local {t} = {{{", ".join(self.expr(s) for _ in range(r.randint(0,3)))}}}'
                )
                s["t"].append(t)
            elif k == "tassign" and s["t"]:
                t = r.choice(s["t"])
                c = r.random()
                if c < 0.4:
                    out.append(f"{p}{t}[{r.randint(1,3)}] = {self.expr(s)}")
                elif c < 0.6:
                    out.append(f"{p}{t}.x = ({t}.x or 0) + {self.num(s)}")
                elif c < 0.8:
                    out.append(f"{p}table.insert({t}, {self.expr(s)})")
                else:
                    out.append(f"{p}print(#{t}, {t}[1], {t}.x)")
            elif k == "multi" and len(muts) >= 2:
                a, b = r.sample(muts, 2)
                c = r.random()
                if c < 0.4:
                    out.append(f"{p}{a}, {b} = {b}, {a}")
                elif c < 0.7:
                    out.append(f"{p}{a}, {b} = {self.expr(s)}, {self.expr(s)}")
                else:
                    f = self.name("g")
                    out.append(f"{p}local function {f}(x) return x, x + 1 end")
                    out.append(f"{p}{a}, {b} = {f}({self.expr(s)})")
            elif k == "if":
                out.append(f"{p}if {self.cond(s)} then")
                out += self.block(s, depth + 1, loop, infunc, ind + 1)
                while r.random() < 0.2:
                    out.append(f"{p}elseif {self.cond(s)} then")
                    out += self.block(s, depth + 1, loop, infunc, ind + 1)
                if r.random() < 0.45:
                    out.append(f"{p}else")
                    out += self.block(s, depth + 1, loop, infunc, ind + 1)
                out.append(f"{p}end")
            elif k == "for":
                i = self.name("i")
                s2 = self.copy(s)
                s2["n"].append(i)
                out.append(f"{p}for {i} = 1, {r.randint(1,3)} do")
                out += self.block(s2, depth + 1, True, infunc, ind + 1)
                out.append(f"{p}end")
            elif k == "down":
                i = self.name("i")
                s2 = self.copy(s)
                s2["n"].append(i)
                out.append(f"{p}for {i} = {r.randint(3,6)}, 1, -{r.randint(1,3)} do")
                out += self.block(s2, depth + 1, True, infunc, ind + 1)
                out.append(f"{p}end")
            elif k == "pairs" and s["t"]:
                t = r.choice(s["t"])
                i = self.name("i")
                x = self.name("i")
                s2 = self.copy(s)
                s2["n"].append(i)
                # inserting into the table being iterated might never terminate
                s2["t"].remove(t)
                # only the array part: the order of hash keys is unspecified
                it = r.choice([f"ipairs({t})", f"table.clone({{table.unpack({t})}})"])
                out.append(f"{p}for {i}, {x} in {it} do")
                out.append(f"{p}  print({i}, {x})")
                out += self.block(s2, depth + 1, True, infunc, ind + 1)
                out.append(f"{p}end")
            elif k == "while":
                c = self.name("i")
                out.append(f"{p}local {c} = 0")
                extra = f" and {self.cond(s)}" if r.random() < 0.5 else ""
                out.append(f"{p}while {c} < {r.randint(1,3)}{extra} do")
                out.append(f"{p}  {c} += 1")
                s2 = self.copy(s)
                s2["n"].append(c)
                out += self.block(s2, depth + 1, True, infunc, ind + 1)
                out.append(f"{p}end")
                s["n"].append(c)
            elif k == "repeat":
                c = self.name("i")
                out.append(f"{p}local {c} = 0")
                out.append(f"{p}repeat")
                out.append(f"{p}  {c} += 1")
                s2 = self.copy(s)
                s2["n"].append(c)
                out += self.block(s2, depth + 1, False, infunc, ind + 1)
                extra = f" or {self.cond(s)}" if r.random() < 0.5 else ""
                out.append(f"{p}until {c} >= {r.randint(1,3)}{extra}")
                s["n"].append(c)
            elif k in ("break", "continue"):
                out.append(f"{p}if {self.cond(s)} then {k} end")
            elif k == "return":
                out.append(f"{p}if {self.cond(s)} then return {self.expr(s)} end")
            elif k == "capture":
                own = self.name("v")
                acc = self.name("t")
                out.append(f"{p}local {own} = {self.expr(s)}")
                out.append(f"{p}local function {acc}() {own} += 1 return {own} end")
                out.append(f"{p}print({acc}(), {own})")
                s["n"].append(own)
            elif k == "closure" and muts:
                v = r.choice(muts)
                f = self.name("f")
                out.append(f"{p}local function {f}(a)")
                s2 = self.copy(s)
                s2["n"].append("a")
                out.append(f"{p}  {v} = {self.expr(s2)}")
                out += self.block(s2, depth + 1, False, True, ind + 1)
                out.append(f"{p}  return {v}")
                out.append(f"{p}end")
                out.append(f"{p}print({f}({self.expr(s)}), {v})")
                s["f"].append(f)
            elif k == "func":
                fn = self.name("f")
                a = self.name("a")
                s2 = self.copy(s)
                s2["n"].append(a)
                out.append(f"{p}local function {fn}({a})")
                out += self.block(s2, depth + 1, False, True, ind + 1)
                out.append(f"{p}  return {self.expr(s2)}")
                out.append(f"{p}end")
                out.append(f"{p}print({fn}({self.expr(s)}))")
                s["f"].append(fn)
            elif k == "vararg":
                fn = self.name("g")
                out.append(f"{p}local function {fn}(...)")
                out.append(f"{p}  local a, b = ...")
                out.append(f'{p}  return select("#", ...), a, b, {{...}}')
                out.append(f"{p}end")
                args = ", ".join(self.expr(s) for _ in range(r.randint(0, 3)))
                c1, c2 = self.name(), self.name()
                out.append(f"{p}local {c1}, {c2} = {fn}({args})")
                out.append(f"{p}print({c1}, {c2})")
                out.append(f"{p}print(#{{{fn}({args})}})")
            elif k == "method":
                o = self.name("o")
                out.append(f"{p}local {o} = {{total = {self.num(s)}}}")
                out.append(
                    f"{p}function {o}:add(x) self.total = (self.total + x) % 1009 return self end"
                )
                out.append(f"{p}print({o}:add({self.expr(s)}):add({self.expr(s)}).total)")
        if not out:
            out.append("  " * ind + "print(0)")
        return out

    def program(self):
        scope = {"n": [], "t": [], "f": []}
        out = []
        for _ in range(3):
            v = self.name()
            out.append(f"local {v} = {self.r.randint(0,5)}")
            scope["n"].append(v)
        t = self.name("t")
        out.append(f"local {t} = {{1, 2}}")
        scope["t"].append(t)
        out.append("local k0 = 0")
        out.append('local function tr(x) print("tr", x) return x end')
        out.append("local function bump() k0 += 1 return k0 end")
        for _ in range(self.r.randint(2, 4)):
            out += self.block(scope, 0, False, False, 0)
        out.append(f'print({", ".join(scope["n"])}, #{t}, {t}[1])')
        return "\n".join(out) + "\n"


def generate(seed):
    return Gen(seed).program()
