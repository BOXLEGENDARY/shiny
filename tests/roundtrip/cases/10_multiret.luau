local function mm(t)
  local mn, mx = math.huge, -math.huge
  for _, v in ipairs(t) do
    if v < mn then mn = v end
    if v > mx then mx = v end
  end
  return mn, mx
end
local lo, hi = mm({3,1,4,1,5,9,2,6})
print(lo, hi)
local a, b, c = 1, 2
print(a, b, c)
a, b = b, a
print(a, b)
local x, y, z = mm({1})
print(x, y, z)
local t = {1,2,3}
local i = 1
i, t[i] = i+1, 20
print(i, t[1], t[2], t[3])
