local ok, err = pcall(function() error("boom") end)
print(ok, string.find(err, "boom") ~= nil)
local ok2, v = pcall(function(a,b) return a+b end, 2, 3)
print(ok2, v)
local function safe(f, ...)
  local r = table.pack(pcall(f, ...))
  if not r[1] then return nil, "failed" end
  return table.unpack(r, 2, r.n)
end
print(safe(math.floor, 3.7))
print(safe(error, "x"))
local co = coroutine.wrap(function(a)
  local b = coroutine.yield(a + 1)
  local c = coroutine.yield(b + 1)
  return c + 1
end)
print(co(1), co(10), co(100))
