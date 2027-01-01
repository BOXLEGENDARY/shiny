local function cmp(a,b) return a < b end
local function eq(a) return a == nil end
local function neq(a,b) local r = a ~= b return r end
print(cmp(1,2), cmp(2,1), eq(), eq(1), neq(1,1), neq(1,2))
local function tri(x) return x > 0 and 1 or x < 0 and -1 or 0 end
print(tri(5), tri(-5), tri(0))
local function ife(x) return if x > 0 then "p" elseif x < 0 then "n" else "z" end
print(ife(1), ife(-1), ife(0))
local function bools(a,b)
  local v = not (a and b)
  local w = not a or not b
  return v, w
end
print(bools(true,true))
print(bools(true,false))
