local function f(a, b, c)
  local x = a or b
  local y = a and b
  local z = a and b or c
  local w = (a or b) and c
  print(x, y, z, w)
  return a and "yes" or "no"
end
for _, a in {true, false, 1} do
  for _, b in {false, 2} do
    for _, c in {3, false} do
      print(f(a,b,c))
    end
  end
end
local function g(t)
  return t and t.x and t.x.y or "default"
end
print(g(nil), g({}), g({x={}}), g({x={y="found"}}))
