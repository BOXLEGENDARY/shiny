local function classify(n)
  if type(n) ~= "number" then return "nan" end
  if n < 0 then
    if n < -100 then return "vneg" end
    return "neg"
  end
  for i = 2, math.floor(math.sqrt(n)) do
    if n % i == 0 then return "composite" end
  end
  if n < 2 then return "unit" end
  return "prime"
end
for _, v in {"a", -200, -1, 0, 1, 2, 9, 11} do print(classify(v)) end
local function loopret(t)
  local i = 1
  while true do
    local v = t[i]
    if not v then return "end", i end
    if v == "stop" then return "stopped", i end
    i += 1
  end
end
print(loopret({1,2,3}))
print(loopret({1,"stop",3}))
