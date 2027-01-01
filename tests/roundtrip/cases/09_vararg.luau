local function f(...)
  local a, b = ...
  print(select("#", ...), a, b)
  return ...
end
print(f(1, 2, 3))
print(f())
local function g(...)
  local t = {...}
  return #t, ...
end
print(g(4,5,6))
local function h(first, ...)
  local rest = {first, ...}
  print(unpack(rest))
end
h(1,2,3)
local t = {f(7,8)}
print(#t)
local t2 = {f(7,8), 9}
print(#t2)
print((f(1,2)))
