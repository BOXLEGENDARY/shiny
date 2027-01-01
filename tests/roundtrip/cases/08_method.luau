local Account = {}
Account.__index = Account
function Account.new(b) return setmetatable({balance=b}, Account) end
function Account:deposit(v) self.balance += v return self end
function Account.__tostring(s) return "Account(" .. s.balance .. ")" end
local acc = Account.new(100)
acc:deposit(50):deposit(25)
print(acc.balance, tostring(acc))
local s = "hello"
print(s:upper(), s:sub(2,3), ("x"):rep(3))
local obj = {name="o", list={}}
function obj.list:add(v) table.insert(self, v) return #self end
print(obj.list:add(1), obj.list:add(2))
