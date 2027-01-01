local function f(x)
  if x < 0 then return "neg"
  elseif x == 0 then return "zero"
  elseif x < 10 then return "small"
  else return "big" end
end
for _, v in {-5, 0, 3, 100} do print(f(v)) end
local function g(a, b)
  local r = "n"
  if a and b then r = "both" elseif a or b then r = "one" end
  return r
end
print(g(true,true), g(true,false), g(false,true), g(false,false))
local function h(a,b,c)
  if a then
    if b then print("ab") else print("a!b") end
  elseif c then
    print("c")
  end
  print("end")
end
h(true,true,false) h(true,false,false) h(false,false,true) h(false,false,false)
