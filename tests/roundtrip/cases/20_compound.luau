local a = 10
a += 1 a -= 2 a *= 3 a /= 2 a %= 7 a ^= 2
print(a)
local s = "x" s ..= "y" s ..= "z"
print(s)
local t = {n = 0, {1}}
t.n += 5
t[1][1] += 41
print(t.n, t[1][1])
local idx = 0
local function nxt() idx += 1 return idx end
local u = {100, 200}
u[nxt()] += 1
print(u[1], u[2], idx)
g_counter = 0
g_counter += 3
print(g_counter)
