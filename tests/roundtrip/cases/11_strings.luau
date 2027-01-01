print("a\tb", "c\\d", "\65\66", "\u{e01}", "null\0byte", 'sq\'x', "dq\"x")
local long = [[line1
line2]]
print(long)
print("\r\n\a\b\f\v" == "\13\10\7\8\12\11")
local name = "w"
print(`hi {name} {1+1}`)
print("\200\255" == string.char(200,255))
