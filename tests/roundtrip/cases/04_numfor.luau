local sum = 0
for i = 1, 10 do sum += i end
print(sum)
for i = 10, 1, -3 do io = nil print(i) end
for i = 1, 0 do print("never") end
for i = 1, 3 do
  for j = i, 3 do
    if j == 2 then continue end
    print(i, j)
  end
end
for i = 1, 100 do
  if i > 5 then break end
  print("b", i)
end
for i = 1, 3 do end
local step = 2
for i = 0, 10, step do print(i) end
