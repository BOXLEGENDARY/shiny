local i = 0
while i < 5 do i += 1 print(i) end
local j = 0
repeat j += 1 print(j) until j >= 3
local k = 10
while true do
  k -= 1
  if k < 5 then break end
  if k % 2 == 0 then continue end
  print("odd", k)
end
local a, b = 0, 10
while a < b and b > 5 do
  a += 1
  b -= 1
end
print(a, b)
local n = 0
while n < 3 do
  local m = 0
  while m < n do
    m += 1
    print(n, m)
  end
  n += 1
end
local q = 0
repeat
  q += 1
  if q == 2 then continue end
  print("q", q)
until q == 4 or q > 10
