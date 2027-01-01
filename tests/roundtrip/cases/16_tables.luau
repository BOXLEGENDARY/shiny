local t = {
  a = {b = {c = {d = 1}}},
  list = {1, 2, {3, 4}},
  ["while"] = 2,
  ["a b"] = 3,
  [true] = 4,
  [1.5] = 5,
  _x = 6,
}
print(t.a.b.c.d, t.list[3][2], t["while"], t["a b"], t[true], t[1.5], t._x)
t.a.b.c.d += 10
print(t.a.b.c.d)
local big = {}
big[1] = "x"
big[2] = "y"
big.n = 2
print(#big, big[1], big[2], big.n)
local arr = {1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20}
print(#arr, arr[17], arr[20])
local function f() return 1, 2, 3 end
local m = {0, f()}
print(#m, m[4])
