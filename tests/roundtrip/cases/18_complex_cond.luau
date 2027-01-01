local function f(a,b,c,d)
  if (a and b) or (c and d) then return 1 end
  return 0
end
local function g(a,b,c)
  if a and (b or c) then return "T" else return "F" end
end
local function h(a,b)
  while not (a or b) do
    a = true
  end
  return a, b
end
local vals = {true,false}
local out = {}
for _,a in vals do for _,b in vals do for _,c in vals do for _,d in vals do
  table.insert(out, f(a,b,c,d))
end end end end
print(table.concat(out))
for _,a in vals do for _,b in vals do for _,c in vals do
  io_ = g(a,b,c)
  print(g(a,b,c))
end end end
print(h(false,false))
print(h(false,true))
