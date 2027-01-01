local function counter()
  local c = 0
  return function() c += 1 return c end
end
local a, b = counter(), counter()
print(a(), a(), b(), a())
local fs = {}
for i = 1, 3 do
  fs[i] = function() return i end
end
print(fs[1](), fs[2](), fs[3]())
local x = 10
local function setx(v) x = v end
local function getx() return x end
setx(42)
print(getx(), x)
local y = 1
do
  local function inc() y += 1 end
  inc() inc()
end
print(y)
local function fact(n) if n <= 1 then return 1 end return n * fact(n-1) end
print(fact(5))
local function outer(p)
  local q = p * 2
  return function(r)
    return function() q += r return q + p end
  end
end
local h = outer(3)(4)
print(h(), h())
