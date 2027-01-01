local a = 1
local b = 2
print(a + b, a - b, a * b, a / b, a % b, a ^ b, a // b)
local s = "he\"llo\n" .. "world" .. a
print(s, #s)
print(-a, not a, not nil, #"abc")
local t = {1,2,3, x = 5, ["y z"] = 6, [10] = 7}
print(#t, t.x, t["y z"], t[10])
print(a == b, a ~= b, a < b, a <= b, a > b, a >= b)
