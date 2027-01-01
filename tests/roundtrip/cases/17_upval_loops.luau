local funcs = {}
local i = 0
while i < 3 do
  i += 1
  local j = i * 10
  funcs[i] = function() j += 1 return j end
end
print(funcs[1](), funcs[1](), funcs[2](), funcs[3]())
for _, v in {1,2} do
  local w = v
  funcs[v] = function() return w, v end
  w = w + 100
end
print(funcs[1]())
print(funcs[2]())
local shared
do
  local x = 5
  shared = {get = function() return x end, set = function(v) x = v end}
end
shared.set(9)
print(shared.get())
local total = 0
local function add(n) total = total + n end
for k = 1, 4 do add(k) end
print(total)
