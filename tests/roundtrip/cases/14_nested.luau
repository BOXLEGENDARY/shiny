local grid = {}
for y = 1, 5 do
  grid[y] = {}
  for x = 1, 5 do
    if (x + y) % 2 == 0 then
      grid[y][x] = "#"
    else
      grid[y][x] = "."
    end
  end
end
for y, row in ipairs(grid) do
  print(table.concat(row))
end
local function find(g, ch)
  for y, row in ipairs(g) do
    for x, c in ipairs(row) do
      if c == ch and x > 2 then
        return x, y
      end
    end
  end
  return nil
end
print(find(grid, "#"))
print(find(grid, "?"))
local total = 0
for i = 1, 10 do
  local j = i
  while j > 0 do
    if j % 3 == 0 then
      j -= 2
    elseif j % 2 == 0 then
      j /= 2
    else
      j -= 1
    end
    total += 1
    if total > 50 then break end
  end
  if total > 50 then break end
end
print(total)
