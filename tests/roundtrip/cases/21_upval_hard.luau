local count = 0
local callbacks = {}
local i = 0
while i < 3 do
  i += 1
  callbacks[#callbacks + 1] = function() count += 1 end
end
for _, cb in callbacks do cb() end
print(count, i)

local x = 1
local f
if callbacks[1] then
  f = function() x += 1 end
  f()
else
  x = 2
end
print(x)

local y = 1
if not callbacks[1] then y = 5 else y = 7 end
local g = function() return y end
y = y + 1
print(g(), y)

local seen = {}
for n = 1, 3 do
  local own = n * 10
  seen[n] = { inc = function() own += 1 return own end, get = function() return own end }
end
print(seen[1].inc(), seen[2].get(), seen[1].get(), seen[3].inc())

local acc = ""
local function push(s) acc ..= s end
local function pop() acc = acc:sub(1, -2) end
push("a") push("b") pop() push("c")
print(acc)

local state = 0
repeat
  local step = state
  local bump = function() state = step + 1 end
  bump()
until state >= 4
print(state)

local done = false
local tries = 0
local function finish() done = true end
while not done do
  tries += 1
  if tries == 3 then finish() end
end
print(done, tries)
