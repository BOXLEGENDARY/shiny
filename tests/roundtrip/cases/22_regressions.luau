-- Small programs that were once decompiled incorrectly.
local args = { ... }

-- a constructor must not absorb assignments that refer to the table itself
local M = {}
function M.one() return 1 end
function M.two() return M.one() + 1 end
print(M.two())

-- ... or that overwrite one of its items
local list = { 1, 2 }
list[1] = 3
print(#list, list[1], list[2])

-- `and`/`or` folding has to keep the value of a skipped branch
local i, v = args[1], args[2]
print((i == 2 and (v and 1 or 0) or 4) % 7)

-- a conditional item used to leave a `__set_list` call behind
local items = { i == nil and "none" or "some", "tail" }
print(items[1], items[2])

-- a function with a name and no body, then a statement starting with `(`
local function noop() end
local callbacks = { run = function() end }
noop()
;({ call = noop }).call()
callbacks.run()

-- a copy of the loop counter that a closure modifies is a variable of its own
local rounds = 0
while rounds < 2 do
  rounds += 1
  local own = (rounds > 1) and rounds or rounds
  local function bump() own += 1 return own end
  print(bump(), own, rounds)
end

-- a value read from an upvalue must survive the upvalue being overwritten
local shared = 3
local function swap(a)
  local n = 0
  repeat
    n += 1
    a, shared = shared, a
  until n >= 3
  return a, shared
end
print(swap(7))

-- `break` must not run the code that follows a loop that ran to completion
local function find(t)
  for _, x in t do
    if x > 1 then return "found" end
  end
  return "missing"
end
print(find({ 1, 2 }), find({ 1 }))

-- an exit of a nested loop must not hide the exit of the outer one
local outer, total = 0, 0
repeat
  outer += 1
  for j = 1, 3 do
    for _ in { 1, 2 } do
      if j == outer then break end
      total += 1
    end
    if total > 4 then break end
  end
until outer >= 3
print(outer, total)

-- locals are never named like a global the program uses
v1 = "global"
local first = #list
print(v1, first, first + 1)

-- method names that can't follow `:`
local odd = { ["end"] = function(self) return "end" end, ["a b"] = function() return "a b" end }
print(odd["end"](odd), odd["a b"](odd))
