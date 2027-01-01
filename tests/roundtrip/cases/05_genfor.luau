local t = {10, 20, 30, a = 1}
for i, v in ipairs(t) do print(i, v) end
local keys = {}
for k, v in pairs({a=1, b=2, c=3}) do table.insert(keys, k .. v) end
table.sort(keys)
print(table.concat(keys, ","))
for k, v in next, {5} do print(k, v) end
for i, v in {7, 8, 9} do
  if v == 8 then continue end
  print(i, v)
end
local function iter(n)
  local i = 0
  return function()
    i = i + 1
    if i <= n then return i end
  end
end
for x in iter(3) do print("it", x) end
for w in string.gmatch("one two three", "%a+") do
  if w == "two" then break end
  print(w)
end
